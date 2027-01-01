//! Derived, immutable view of one activity: everything the UI draws.

use std::sync::Arc;

use fitbox_core::channels::{ChannelRegistry, ChannelSource};
use fitbox_core::format;
use fitbox_core::intervals::{detect_intervals_in_records, Interval};
use fitbox_core::metrics::{self, Athlete, BestEffort, Summary, Zone};
use fitbox_core::model::{Activity, Record, Sport};
use fitbox_core::{series, Formula, FormulaError};
use gpui_kit::Hsla;

use crate::theme;

/// How a series is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesKind {
    Line,
    Area,
}

/// One channel prepared for charting.
#[derive(Clone)]
pub struct Series {
    pub id: String,
    pub unit: String,
    pub color: Hsla,
    pub kind: SeriesKind,
    pub points: Arc<Vec<(f64, f64)>>,
    pub source: ChannelSource,
}

impl Series {
    /// Limit both chart padding and cursor lookup to the selected FIT session.
    pub fn scoped_points(&self, bounds: Option<(f64, f64)>) -> &[(f64, f64)] {
        match bounds {
            Some((start, end)) => {
                let lo = self.points.partition_point(|p| p.0 < start);
                let hi = self.points.partition_point(|p| p.0 <= end);
                &self.points[lo..hi.max(lo)]
            }
            None => self.points.as_slice(),
        }
    }

    pub fn has_samples(&self, bounds: Option<(f64, f64)>) -> bool {
        self.scoped_points(bounds)
            .iter()
            .filter(|p| p.1.is_finite())
            .nth(1)
            .is_some()
    }

    /// Format a value with the unit the chart shows.
    pub fn format(&self, value: f64, pace: bool) -> String {
        match self.id.as_str() {
            "speed" if pace => format::pace(value),
            "speed" => format::speed(value),
            "altitude" | "grade" => format::elevation(value),
            "temperature" => format::one_decimal(value),
            "hrv:rr" => format::one_decimal(value),
            id if id.starts_with("derived:") => {
                if value == 0. || (0.01..100_000.).contains(&value.abs()) {
                    format!("{value:.2}")
                } else {
                    format!("{value:.2e}")
                }
            }
            _ => format::integer(value),
        }
    }

    /// Unit label shown next to the current value.
    pub fn unit_label(&self, pace: bool) -> &str {
        match self.id.as_str() {
            "speed" if pace => "/km",
            "speed" => "km/h",
            "altitude" => "m",
            "grade" => "%",
            "temperature" => "°C",
            "heart_rate" => "bpm",
            "power" => "W",
            "cadence" => "rpm",
            "hrv:rr" => "ms",
            _ => self.unit.as_str(),
        }
    }
}

/// Channel used to colour the track on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapMetric {
    Speed,
    Power,
    HeartRate,
    Altitude,
}

impl MapMetric {
    pub const ALL: [MapMetric; 4] = [
        MapMetric::Speed,
        MapMetric::Power,
        MapMetric::HeartRate,
        MapMetric::Altitude,
    ];

    pub fn value(self, record: &Record) -> Option<f64> {
        match self {
            MapMetric::Speed => record.speed,
            MapMetric::Power => record.power,
            MapMetric::HeartRate => record.heart_rate,
            MapMetric::Altitude => record.altitude,
        }
    }

    pub fn format(self, value: f64, pace: bool) -> String {
        match self {
            MapMetric::Speed if pace => format::pace(value),
            MapMetric::Speed => format::speed(value),
            MapMetric::Power | MapMetric::HeartRate => format::integer(value),
            MapMetric::Altitude => format::elevation(value),
        }
    }

    pub fn unit(self, pace: bool) -> &'static str {
        match self {
            MapMetric::Speed if pace => "/km",
            MapMetric::Speed => "km/h",
            MapMetric::Power => "W",
            MapMetric::HeartRate => "bpm",
            MapMetric::Altitude => "m",
        }
    }
}

/// One position on the map, with the record index it came from.
#[derive(Clone, Copy)]
pub struct TrackPoint {
    pub lat: f64,
    pub lon: f64,
    pub t: f64,
    pub index: usize,
}

