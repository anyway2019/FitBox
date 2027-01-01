//! Training metrics derived from per-second records.
//!
//! Everything here works from the record timeline rather than the file's own
//! summary fields, so the numbers are comparable across devices. File totals
//! are only used where the device is authoritative (calories) or where no
//! record channel exists.

use crate::model::{Activity, LapStats, Record, Session as FitSession};

/// Where a threshold value came from, so the UI can say how reliable it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueSource {
    /// Read from the activity file.
    FromFile,
    /// Derived from the activity itself, for example best 20-minute power.
    Estimated,
    /// Entered by the user.
    User,
}

/// Athlete thresholds used for zones, intensity factor, and training load.
#[derive(Debug, Clone)]
pub struct Athlete {
    pub ftp: Option<f64>,
    pub ftp_source: ValueSource,
    pub max_hr: Option<f64>,
    pub max_hr_source: ValueSource,
    pub rest_hr: Option<f64>,
}

impl Athlete {
    /// Derive thresholds from the file, estimating whatever it does not carry.
    pub fn from_activity(activity: &Activity) -> Athlete {
        let ftp = match activity.threshold_power {
            Some(v) if v > 0.0 => Some((v, ValueSource::FromFile)),
            _ => estimate_ftp(&activity.records).map(|v| (v, ValueSource::Estimated)),
        };
        let observed_max_hr = activity
            .records
            .iter()
            .filter_map(|r| r.heart_rate)
            .fold(0.0, f64::max);
        let max_hr = match activity.max_heart_rate {
            Some(v) if v > 0.0 => Some((v, ValueSource::FromFile)),
            _ if observed_max_hr > 0.0 => Some((observed_max_hr, ValueSource::Estimated)),
            _ => None,
        };
        Athlete {
            ftp: ftp.map(|v| v.0),
            ftp_source: ftp.map(|v| v.1).unwrap_or(ValueSource::Estimated),
            max_hr: max_hr.map(|v| v.0),
            max_hr_source: max_hr.map(|v| v.1).unwrap_or(ValueSource::Estimated),
            rest_hr: activity.resting_heart_rate,
        }
    }

    /// Override the functional threshold power.
    pub fn with_ftp(mut self, ftp: f64) -> Athlete {
        if ftp > 0.0 {
            self.ftp = Some(ftp);
            self.ftp_source = ValueSource::User;
        }
        self
    }

    /// Override the maximum heart rate.
    pub fn with_max_hr(mut self, max_hr: f64) -> Athlete {
        if max_hr > 0.0 {
            self.max_hr = Some(max_hr);
            self.max_hr_source = ValueSource::User;
        }
        self
    }
}

/// Aggregate numbers shown on the overview page.
#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub record_count: usize,
    /// Distinguish a measured zero from a missing total in sparse activities.
    pub has_distance: bool,
    pub has_motion: bool,
    pub has_ascent: bool,
    pub elapsed_time: f64,
    pub moving_time: f64,
    pub distance: f64,
    pub ascent: f64,
    pub descent: f64,
    pub avg_speed: Option<f64>,
    pub max_speed: Option<f64>,
    pub avg_heart_rate: Option<f64>,
    pub max_heart_rate: Option<f64>,
    pub avg_power: Option<f64>,
    pub max_power: Option<f64>,
    pub normalized_power: Option<f64>,
    pub intensity_factor: Option<f64>,
    pub tss: Option<f64>,
    pub avg_cadence: Option<f64>,
    pub max_cadence: Option<f64>,
    pub min_altitude: Option<f64>,
    pub max_altitude: Option<f64>,
    pub avg_temperature: Option<f64>,
    pub min_temperature: Option<f64>,
    pub max_temperature: Option<f64>,
    pub calories: Option<f64>,
}

/// One training zone.
#[derive(Debug, Clone)]
pub struct Zone {
    pub index: usize,
    pub name: &'static str,
    /// Inclusive lower bound.
    pub low: f64,
    /// Exclusive upper bound; `f64::INFINITY` for the open top zone.
    pub high: f64,
}

/// A best effort over a fixed duration.
#[derive(Debug, Clone, Copy)]
pub struct BestEffort {
    pub seconds: u32,
    pub value: f64,
    /// Start of the window in seconds since the first record.
    pub start_t: f64,
}

