//! Derived, immutable view of one activity: everything the UI draws.

use std::sync::Arc;

use fitbox_core::format;
use fitbox_core::metrics::{self, Athlete, BestEffort, Summary, Zone};
use fitbox_core::model::{Activity, Record};
use fitbox_core::series;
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
    pub id: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub color: Hsla,
    pub kind: SeriesKind,
    pub points: Arc<Vec<(f64, f64)>>,
}

impl Series {
    /// Format a value with the unit the chart shows.
    pub fn format(&self, value: f64, pace: bool) -> String {
        match self.id {
            "speed" if pace => format::pace(value),
            "speed" => format::speed(value),
            "altitude" | "grade" => format::elevation(value),
            "temperature" => format::one_decimal(value),
            _ => format::integer(value),
        }
    }

    /// Unit label shown next to the current value.
    pub fn unit_label(&self, pace: bool) -> &'static str {
        match self.id {
            "speed" if pace => "/km",
            "speed" => "km/h",
            "altitude" => "m",
            "grade" => "%",
            "temperature" => "°C",
            "heart_rate" => "bpm",
            "power" => "W",
            "cadence" => "rpm",
            _ => self.unit,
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

    pub fn label(self) -> &'static str {
        match self {
            MapMetric::Speed => "速度",
            MapMetric::Power => "功率",
            MapMetric::HeartRate => "心率",
            MapMetric::Altitude => "海拔",
        }
    }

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

/// An activity plus every derived series, computed once on load.
pub struct Session {
    pub activity: Arc<Activity>,
    pub athlete: Athlete,
    pub summary: Summary,
    pub series: Vec<Series>,
    pub power_zones: Option<ZoneData>,
    pub heart_rate_zones: Option<ZoneData>,
    pub power_curve: Vec<BestEffort>,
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

        let mut chart_series = Vec::new();
        push_series(
            &mut chart_series,
            "altitude",
            "海拔",
            "m",
            theme::hex(theme::ALTITUDE),
            SeriesKind::Area,
            records,
            |r| r.altitude,
        );
        push_series(
            &mut chart_series,
            "speed",
            "速度",
            "m/s",
            theme::hex(theme::SPEED),
            SeriesKind::Line,
            records,
            |r| r.speed,
        );
        push_series(
            &mut chart_series,
            "power",
            "功率",
            "W",
            theme::hex(theme::POWER),
            SeriesKind::Line,
            records,
            |r| r.power,
        );
        push_series(
            &mut chart_series,
            "heart_rate",
            "心率",
            "bpm",
            theme::hex(theme::HEART_RATE),
            SeriesKind::Line,
            records,
            |r| r.heart_rate,
        );
        push_series(
            &mut chart_series,
            "cadence",
            "踏频",
            "rpm",
            theme::hex(theme::CADENCE),
            SeriesKind::Line,
            records,
            |r| r.cadence,
        );
        push_series(
            &mut chart_series,
            "temperature",
            "温度",
            "°C",
            theme::hex(theme::TEMPERATURE),
            SeriesKind::Line,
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
                id: "grade",
                label: "坡度",
                unit: "%",
                color: theme::hex(theme::GRADE),
                kind: SeriesKind::Area,
                points: Arc::new(grade_points),
            });
        }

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
        let heart_rate_zones = athlete.max_hr.filter(|_| activity.has_heart_rate()).map(|max| {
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

        let duration = activity.elapsed_time();
        Session {
            activity: Arc::new(activity),
            athlete,
            summary,
            series: chart_series,
            power_zones,
            heart_rate_zones,
            power_curve,
            track: Arc::new(track),
            track_bounds,
            metric_ranges,
            duration,
            pace,
        }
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

    /// Title shown in the sidebar and header.
    pub fn title(&self) -> String {
        self.activity.file_name.clone()
    }

    /// Sport, date, and device in one line.
    pub fn subtitle(&self, offset_hours: i32) -> String {
        let mut parts = vec![self.activity.sport.label().to_string()];
        if let Some(start) = self.activity.start_time {
            parts.push(format::datetime(start, offset_hours));
        }
        if let Some(device) = &self.activity.device_name {
            parts.push(device.clone());
        }
        parts.join(" · ")
    }
}

#[allow(clippy::too_many_arguments)]
fn push_series(
    out: &mut Vec<Series>,
    id: &'static str,
    label: &'static str,
    unit: &'static str,
    color: Hsla,
    kind: SeriesKind,
    records: &[Record],
    value: impl Fn(&Record) -> Option<f64>,
) {
    let points = series::extract(records, value);
    if points.len() >= 2 {
        out.push(Series {
            id,
            label,
            unit,
            color,
            kind,
            points: Arc::new(points),
        });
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
