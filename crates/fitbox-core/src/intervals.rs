//! Explainable automatic interval detection.
//!
//! The detector works on the recorded timeline rather than assuming 1 Hz
//! samples. Power intervals use a time-based rolling average, a sustained
//! threshold, a dip-tolerance window, and a hard minimum duration. Heart-rate
//! intervals are used only when power is unavailable and a maximum HR exists.

use crate::metrics;
use crate::model::{Activity, LapStats, Record};

/// Primary evidence used to detect an interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntervalSource {
    Power,
    HeartRate,
    Manual,
}

/// One work interval resolved against the record timeline.
#[derive(Debug, Clone)]
pub struct Interval {
    pub id: usize,
    pub label: String,
    pub record_start: usize,
    /// One past the last record in the interval.
    pub record_end: usize,
    pub start_t: f64,
    pub end_t: f64,
    pub duration: f64,
    pub distance: f64,
    pub avg_power: Option<f64>,
    pub normalized_power: Option<f64>,
    pub avg_heart_rate: Option<f64>,
    pub avg_cadence: Option<f64>,
    pub intensity_factor: Option<f64>,
    /// Heuristic 0..100 confidence, not a statistical probability.
    pub confidence: u8,
    /// Explainable evidence codes shown in the inspector.
    pub evidence: Vec<&'static str>,
    pub source: IntervalSource,
    pub automatic: bool,
}

/// Manual edits that can be layered over detector output.
#[derive(Debug, Clone)]
pub enum IntervalEdit {
    Rename {
        index: usize,
        label: String,
    },
    Remove {
        index: usize,
    },
    SetRange {
        index: usize,
        start_t: f64,
        end_t: f64,
    },
}

/// Detect intervals for an activity, preferring power and falling back to HR.
pub fn detect_intervals(
    activity: &Activity,
    ftp: Option<f64>,
    max_hr: Option<f64>,
) -> Vec<Interval> {
    detect_intervals_in_records(&activity.records, ftp, max_hr)
}

/// Detect intervals inside an already-sliced timeline while keeping each
/// sample's file-relative `t`, so results still align with the shared charts.
pub fn detect_intervals_in_records(
    records: &[Record],
    ftp: Option<f64>,
    max_hr: Option<f64>,
) -> Vec<Interval> {
    let has_power = records.iter().any(|record| record.power.is_some());
    if has_power {
        if let Some(ftp) = ftp.filter(|value| *value > 0.0) {
            let detected = detect_power_intervals(records, ftp);
            if !detected.is_empty() {
                return detected;
            }
        }
    }
    if !has_power {
        if let Some(max_hr) = max_hr.filter(|value| *value > 0.0) {
            return detect_hr_intervals(records, max_hr);
        }
    }
    Vec::new()
}

/// Detect sustained power intervals at or above 115% of FTP.
pub fn detect_power_intervals(records: &[Record], ftp: f64) -> Vec<Interval> {
    if records.len() < 3 || ftp <= 0.0 || !records.iter().any(|r| r.power.is_some()) {
        return Vec::new();
    }
    let threshold = ftp * 1.15;
    let smoothed = rolling_time_mean(records, |r| r.power, 15.0, 0.60);
    let spans = find_spans(
        records,
        &smoothed,
        threshold,
        180.0,
        20.0,
        30.0,
        |r| r.power,
        threshold * 0.95,
    );
    spans
        .into_iter()
        .enumerate()
        .map(|(index, (start, end))| {
            let mut interval = interval_from_range(
                records,
                index + 1,
                start,
                end,
                IntervalSource::Power,
                true,
                Some(ftp),
            );
            interval.confidence = power_confidence(&interval, records, ftp, threshold);
            interval.evidence = power_evidence(&interval, records, ftp);
            interval
        })
        .collect()
}