/// Duration attributed to the record at `i`, clamped so that a recording gap
/// does not dominate a weighted average.
fn dt_at(records: &[Record], i: usize) -> f64 {
    // The final sample has no following interval, so it carries no weight and
    // weighted totals add up to the elapsed time of the range.
    if i + 1 < records.len() {
        (records[i + 1].t - records[i].t).clamp(0.0, 10.0)
    } else {
        0.0
    }
}

/// Time-weighted average of a channel over a record range.
pub fn weighted_avg(
    records: &[Record],
    range: (usize, usize),
    value: impl Fn(&Record) -> Option<f64>,
) -> Option<f64> {
    let (start, end) = (range.0.min(records.len()), range.1.min(records.len()));
    let mut sum = 0.0;
    let mut weight = 0.0;
    for (offset, record) in records[start..end].iter().enumerate() {
        if let Some(v) = value(record) {
            let dt = dt_at(records, start + offset);
            sum += v * dt;
            weight += dt;
        }
    }
    if weight > 0.0 {
        Some(sum / weight)
    } else {
        None
    }
}

/// Maximum of a channel over a record range.
pub fn max_of(
    records: &[Record],
    range: (usize, usize),
    value: impl Fn(&Record) -> Option<f64>,
) -> Option<f64> {
    records[range.0.min(records.len())..range.1.min(records.len())]
        .iter()
        .filter_map(value)
        .fold(None, |acc: Option<f64>, v| {
            Some(acc.map_or(v, |a| a.max(v)))
        })
}

/// Minimum of a channel over a record range.
pub fn min_of(
    records: &[Record],
    range: (usize, usize),
    value: impl Fn(&Record) -> Option<f64>,
) -> Option<f64> {
    records[range.0.min(records.len())..range.1.min(records.len())]
        .iter()
        .filter_map(value)
        .fold(None, |acc: Option<f64>, v| {
            Some(acc.map_or(v, |a| a.min(v)))
        })
}

/// Seconds during which the athlete was moving (speed above `threshold` m/s).
pub fn moving_time(records: &[Record], threshold: f64) -> f64 {
    let mut total = 0.0;
    for i in 0..records.len().saturating_sub(1) {
        let dt = (records[i + 1].t - records[i].t).clamp(0.0, 10.0);
        let speed = match (records[i].speed, records[i + 1].speed) {
            (Some(a), Some(b)) => Some((a + b) / 2.0),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => match (records[i].distance, records[i + 1].distance) {
                (Some(a), Some(b)) if dt > 0.0 => Some((b - a) / dt),
                _ => None,
            },
        };
        if speed.is_some_and(|s| s > threshold) {
            total += dt;
        }
    }
    total
}

/// Cumulative ascent and descent with a hysteresis threshold, which keeps
/// barometric noise from inflating the totals.
pub fn elevation_gain(records: &[Record], threshold: f64) -> (f64, f64) {
    let mut ascent = 0.0;
    let mut descent = 0.0;
    let mut anchor: Option<f64> = None;
    for record in records {
        let Some(alt) = record.altitude else { continue };
        match anchor {
            None => anchor = Some(alt),
            Some(a) => {
                if alt - a >= threshold {
                    ascent += alt - a;
                    anchor = Some(alt);
                } else if a - alt >= threshold {
                    descent += a - alt;
                    anchor = Some(alt);
                }
            }
        }
    }
    (ascent, descent)
}

/// Resample a channel onto a one-second grid, holding the last value across
/// gaps of at most `max_gap` seconds. Missing samples are `NaN`.
fn resample_1hz(
    records: &[Record],
    range: (usize, usize),
    value: impl Fn(&Record) -> Option<f64>,
    max_gap: u32,
) -> Vec<f64> {
    let slice = &records[range.0.min(records.len())..range.1.min(records.len())];
    let Some(first) = slice.first() else {
        return Vec::new();
    };
    let t0 = first.t;
    let last_t = slice.last().map(|r| r.t).unwrap_or(t0);
    let len = ((last_t - t0).round() as usize) + 1;
    let mut grid = vec![f64::NAN; len];
    for record in slice {
        if let Some(v) = value(record) {
            let idx = ((record.t - t0).round() as usize).min(len - 1);
            grid[idx] = v;
        }
    }
    let mut last_value = f64::NAN;
    let mut last_idx = 0usize;
    for (idx, slot) in grid.iter_mut().enumerate() {
        if slot.is_finite() {
            last_value = *slot;
            last_idx = idx;
        } else if last_value.is_finite() && idx - last_idx <= max_gap as usize {
            *slot = last_value;
        }
    }
    grid
}