/// Zone definitions with the time spent in each.
#[derive(Clone)]
pub struct ZoneData {
    pub zones: Vec<Zone>,
    pub seconds: Vec<f64>,
    pub total: f64,
}

impl ZoneData {
    pub fn share(&self, index: usize) -> f64 {
        if self.total <= 0.0 {
            0.0
        } else {
            self.seconds.get(index).copied().unwrap_or(0.0) / self.total
        }
    }
}

/// Derived view of one FIT `session` message with its own record slice.
#[derive(Clone)]
pub struct SessionSegment {
    pub index: usize,
    pub sport: Sport,
    pub sub_sport: Option<String>,
    pub record_start: usize,
    pub record_end: usize,
    pub start_t: f64,
    pub end_t: f64,
    pub summary: Summary,
    pub power_zones: Option<ZoneData>,
    pub heart_rate_zones: Option<ZoneData>,
    pub power_curve: Vec<BestEffort>,
    pub intervals: Vec<Interval>,
    pub track: Arc<Vec<TrackPoint>>,
    pub track_bounds: Option<fitbox_core::geo::GeoBounds>,
    pub metric_ranges: [(f64, f64); 4],
    pub pace: bool,
}

impl SessionSegment {
    pub fn metric_norm(&self, activity: &Activity, metric: MapMetric, index: usize) -> f64 {
        let slot = MapMetric::ALL
            .iter()
            .position(|m| *m == metric)
            .unwrap_or(0);
        let (low, high) = self.metric_ranges[slot];
        let Some(record) = activity.records.get(index) else {
            return 0.5;
        };
        let Some(value) = metric.value(record) else {
            return 0.5;
        };
        if !(high > low) {
            return 0.5;
        }
        ((value - low) / (high - low)).clamp(0.0, 1.0)
    }

    pub fn metric_range(&self, metric: MapMetric) -> (f64, f64) {
        let slot = MapMetric::ALL
            .iter()
            .position(|m| *m == metric)
            .unwrap_or(0);
        self.metric_ranges[slot]
    }
}

/// An activity plus every derived series, computed once on load.
pub struct Session {
    pub activity: Arc<Activity>,
    pub athlete: Athlete,
    pub summary: Summary,
    pub series: Vec<Series>,
    pub formulas: Vec<Formula>,
    pub power_zones: Option<ZoneData>,
    pub heart_rate_zones: Option<ZoneData>,
    pub power_curve: Vec<BestEffort>,
    /// Native, developer, HRV, and derived channels with coverage diagnostics.
    pub channels: ChannelRegistry,
    /// Explainable automatic or manually overridden work intervals.
    pub intervals: Vec<Interval>,
    /// Per-FIT-session views; one synthetic segment is provided when the file
    /// does not declare session messages.
    pub segments: Vec<SessionSegment>,
    pub track: Arc<Vec<TrackPoint>>,
    pub track_bounds: Option<fitbox_core::geo::GeoBounds>,
    /// Low and high values per map metric, used to normalise track colours.
    pub metric_ranges: [(f64, f64); 4],
    pub duration: f64,
    pub pace: bool,
}