/// Detect sustained high-heart-rate efforts when no power channel exists.
pub fn detect_hr_intervals(records: &[Record], max_hr: f64) -> Vec<Interval> {
    if records.len() < 3 || max_hr <= 0.0 || !records.iter().any(|r| r.heart_rate.is_some()) {
        return Vec::new();
    }
    let threshold = max_hr * 0.88;
    let smoothed = rolling_time_mean(records, |r| r.heart_rate, 20.0, 0.55);
    let spans = find_spans(
        records,
        &smoothed,
        threshold,
        180.0,
        25.0,
        30.0,
        |r| r.heart_rate,
        threshold * 0.96,
    );
    spans
        .into_iter()
        .enumerate()
        .map(|(index, (start, end))| {
            let mut interval = interval_from_range(
                records,
                index + 1,
                start,
                end,
                IntervalSource::HeartRate,
                true,
                None,
            );
            interval.confidence = hr_confidence(&interval, records, threshold);
            interval.evidence = hr_evidence(&interval, records);
            interval
        })
        .collect()
}

/// Apply manual rename, removal, and range overrides to detected intervals.
pub fn apply_edits(records: &[Record], intervals: &mut Vec<Interval>, edits: &[IntervalEdit]) {
    for edit in edits {
        match edit {
            IntervalEdit::Rename { index, label } => {
                if let Some(interval) = intervals.get_mut(*index) {
                    interval.label = label.clone();
                    interval.automatic = false;
                }
            }
            IntervalEdit::Remove { index } => {
                if *index < intervals.len() {
                    intervals.remove(*index);
                }
            }
            IntervalEdit::SetRange {
                index,
                start_t,
                end_t,
            } => {
                let Some(interval) = intervals.get(*index).cloned() else {
                    continue;
                };
                let Some(start) = nearest_record(records, *start_t) else {
                    continue;
                };
                let Some(end_inclusive) = nearest_record(records, *end_t) else {
                    continue;
                };
                if end_inclusive <= start {
                    continue;
                }
                let mut replacement = interval_from_range(
                    records,
                    interval.id,
                    start,
                    end_inclusive + 1,
                    IntervalSource::Manual,
                    false,
                    None,
                );
                replacement.label = interval.label.clone();
                replacement.confidence = 100;
                replacement.evidence = vec!["manual_override"];
                intervals[*index] = replacement;
            }
        }
    }
    for (index, interval) in intervals.iter_mut().enumerate() {
        interval.id = index + 1;
    }
}

fn find_spans(
    records: &[Record],
    smoothed: &[Option<f64>],
    threshold: f64,
    min_duration: f64,
    dip_tolerance: f64,
    max_gap: f64,
    raw: impl Fn(&Record) -> Option<f64>,
    raw_edge: f64,
) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    let mut last_above: usize = 0;
    let mut below_since: Option<f64> = None;
    let mut previous_t: Option<f64> = None;

    for (index, record) in records.iter().enumerate() {
        // A large time hole breaks an effort instead of silently bridging it.
        if let Some(previous) = previous_t {
            if record.t - previous > max_gap {
                if let Some(candidate_start) = start.take() {
                    close_span(
                        records,
                        &mut spans,
                        candidate_start,
                        last_above,
                        min_duration,
                        raw_edge,
                        &raw,
                    );
                }
                below_since = None;
            }
        }
        previous_t = Some(record.t);

        match smoothed[index] {
            Some(value) if value >= threshold => {
                if start.is_none() {
                    start = Some(index);
                }
                last_above = index;
                below_since = None;
            }
            _ => {
                if let Some(candidate_start) = start {
                    let since = *below_since.get_or_insert(record.t);
                    if record.t - since >= dip_tolerance {
                        close_span(
                            records,
                            &mut spans,
                            candidate_start,
                            last_above,
                            min_duration,
                            raw_edge,
                            &raw,
                        );
                        start = None;
                        below_since = None;
                    }
                }
            }
        }
    }
    if let Some(candidate_start) = start {
        close_span(
            records,
            &mut spans,
            candidate_start,
            last_above,
            min_duration,
            raw_edge,
            &raw,
        );
    }
    spans
}