/// Normalized power: fourth power of the 30-second rolling average power.
pub fn normalized_power(records: &[Record], range: (usize, usize)) -> Option<f64> {
    let grid = resample_1hz(records, range, |r| r.power, 5);
    let window = 30usize;
    if grid.len() < window {
        return None;
    }
    let mut prefix = Vec::with_capacity(grid.len() + 1);
    let mut valid = Vec::with_capacity(grid.len() + 1);
    prefix.push(0.0);
    valid.push(0usize);
    for v in &grid {
        let finite = v.is_finite();
        prefix.push(prefix.last().copied().unwrap_or(0.0) + if finite { *v } else { 0.0 });
        valid.push(valid.last().copied().unwrap_or(0) + usize::from(finite));
    }
    let mut sum_fourth = 0.0;
    let mut windows = 0usize;
    for i in 0..=(grid.len() - window) {
        let count = valid[i + window] - valid[i];
        if count < window {
            continue;
        }
        let avg = (prefix[i + window] - prefix[i]) / window as f64;
        sum_fourth += avg.powi(4);
        windows += 1;
    }
    if windows == 0 {
        return None;
    }
    Some((sum_fourth / windows as f64).powf(0.25))
}

/// Best average of a channel over each requested duration.
pub fn best_efforts(
    records: &[Record],
    value: impl Fn(&Record) -> Option<f64>,
    durations: &[u32],
) -> Vec<BestEffort> {
    let range = (0, records.len());
    let grid = resample_1hz(records, range, &value, 5);
    let t0 = records.first().map(|r| r.t).unwrap_or(0.0);
    let mut prefix = Vec::with_capacity(grid.len() + 1);
    let mut valid = Vec::with_capacity(grid.len() + 1);
    prefix.push(0.0);
    valid.push(0usize);
    for v in &grid {
        let finite = v.is_finite();
        prefix.push(prefix.last().copied().unwrap_or(0.0) + if finite { *v } else { 0.0 });
        valid.push(valid.last().copied().unwrap_or(0) + usize::from(finite));
    }
    durations
        .iter()
        .filter_map(|&seconds| {
            let d = seconds as usize;
            if d == 0 || grid.len() < d {
                return None;
            }
            let mut best: Option<(f64, usize)> = None;
            for i in 0..=(grid.len() - d) {
                if valid[i + d] - valid[i] < d {
                    continue;
                }
                let mean = (prefix[i + d] - prefix[i]) / d as f64;
                if best.is_none_or(|(b, _)| mean > b) {
                    best = Some((mean, i));
                }
            }
            best.map(|(value, start)| BestEffort {
                seconds,
                value,
                start_t: t0 + start as f64,
            })
        })
        .collect()
}

/// Durations used for the power curve and the best-effort table.
pub const EFFORT_DURATIONS: [u32; 10] = [1, 5, 10, 30, 60, 300, 600, 1200, 1800, 3600];

/// Mean maximal power for the standard effort durations.
pub fn power_curve(records: &[Record]) -> Vec<BestEffort> {
    best_efforts(records, |r| r.power, &EFFORT_DURATIONS)
}

/// Estimate FTP from the best sustained power in the file.
///
/// The usual field estimate is 95% of the best 20-minute average. Files that
/// are shorter fall back to the longest window they can supply (down to five
/// minutes), discounted further because shorter efforts read high.
pub fn estimate_ftp(records: &[Record]) -> Option<f64> {
    let durations = FTP_LADDER.map(|(seconds, _)| seconds);
    let efforts = best_efforts(records, |r| r.power, &durations);
    let (effort, factor) = ftp_estimate_basis(&efforts)?;
    let ftp = effort.value * factor;
    (ftp > 0.0).then_some(ftp)
}