impl Session {
    pub fn new(activity: Activity) -> Session {
        let pace = activity.sport.prefers_pace();
        let athlete = Athlete::from_activity(&activity);
        let summary = metrics::summarize(&activity, &athlete);
        let records = &activity.records;
        let channels = ChannelRegistry::build(&activity);
        let source = |id: &str| {
            channels
                .channel(id)
                .map(|channel| channel.source)
                .unwrap_or(ChannelSource::Native)
        };

        let mut chart_series = Vec::new();
        push_series(
            &mut chart_series,
            "altitude",
            "m",
            theme::hex(theme::ALTITUDE),
            SeriesKind::Area,
            source("altitude"),
            records,
            |r| r.altitude,
        );
        push_series(
            &mut chart_series,
            "speed",
            "m/s",
            theme::hex(theme::SPEED),
            SeriesKind::Line,
            source("speed"),
            records,
            |r| r.speed,
        );
        push_series(
            &mut chart_series,
            "power",
            "W",
            theme::hex(theme::POWER),
            SeriesKind::Line,
            source("power"),
            records,
            |r| r.power,
        );
        push_series(
            &mut chart_series,
            "heart_rate",
            "bpm",
            theme::hex(theme::HEART_RATE),
            SeriesKind::Line,
            source("heart_rate"),
            records,
            |r| r.heart_rate,
        );
        push_series(
            &mut chart_series,
            "cadence",
            "rpm",
            theme::hex(theme::CADENCE),
            SeriesKind::Line,
            source("cadence"),
            records,
            |r| r.cadence,
        );
        push_series(
            &mut chart_series,
            "temperature",
            "°C",
            theme::hex(theme::TEMPERATURE),
            SeriesKind::Line,
            source("temperature"),
            records,
            |r| r.temperature,
        );
        let grade = metrics::grade_series(records, 30.0);
        let grade_points: Vec<(f64, f64)> = records
            .iter()
            .zip(grade.iter())
            .filter_map(|(record, value)| value.map(|v| (record.t, v)))
            .collect();
        if grade_points.len() >= 2 {
            chart_series.push(Series {
                id: "grade".to_string(),
                unit: "%".to_string(),
                color: theme::hex(theme::GRADE),
                kind: SeriesKind::Area,
                points: Arc::new(grade_points),
                source: ChannelSource::Derived,
            });
        }
        append_developer_series(&mut chart_series, &activity, &channels);
        append_hrv_series(&mut chart_series, &activity);

        let power_zones = athlete.ftp.filter(|_| activity.has_power()).map(|ftp| {
            let zones = metrics::power_zones(ftp);
            let seconds = metrics::time_in_zones(records, |r| r.power, &zones);
            let total = seconds.iter().sum();
            ZoneData {
                zones,
                seconds,
                total,
            }
        });
        let heart_rate_zones = athlete
            .max_hr
            .filter(|_| activity.has_heart_rate())
            .map(|max| {
                let zones = metrics::heart_rate_zones(max);
                let seconds = metrics::time_in_zones(records, |r| r.heart_rate, &zones);
                let total = seconds.iter().sum();
                ZoneData {
                    zones,
                    seconds,
                    total,
                }
            });

        let track: Vec<TrackPoint> = records
            .iter()
            .enumerate()
            .filter_map(|(index, record)| {
                let lat = record.lat?;
                let lon = record.lon?;
                if !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
                    return None;
                }
                Some(TrackPoint {
                    lat,
                    lon,
                    t: record.t,
                    index,
                })
            })
            .collect();
        let track_bounds = fitbox_core::geo::GeoBounds::from_points(
            &track.iter().map(|p| (p.lat, p.lon)).collect::<Vec<_>>(),
        );

        let metric_ranges = MapMetric::ALL.map(|metric| percentile_range(records, metric));
        let power_curve = metrics::power_curve(records);
        let intervals = detect_intervals_in_records(records, athlete.ftp, athlete.max_hr);
        let segments = build_segments(&activity, &athlete);