#[allow(clippy::too_many_arguments)]
fn close_span(
    records: &[Record],
    spans: &mut Vec<(usize, usize)>,
    mut start: usize,
    mut end: usize,
    min_duration: f64,
    edge_threshold: f64,
    raw: &impl Fn(&Record) -> Option<f64>,
) {
    if end < start || end >= records.len() {
        return;
    }
    // Restore the edges that a centred rolling window shaves off.
    while start > 0
        && records[start].t - records[start - 1].t <= 5.0
        && raw(&records[start - 1]).is_some_and(|value| value >= edge_threshold)
    {
        start -= 1;
    }
    while end + 1 < records.len()
        && records[end + 1].t - records[end].t <= 5.0
        && raw(&records[end + 1]).is_some_and(|value| value >= edge_threshold)
    {
        end += 1;
    }
    let duration = records[end].t - records[start].t;
    if duration < min_duration {
        return;
    }
    if let Some((last_start, last_end)) = spans.last_mut() {
        // Merge spans separated by only a few seconds; dip tolerance normally
        // handles this, but variable-rate data can still leave an edge case.
        if start <= *last_end + 1 {
            *last_end = end;
            return;
        }
        let _ = (last_start, last_end);
    }
    spans.push((start, end));
}

fn rolling_time_mean(
    records: &[Record],
    value: impl Fn(&Record) -> Option<f64>,
    half_window: f64,
    min_fill: f64,
) -> Vec<Option<f64>> {
    let mut out = vec![None; records.len()];
    if records.is_empty() {
        return out;
    }
    let mut lo = 0usize;
    let mut hi = 0usize;
    for (i, center) in records.iter().enumerate() {
        while lo < records.len() && center.t - records[lo].t > half_window {
            lo += 1;
        }
        while hi < records.len() && records[hi].t - center.t <= half_window {
            hi += 1;
        }
        let mut sum = 0.0;
        let mut weight = 0.0;
        let mut count = 0usize;
        for j in lo..hi {
            let Some(v) = value(&records[j]).filter(|v| v.is_finite()) else {
                continue;
            };
            let dt = if j + 1 < records.len() {
                (records[j + 1].t - records[j].t).clamp(0.2, 5.0)
            } else if j > 0 {
                (records[j].t - records[j - 1].t).clamp(0.2, 5.0)
            } else {
                0.2
            };
            sum += v * dt;
            weight += dt;
            count += 1;
        }
        let needed = half_window * 2.0 * min_fill;
        if count >= 2 && weight >= needed {
            out[i] = Some(sum / weight);
        }
    }
    out
}

/// Review a chart selection without adding a lap or a detector prediction.
/// Trim the input slice at the last sample to exclude time after the selection.
pub fn selected_interval(records: &[Record], (from, to): (f64, f64)) -> Option<Interval> {
    let start = records.partition_point(|r| r.t < from);
    let end = records.partition_point(|r| r.t <= to);
    if start + 1 >= end || records[start].t >= records[end - 1].t {
        return None;
    }
    Some(interval_from_range(
        records,
        1,
        start,
        end,
        IntervalSource::Manual,
        false,
        None,
    ))
}

fn interval_from_range(
    records: &[Record],
    id: usize,
    start: usize,
    end_exclusive: usize,
    source: IntervalSource,
    automatic: bool,
    ftp: Option<f64>,
) -> Interval {
    let end_exclusive = end_exclusive.min(records.len());
    // No weight from the next interval when reviewing this one on the chart.
    let records = &records[..end_exclusive];
    let stats = metrics::lap_stats(records, (start, end_exclusive));
    let normalized_power = metrics::normalized_power(records, (start, end_exclusive));
    let intensity_factor = ftp
        .filter(|value| *value > 0.0)
        .and_then(|ftp| normalized_power.map(|np| np / ftp));
    let start_t = records.get(start).map(|r| r.t).unwrap_or(0.0);
    let end_t = records
        .get(end_exclusive.saturating_sub(1))
        .map(|r| r.t)
        .unwrap_or(start_t);
    Interval {
        id,
        label: format!("Interval {id}"),
        record_start: start,
        record_end: end_exclusive,
        start_t,
        end_t,
        duration: (end_t - start_t).max(0.0),
        distance: stats.distance,
        avg_power: stats.avg_power,
        normalized_power,
        avg_heart_rate: stats.avg_heart_rate,
        avg_cadence: stats.avg_cadence,
        intensity_factor,
        confidence: 0,
        evidence: Vec::new(),
        source,
        automatic,
    }
}