const FTP_LADDER: [(u32, f64); 3] = [(1200, 0.95), (600, 0.90), (300, 0.85)];

/// Select the same reference duration and factor for the calculation and its UI label.
pub fn ftp_estimate_basis(efforts: &[BestEffort]) -> Option<(&BestEffort, f64)> {
    FTP_LADDER.into_iter().find_map(|(seconds, factor)| {
        efforts
            .iter()
            .find(|e| e.seconds == seconds)
            .map(|e| (e, factor))
    })
}

/// Coggan power zones as absolute watt bounds.
pub fn power_zones(ftp: f64) -> Vec<Zone> {
    const SPEC: [(&str, f64, f64); 7] = [
        ("恢复", 0.0, 0.55),
        ("耐力", 0.55, 0.75),
        ("节奏", 0.75, 0.90),
        ("乳酸阈值", 0.90, 1.05),
        ("VO2max", 1.05, 1.20),
        ("无氧", 1.20, 1.50),
        ("神经肌肉", 1.50, f64::INFINITY),
    ];
    SPEC.iter()
        .enumerate()
        .map(|(i, (name, lo, hi))| Zone {
            index: i + 1,
            name,
            low: lo * ftp,
            high: if hi.is_finite() { hi * ftp } else { *hi },
        })
        .collect()
}

/// Heart-rate zones as fractions of maximum heart rate.
pub fn heart_rate_zones(max_hr: f64) -> Vec<Zone> {
    const SPEC: [(&str, f64, f64); 5] = [
        ("热身", 0.0, 0.60),
        ("燃脂", 0.60, 0.70),
        ("有氧", 0.70, 0.80),
        ("阈值", 0.80, 0.90),
        ("最大摄氧", 0.90, f64::INFINITY),
    ];
    SPEC.iter()
        .enumerate()
        .map(|(i, (name, lo, hi))| Zone {
            index: i + 1,
            name,
            low: lo * max_hr,
            high: if hi.is_finite() { hi * max_hr } else { *hi },
        })
        .collect()
}

/// Seconds spent in each zone, weighted by the time each sample represents.
pub fn time_in_zones(
    records: &[Record],
    value: impl Fn(&Record) -> Option<f64>,
    zones: &[Zone],
) -> Vec<f64> {
    let mut totals = vec![0.0; zones.len()];
    for (i, record) in records.iter().enumerate() {
        let Some(v) = value(record) else { continue };
        let dt = dt_at(records, i);
        if let Some(zone) = zones.iter().position(|z| v >= z.low && v < z.high) {
            totals[zone] += dt;
        }
    }
    totals
}

/// Statistics for a record range, used for laps.
pub fn lap_stats(records: &[Record], range: (usize, usize)) -> LapStats {
    let (start, end) = (range.0.min(records.len()), range.1.min(records.len()));
    if start >= end {
        return LapStats::default();
    }
    let slice = &records[start..end];
    let elapsed_time =
        slice.last().map(|r| r.t).unwrap_or(0.0) - slice.first().map(|r| r.t).unwrap_or(0.0);
    let distance = match (
        slice.first().and_then(|r| r.distance),
        slice.last().and_then(|r| r.distance),
    ) {
        (Some(a), Some(b)) if b >= a => b - a,
        _ => {
            // Fall back to GPS distance when the device did not record distance.
            let mut total = 0.0;
            for pair in slice.windows(2) {
                if let (Some(lat1), Some(lon1), Some(lat2), Some(lon2)) =
                    (pair[0].lat, pair[0].lon, pair[1].lat, pair[1].lon)
                {
                    total += crate::geo::haversine(lat1, lon1, lat2, lon2);
                }
            }
            total
        }
    };
    let (ascent, descent) = elevation_gain(slice, 1.0);
    let avg_speed = if elapsed_time > 0.0 && distance > 0.0 {
        Some(distance / elapsed_time)
    } else {
        weighted_avg(records, (start, end), |r| r.speed)
    };
    LapStats {
        elapsed_time,
        distance,
        ascent,
        descent,
        avg_speed,
        max_speed: max_of(records, (start, end), |r| r.speed),
        avg_heart_rate: weighted_avg(records, (start, end), |r| r.heart_rate),
        max_heart_rate: max_of(records, (start, end), |r| r.heart_rate),
        avg_power: weighted_avg(records, (start, end), |r| r.power),
        max_power: max_of(records, (start, end), |r| r.power),
        normalized_power: normalized_power(records, (start, end)),
        avg_cadence: weighted_avg(records, (start, end), |r| r.cadence),
        max_cadence: max_of(records, (start, end), |r| r.cadence),
        avg_temperature: weighted_avg(records, (start, end), |r| r.temperature),
    }
}