        let duration = activity.elapsed_time();
        Session {
            activity: Arc::new(activity),
            athlete,
            summary,
            series: chart_series,
            formulas: Vec::new(),
            power_zones,
            heart_rate_zones,
            power_curve,
            channels,
            intervals,
            segments,
            track: Arc::new(track),
            track_bounds,
            metric_ranges,
            duration,
            pace,
        }
    }

    /// Preflight the entire preset before touching the channel list. Applying
    /// the same default twice is harmless, but a conflicting formula is not.
    pub fn apply_fields(&mut self, fields: &[Formula]) -> Result<(), FormulaError> {
        let mut merged = self.formulas.clone();
        for field in fields {
            if !merged.iter().any(|f| {
                f.id() == field.id()
                    && f.unit() == field.unit()
                    && f.expression() == field.expression()
            }) {
                field.clone().add_to(&mut merged)?;
            }
        }
        for field in merged.into_iter().skip(self.formulas.len()) {
            self.add_formula(field)?;
        }
        Ok(())
    }

    pub fn add_formula(&mut self, formula: Formula) -> Result<(), FormulaError> {
        formula.clone().add_to(&mut self.formulas)?;
        // Keep a slot per record for cursor lookup. The renderer treats the
        // non-finite marker as a pen lift. Exports use Option values directly.
        let points: Vec<_> = self
            .activity
            .records
            .iter()
            .zip(formula.evaluate(&self.activity))
            .map(|(r, v)| (r.t, v.unwrap_or(f64::NAN)))
            .collect();
        self.channels.add_formula(&formula, &points);
        self.series.insert(
            0,
            Series {
                id: formula.channel_id(),
                unit: formula.unit().into(),
                color: theme::hex(theme::CADENCE),
                source: ChannelSource::Derived,
                points: Arc::new(points),
                kind: SeriesKind::Line,
            },
        );
        Ok(())
    }

    pub fn remove_formula(&mut self, name: &str) {
        let id = format!("derived:{name}");
        self.formulas.retain(|f| f.id() != name);
        self.series.retain(|s| s.id != id);
        self.channels.channels.retain(|c| c.id != id);
    }

    /// Index of the record nearest to a time in seconds.
    pub fn record_index_at(&self, t: f64) -> Option<usize> {
        let records = &self.activity.records;
        if records.is_empty() {
            return None;
        }
        let pos = records.partition_point(|r| r.t < t);
        if pos == 0 {
            Some(0)
        } else if pos >= records.len() {
            Some(records.len() - 1)
        } else if (records[pos].t - t) < (t - records[pos - 1].t) {
            Some(pos)
        } else {
            Some(pos - 1)
        }
    }

    /// Normalised 0..1 position of a record's value for the map colour ramp.
    pub fn metric_norm(&self, metric: MapMetric, index: usize) -> f64 {
        let slot = MapMetric::ALL
            .iter()
            .position(|m| *m == metric)
            .unwrap_or(0);
        let (low, high) = self.metric_ranges[slot];
        let Some(record) = self.activity.records.get(index) else {
            return 0.5;
        };
        let Some(value) = metric.value(record) else {
            return 0.5;
        };
        if !(high > low) {
            return 0.5;
        }
        ((value - low) / (high - low)).clamp(0.0, 1.0)
    }

    /// Range shown in the map legend.
    pub fn metric_range(&self, metric: MapMetric) -> (f64, f64) {
        let slot = MapMetric::ALL
            .iter()
            .position(|m| *m == metric)
            .unwrap_or(0);
        self.metric_ranges[slot]
    }

    /// Selected FIT session view, when the UI is scoped to one segment.
    pub fn segment(&self, index: usize) -> Option<&SessionSegment> {
        self.segments.get(index)
    }

    /// Title shown in the sidebar and header.
    pub fn title(&self) -> String {
        if let Some(stream) = self.activity.strava {
            return format!("Strava · #{}", stream.id);
        }
        if let Some((code, hash)) = self
            .activity
            .file_name
            .strip_suffix(".fit")
            .and_then(|n| n.split_once('-'))
        {
            if hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()) {
                if let Some(connector) = fitbox_core::available_connectors()
                    .into_iter()
                    .find(|c| c.provider.code() == code)
                {
                    let date = self
                        .activity
                        .start_time
                        .map(|t| {
                            t.with_timezone(&chrono::Local)
                                .format("%Y-%m-%d · ")
                                .to_string()
                        })
                        .unwrap_or_default();
                    return format!("{} · {date}{}", connector.provider.label(), &hash[..8]);
                }
            }
        }
        self.activity.file_name.clone()
    }
}

#[allow(clippy::too_many_arguments)]
fn push_series(
    out: &mut Vec<Series>,
    id: &'static str,
    unit: &'static str,
    color: Hsla,
    kind: SeriesKind,
    source: ChannelSource,
    records: &[Record],
    value: impl Fn(&Record) -> Option<f64>,
) {
    let points = series::extract(records, value);
    if points.len() >= 2 {
        out.push(Series {
            id: id.to_string(),
            unit: unit.to_string(),
            color,
            kind,
            points: Arc::new(points),
            source,
        });
    }
}