fn channel_coverage(
    records: &[Record],
    interval: &Interval,
    value: impl Fn(&Record) -> Option<f64>,
) -> f64 {
    let Some(slice) = records.get(interval.record_start..interval.record_end) else {
        return 0.0;
    };
    if slice.is_empty() {
        return 0.0;
    }
    slice
        .iter()
        .filter(|record| value(record).is_some())
        .count() as f64
        / slice.len() as f64
}

fn power_confidence(interval: &Interval, records: &[Record], ftp: f64, threshold: f64) -> u8 {
    let mut score = 0i32;
    if interval.duration >= 300.0 {
        score += 35;
    } else if interval.duration >= 180.0 {
        score += 22;
    }
    let coverage = channel_coverage(records, interval, |r| r.power);
    if coverage >= 0.95 {
        score += 25;
    } else if coverage >= 0.80 {
        score += 14;
    }
    if interval.avg_power.is_some_and(|v| v >= threshold * 1.05) {
        score += 20;
    } else if interval.avg_power.is_some_and(|v| v >= threshold) {
        score += 10;
    }
    if interval.intensity_factor.is_some_and(|v| v >= 1.0) {
        score += 20;
    }
    if interval.normalized_power.is_some_and(|v| v >= ftp) {
        score += 5;
    }
    score.clamp(0, 100) as u8
}

fn power_evidence(interval: &Interval, records: &[Record], ftp: f64) -> Vec<&'static str> {
    let mut out = Vec::new();
    if interval.duration >= 180.0 {
        out.push("sustained_duration");
    }
    if channel_coverage(records, interval, |r| r.power) >= 0.90 {
        out.push("high_power_coverage");
    }
    if interval.avg_power.is_some_and(|v| v >= ftp) {
        out.push("above_ftp");
    }
    if interval.normalized_power.is_some() {
        out.push("normalized_power_available");
    }
    out
}

fn hr_confidence(interval: &Interval, records: &[Record], threshold: f64) -> u8 {
    let mut score = 0i32;
    if interval.duration >= 300.0 {
        score += 40;
    } else if interval.duration >= 180.0 {
        score += 25;
    }
    let coverage = channel_coverage(records, interval, |r| r.heart_rate);
    if coverage >= 0.95 {
        score += 35;
    } else if coverage >= 0.80 {
        score += 20;
    }
    if interval.avg_heart_rate.is_some_and(|v| v >= threshold) {
        score += 25;
    }
    score.clamp(0, 100) as u8
}

fn hr_evidence(interval: &Interval, records: &[Record]) -> Vec<&'static str> {
    let mut out = Vec::new();
    if interval.duration >= 180.0 {
        out.push("sustained_duration");
    }
    if channel_coverage(records, interval, |r| r.heart_rate) >= 0.90 {
        out.push("high_hr_coverage");
    }
    out.push("heart_rate_fallback");
    out
}

fn nearest_record(records: &[Record], t: f64) -> Option<usize> {
    if records.is_empty() {
        return None;
    }
    let pos = records.partition_point(|record| record.t < t);
    if pos == 0 {
        Some(0)
    } else if pos >= records.len() {
        Some(records.len() - 1)
    } else if records[pos].t - t < t - records[pos - 1].t {
        Some(pos)
    } else {
        Some(pos - 1)
    }
}

/// Convenience helper for callers that need lap-style stats for an interval.
pub fn interval_stats(records: &[Record], interval: &Interval) -> LapStats {
    let records = &records[..interval.record_end.min(records.len())];
    metrics::lap_stats(records, (interval.record_start, interval.record_end))
}