/// Split the timeline into laps every `every_m` metres of distance.
pub fn auto_lap_ranges(records: &[Record], every_m: f64) -> Vec<(usize, usize)> {
    if records.is_empty() {
        return Vec::new();
    }
    let has_distance = records.iter().any(|r| r.distance.is_some());
    if !has_distance || every_m <= 0.0 {
        return vec![(0, records.len())];
    }
    let mut ranges = Vec::new();
    let mut start = 0usize;
    let mut base = records[0].distance.unwrap_or(0.0);
    for (i, record) in records.iter().enumerate() {
        if let Some(d) = record.distance {
            if d - base >= every_m && i > start {
                ranges.push((start, i));
                start = i;
                base = d;
            }
        }
    }
    if start < records.len() {
        ranges.push((start, records.len()));
    }
    ranges
}

/// Fill cumulative distance from GPS positions when the device omitted it.
pub fn fill_distance_from_gps(records: &mut [Record]) {
    if records.iter().any(|r| r.distance.is_some())
        || !records
            .windows(2)
            .any(|pair| pair.iter().all(Record::has_position))
    {
        return;
    }
    let mut total = 0.0;
    for i in 0..records.len() {
        if !records[i].has_position() {
            continue;
        }
        if i > 0 {
            if let (Some(lat1), Some(lon1), Some(lat2), Some(lon2)) = (
                records[i - 1].lat,
                records[i - 1].lon,
                records[i].lat,
                records[i].lon,
            ) {
                total += crate::geo::haversine(lat1, lon1, lat2, lon2);
            }
        }
        records[i].distance = Some(total);
    }
}

/// Derive speed from distance when the device omitted the speed channel.
pub fn fill_speed_from_distance(records: &mut [Record]) {
    if records.iter().any(|r| r.speed.is_some()) {
        return;
    }
    for i in 0..records.len() {
        if i == 0 {
            continue;
        }
        let (Some(d0), Some(d1)) = (records[i - 1].distance, records[i].distance) else {
            continue;
        };
        let dt = records[i].t - records[i - 1].t;
        if dt > 0.0 {
            records[i].speed = Some(((d1 - d0) / dt).max(0.0));
        }
    }
    if records.len() > 1 && records[0].distance.is_some() && records[0].speed.is_none() {
        records[0].speed = records[1].speed;
    }
}

/// Grade in percent at each record, measured over a distance window so that
/// altitude noise does not produce spikes.
pub fn grade_series(records: &[Record], window_m: f64) -> Vec<Option<f64>> {
    let n = records.len();
    let mut out = vec![None; n];
    if n < 3 || window_m <= 0.0 {
        return out;
    }
    let mut lo = 0usize;
    let mut hi = 0usize;
    for i in 0..n {
        let (Some(di), Some(_)) = (records[i].distance, records[i].altitude) else {
            continue;
        };
        while hi < n - 1 && records[hi].distance.map_or(true, |d| d - di < window_m) {
            hi += 1;
        }
        while lo < i && records[lo].distance.map_or(false, |d| di - d > window_m) {
            lo += 1;
        }
        let (Some(dlo), Some(alo)) = (records[lo].distance, records[lo].altitude) else {
            continue;
        };
        let (Some(dhi), Some(ahi)) = (records[hi].distance, records[hi].altitude) else {
            continue;
        };
        let span = dhi - dlo;
        if span >= window_m / 2.0 && (di - dlo) >= window_m / 2.0 && (dhi - di) >= window_m / 2.0 {
            out[i] = Some((ahi - alo) / span * 100.0);
        }
    }
    out
}