fn append_developer_series(out: &mut Vec<Series>, activity: &Activity, channels: &ChannelRegistry) {
    const COLORS: [u32; 6] = [0xA78BFA, 0xF472B6, 0x60A5FA, 0x2DD4BF, 0xFBBF24, 0xFB7185];
    let developers: Vec<_> = channels
        .channels
        .iter()
        .filter(|channel| channel.source == ChannelSource::Developer && channel.sample_count >= 2)
        .collect();
    for (position, channel) in developers.into_iter().enumerate() {
        let points: Vec<(f64, f64)> = activity
            .records
            .iter()
            .filter_map(|record| {
                let sample = record.developer_fields.iter().find(|sample| {
                    sample.name == channel.name
                        && match (sample.developer_data_index, channel.developer_data_index) {
                            (Some(sample_index), Some(channel_index)) => {
                                sample_index == channel_index
                            }
                            _ => true,
                        }
                        && match (
                            sample.field_definition_number,
                            channel.field_definition_number,
                        ) {
                            (Some(sample_number), Some(channel_number)) => {
                                sample_number == channel_number
                            }
                            _ => true,
                        }
                })?;
                sample.value.is_finite().then_some((record.t, sample.value))
            })
            .collect();
        if points.len() >= 2 {
            out.push(Series {
                id: channel.id.clone(),
                unit: channel.unit.clone(),
                color: theme::hex(COLORS[position % COLORS.len()]),
                kind: SeriesKind::Line,
                points: Arc::new(points),
                source: ChannelSource::Developer,
            });
        }
    }
}

fn append_hrv_series(out: &mut Vec<Series>, activity: &Activity) {
    let mut points = Vec::new();
    for sample in &activity.hrv_samples {
        let Some(message_t) = sample.t else {
            continue;
        };
        let intervals: Vec<f64> = sample
            .rr_intervals
            .iter()
            .copied()
            .filter(|seconds| seconds.is_finite() && *seconds >= 0.2 && *seconds <= 10.0)
            .collect();
        if intervals.is_empty() {
            continue;
        }
        // FIT HRV messages timestamp the end of a short RR block. Expand the
        // block backwards so every RR interval has a truthful clock position.
        let mut cursor = message_t - intervals.iter().sum::<f64>();
        for seconds in intervals {
            cursor += seconds;
            points.push((cursor, seconds * 1000.0));
        }
    }
    points.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    if points.len() >= 2 {
        out.push(Series {
            id: "hrv:rr".to_string(),
            unit: "ms".to_string(),
            color: theme::hex(0xF472B6),
            kind: SeriesKind::Line,
            points: Arc::new(points),
            source: ChannelSource::Hrv,
        });
    }
}

fn build_segments(activity: &Activity, athlete: &Athlete) -> Vec<SessionSegment> {
    let total = activity.records.len();
    if activity.sessions.is_empty() {
        return vec![build_segment(
            activity,
            athlete,
            0,
            activity.sport,
            activity.sub_sport.clone(),
            0,
            total,
            activity.session.as_ref(),
        )];
    }
    activity
        .sessions
        .iter()
        .enumerate()
        .map(|(index, session)| {
            let start = session.record_start.min(total);
            let end = session.record_end.min(total).max(start);
            let sport = session
                .sport
                .as_deref()
                .map(Sport::from_fit_name)
                .unwrap_or(activity.sport);
            build_segment(
                activity,
                athlete,
                index,
                sport,
                session
                    .sub_sport
                    .clone()
                    .or_else(|| activity.sub_sport.clone()),
                start,
                end,
                Some(session),
            )
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn build_segment(
    activity: &Activity,
    athlete: &Athlete,
    index: usize,
    sport: Sport,
    sub_sport: Option<String>,
    record_start: usize,
    record_end: usize,
    session: Option<&fitbox_core::model::Session>,
) -> SessionSegment {
    let records = &activity.records[record_start..record_end];
    let summary = metrics::summarize_slice(records, session, athlete);
    let has_power = records.iter().any(|record| record.power.is_some());
    let has_heart_rate = records.iter().any(|record| record.heart_rate.is_some());
    let power_zones = athlete.ftp.filter(|_| has_power).map(|ftp| {
        let zones = metrics::power_zones(ftp);
        let seconds = metrics::time_in_zones(records, |record| record.power, &zones);
        let total = seconds.iter().sum();
        ZoneData {
            zones,
            seconds,
            total,
        }
    });
    let heart_rate_zones = athlete.max_hr.filter(|_| has_heart_rate).map(|max| {
        let zones = metrics::heart_rate_zones(max);
        let seconds = metrics::time_in_zones(records, |record| record.heart_rate, &zones);
        let total = seconds.iter().sum();
        ZoneData {
            zones,
            seconds,
            total,
        }
    });
    let track: Vec<TrackPoint> = records
        .iter()
        .enumerate()
        .filter_map(|(offset, record)| {
            let lat = record.lat?;
            let lon = record.lon?;
            if !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
                return None;
            }
            Some(TrackPoint {
                lat,
                lon,
                t: record.t,
                index: record_start + offset,
            })
        })
        .collect();
    let track_bounds = fitbox_core::geo::GeoBounds::from_points(
        &track
            .iter()
            .map(|point| (point.lat, point.lon))
            .collect::<Vec<_>>(),
    );
    let start_t = records
        .first()
        .map(|record| record.t)
        .or_else(|| session.map(|value| value.start_t))
        .unwrap_or(0.0);
    let end_t = records
        .last()
        .map(|record| record.t)
        .or_else(|| session.map(|value| value.end_t))
        .unwrap_or(start_t);
    SessionSegment {
        index,
        sport,
        sub_sport,
        record_start,
        record_end,
        start_t,
        end_t,
        summary,
        power_zones,
        heart_rate_zones,
        power_curve: metrics::power_curve(records),
        intervals: detect_intervals_in_records(records, athlete.ftp, athlete.max_hr),
        track: Arc::new(track),
        track_bounds,
        metric_ranges: MapMetric::ALL.map(|metric| percentile_range(records, metric)),
        pace: sport.prefers_pace(),
    }
}

/// Fifth and ninety-fifth percentile of a channel, which keeps outliers from
/// flattening the colour ramp.
fn percentile_range(records: &[Record], metric: MapMetric) -> (f64, f64) {
    let mut values: Vec<f64> = records.iter().filter_map(|r| metric.value(r)).collect();
    if values.is_empty() {
        return (0.0, 1.0);
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let low = values[(values.len() - 1) * 5 / 100];
    let high = values[(values.len() - 1) * 95 / 100];
    if high > low {
        (low, high)
    } else {
        (low, low + 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_series_keep_sample_positions_and_never_replace_source_channels() {
        let mut a = fitbox_core::parse_activity(
            "ride.fit".into(),
            &fitbox_core::synth::sample_file(Default::default()),
        )
        .unwrap();
        a.records[1].power = None;
        let mut session = Session::new(a);
        let count = session.series.len();
        let n = session.activity.records.len();
        session
            .add_formula("power[kW]=power/1000".parse().unwrap())
            .unwrap();
        assert_eq!(
            session.add_formula("power=1".parse().unwrap()),
            Err(FormulaError::Duplicate)
        );
        let chart = &session.series[0];
        assert_eq!(chart.source, ChannelSource::Derived);
        assert!(chart.points[1].1.is_nan());
        assert_eq!(chart.points.len(), n);
        assert!(!chart.has_samples(Some((0., 1.))));
        assert!(chart.has_samples(Some((0., 2.))));
        let points = chart.scoped_points(Some((10., 20.)));
        let visible = series::clip_range(points, 10., 20.);
        assert_eq!(visible.len(), 11);
        assert_eq!(visible.first().unwrap().0, 10.);
        assert_eq!(visible.last().unwrap().0, 20.);
        let descriptor = session.channels.channel("derived:power").unwrap();
        assert_eq!(descriptor.sample_count, n - 1);
        assert_eq!(descriptor.unit, "kW");
        session
            .apply_fields(&["power[kW]=power/1000".parse().unwrap()])
            .unwrap();
        assert_eq!(
            session.apply_fields(&["v=speed".parse().unwrap(), "power=1".parse().unwrap()]),
            Err(FormulaError::Duplicate)
        );
        assert_eq!(session.formulas.len(), 1);
        assert!(session.channels.channel("derived:v").is_none());
        session.remove_formula("power");
        assert!(session.formulas.is_empty());
        assert_eq!(session.series.len(), count);
        assert!(session.channels.channel("derived:power").is_none());
        assert_eq!(
            session.channels.channel("power").unwrap().source,
            ChannelSource::Native
        );
    }
}