/// Record-derived summary of an activity.
pub fn summarize_records(records: &[Record]) -> Summary {
    let n = records.len();
    let full = (0, n);
    let measured_distance = crate::repair::distance_span(records);
    let distance = measured_distance.unwrap_or_default();
    let (ascent, descent) = elevation_gain(records, 1.0);
    let elapsed_time =
        records.last().map(|r| r.t).unwrap_or(0.0) - records.first().map(|r| r.t).unwrap_or(0.0);
    let moving = moving_time(records, 0.5);
    Summary {
        record_count: n,
        has_distance: measured_distance.is_some(),
        has_motion: records.windows(2).any(|pair| {
            let [a, b] = [&pair[0], &pair[1]];
            b.t > a.t
                && (a.speed.is_some() || b.speed.is_some() || a.distance.zip(b.distance).is_some())
        }),
        has_ascent: records.iter().filter_map(|r| r.altitude).nth(1).is_some(),
        elapsed_time,
        moving_time: moving,
        distance: distance.max(0.0),
        ascent,
        descent,
        avg_speed: if elapsed_time > 0.0 && distance > 0.0 {
            Some(distance / elapsed_time)
        } else {
            weighted_avg(records, full, |r| r.speed)
        },
        max_speed: max_of(records, full, |r| r.speed),
        avg_heart_rate: weighted_avg(records, full, |r| r.heart_rate),
        max_heart_rate: max_of(records, full, |r| r.heart_rate),
        avg_power: weighted_avg(records, full, |r| r.power),
        max_power: max_of(records, full, |r| r.power),
        normalized_power: normalized_power(records, full),
        intensity_factor: None,
        tss: None,
        avg_cadence: weighted_avg(records, full, |r| r.cadence),
        max_cadence: max_of(records, full, |r| r.cadence),
        min_altitude: min_of(records, full, |r| r.altitude),
        max_altitude: max_of(records, full, |r| r.altitude),
        avg_temperature: weighted_avg(records, full, |r| r.temperature),
        min_temperature: min_of(records, full, |r| r.temperature),
        max_temperature: max_of(records, full, |r| r.temperature),
        calories: None,
    }
}

/// Summary of a record range, optionally merging the matching FIT session totals.
///
/// This is the per-session counterpart of [`summarize_records`]. The record
/// timeline keeps its file-relative timestamps, so callers can still link a
/// segment back to the shared charts, map, laps, and events.
pub fn summarize_slice(
    records: &[Record],
    session: Option<&FitSession>,
    athlete: &Athlete,
) -> Summary {
    let mut summary = summarize_records(records);
    let default_session = FitSession::default();
    let session = session.unwrap_or(&default_session);

    if let Some(calories) = session.total_calories {
        summary.calories = Some(calories);
    }
    if let Some(ascent) = session.total_ascent {
        summary.ascent = ascent;
        summary.has_ascent = true;
    }
    if let Some(descent) = session.total_descent {
        summary.descent = descent;
    }
    if summary.distance <= 0.0 {
        if let Some(distance) = session.total_distance {
            summary.distance = distance;
            summary.has_distance = true;
        }
    }
    if summary.elapsed_time <= 0.0 {
        if let Some(elapsed) = session.total_elapsed_time {
            summary.elapsed_time = elapsed;
        }
    }
    if summary.moving_time <= 0.0 {
        if let Some(timer) = session.total_timer_time {
            summary.moving_time = timer;
            summary.has_motion = true;
        }
    }

    if let (Some(np), Some(ftp)) = (summary.normalized_power, athlete.ftp) {
        if ftp > 0.0 {
            let intensity = np / ftp;
            summary.intensity_factor = Some(intensity);
            // TSS = duration * NP * IF / (FTP * 3600) * 100
            let seconds = summary.elapsed_time.max(summary.moving_time);
            summary.tss = Some(seconds * np * intensity / (ftp * 36.0));
        }
    }
    summary
}

/// Summary of an activity, merging file totals and athlete thresholds.
pub fn summarize(activity: &Activity, athlete: &Athlete) -> Summary {
    let session = match activity.sessions.as_slice() {
        [] => activity.session.as_ref(),
        [session] => Some(session),
        _ => None,
    };
    summarize_slice(&activity.records, session, athlete)
}
