//! Evidence-preserving comparison of two activities.
//!
//! Comparison curves are normalised onto elapsed time or recorded distance.
//! Missing channel values stay missing: the aligner never substitutes zero or
//! invents a distance axis when the source records do not contain one.

use crate::metrics::Summary;
use crate::model::Record;

/// Horizontal alignment used by comparison charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    ElapsedTime,
    Distance,
}

/// Standard record channels available for comparison overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareChannel {
    Speed,
    Power,
    HeartRate,
    Altitude,
}

impl CompareChannel {
    pub const ALL: [CompareChannel; 4] = [
        CompareChannel::Speed,
        CompareChannel::Power,
        CompareChannel::HeartRate,
        CompareChannel::Altitude,
    ];

    pub fn key(self) -> &'static str {
        match self {
            CompareChannel::Speed => "speed",
            CompareChannel::Power => "power",
            CompareChannel::HeartRate => "heart_rate",
            CompareChannel::Altitude => "altitude",
        }
    }

    pub fn value(self, record: &Record) -> Option<f64> {
        match self {
            CompareChannel::Speed => record.speed,
            CompareChannel::Power => record.power,
            CompareChannel::HeartRate => record.heart_rate,
            CompareChannel::Altitude => record.altitude,
        }
    }
}

/// One normalised grid position (`progress` 0..=1) with both source values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignedPoint {
    pub progress: f64,
    pub a: Option<f64>,
    pub b: Option<f64>,
}

/// One channel aligned across two activities.
#[derive(Debug, Clone)]
pub struct AlignedComparison {
    pub channel: CompareChannel,
    pub alignment: Alignment,
    pub points: Vec<AlignedPoint>,
}

impl AlignedComparison {
    pub fn has_overlap(&self) -> bool {
        self.points
            .iter()
            .any(|point| point.a.is_some() && point.b.is_some())
    }
}

/// Directionless delta for one overview metric.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MetricDelta {
    pub key: &'static str,
    pub a: Option<f64>,
    pub b: Option<f64>,
    /// `a - b`, present only when both activities have the metric.
    pub delta: Option<f64>,
    pub percent: Option<f64>,
}

/// A window where two normalised comparison curves diverge most.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Divergence {
    pub start_progress: f64,
    pub end_progress: f64,
    /// Mean normalised absolute difference in the window (0..=1).
    pub mean_difference: f64,
}

/// Align one channel from two timelines onto a shared 0..=1 axis.
pub fn align_channel(
    records_a: &[Record],
    records_b: &[Record],
    channel: CompareChannel,
    alignment: Alignment,
    samples: usize,
) -> AlignedComparison {
    let samples = samples.clamp(2, 400);
    let a = aligned_points(records_a, channel, alignment, samples);
    let b = aligned_points(records_b, channel, alignment, samples);
    let points = if a.len() != b.len() || a.is_empty() {
        Vec::new()
    } else {
        a.into_iter()
            .zip(b)
            .map(|((progress, a), (_, b))| AlignedPoint { progress, a, b })
            .collect()
    };
    AlignedComparison {
        channel,
        alignment,
        points,
    }
}

/// Overview metric differences in a stable display order.
pub fn compare_metrics(a: &Summary, b: &Summary) -> Vec<MetricDelta> {
    [
        (
            "distance",
            a.has_distance.then_some(a.distance),
            b.has_distance.then_some(b.distance),
        ),
        (
            "moving_time",
            a.has_motion.then_some(a.moving_time),
            b.has_motion.then_some(b.moving_time),
        ),
        ("avg_speed", a.avg_speed, b.avg_speed),
        ("avg_power", a.avg_power, b.avg_power),
        ("normalized_power", a.normalized_power, b.normalized_power),
        ("avg_heart_rate", a.avg_heart_rate, b.avg_heart_rate),
        (
            "ascent",
            a.has_ascent.then_some(a.ascent),
            b.has_ascent.then_some(b.ascent),
        ),
        ("intensity_factor", a.intensity_factor, b.intensity_factor),
        ("tss", a.tss, b.tss),
    ]
    .into_iter()
    .map(|(key, a, b)| {
        let delta = match (a, b) {
            (Some(a), Some(b)) => Some(a - b),
            _ => None,
        };
        let percent = delta.and_then(|delta| {
            let b = b?;
            (b.abs() > 1e-9).then_some(delta / b)
        });
        MetricDelta {
            key,
            a,
            b,
            delta,
            percent,
        }
    })
    .collect()
}

/// Find the highest-difference fixed window after normalising each curve.
pub fn largest_divergence(comparison: &AlignedComparison) -> Option<Divergence> {
    if comparison.points.len() < 5 {
        return None;
    }
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for point in &comparison.points {
        for value in [point.a, point.b]
            .into_iter()
            .flatten()
            .filter(|v| v.is_finite())
        {
            low = low.min(value);
            high = high.max(value);
        }
    }
    let span = high - low;
    if !(span > 1e-9) {
        return None;
    }
    let window = (comparison.points.len() / 10)
        .max(5)
        .min(comparison.points.len());
    let mut best: Option<(f64, usize)> = None;
    for start in 0..=(comparison.points.len() - window) {
        let mut sum = 0.0;
        let mut count = 0usize;
        for point in &comparison.points[start..start + window] {
            if let (Some(a), Some(b)) = (point.a, point.b) {
                sum += ((a - b) / span).abs();
                count += 1;
            }
        }
        if count == 0 {
            continue;
        }
        let mean = sum / count as f64;
        if best.is_none_or(|(current, _)| mean > current) {
            best = Some((mean, start));
        }
    }
    let (mean_difference, start) = best?;
    Some(Divergence {
        start_progress: comparison.points[start].progress,
        end_progress: comparison.points[(start + window - 1).min(comparison.points.len() - 1)]
            .progress,
        mean_difference,
    })
}

fn aligned_points(
    records: &[Record],
    channel: CompareChannel,
    alignment: Alignment,
    samples: usize,
) -> Vec<(f64, Option<f64>)> {
    let raw_axis = |record: &Record| match alignment {
        Alignment::ElapsedTime => Some(record.t),
        Alignment::Distance => record.distance.filter(|value| value.is_finite()),
    };
    let mut knots: Vec<(f64, Option<f64>)> = records
        .iter()
        .filter_map(|record| {
            let axis = raw_axis(record)?;
            Some((
                axis,
                channel.value(record).filter(|value| value.is_finite()),
            ))
        })
        .collect();
    if knots.len() < 2 {
        return Vec::new();
    }
    let first = knots.first().map(|k| k.0).unwrap_or(0.0);
    let last = knots.last().map(|k| k.0).unwrap_or(0.0);
    let span = last - first;
    if alignment == Alignment::Distance && span <= 0.0 {
        return Vec::new();
    }
    if !(span > 1e-9) {
        return Vec::new();
    }
    for knot in &mut knots {
        knot.0 = ((knot.0 - first) / span).clamp(0.0, 1.0);
    }
    (0..=samples)
        .map(|index| {
            let progress = index as f64 / samples as f64;
            (progress, nearest_value(&knots, progress))
        })
        .collect()
}

fn nearest_value(knots: &[(f64, Option<f64>)], progress: f64) -> Option<f64> {
    let position = knots.partition_point(|knot| knot.0 < progress);
    let candidate = if position == 0 {
        0
    } else if position >= knots.len() {
        knots.len() - 1
    } else if (knots[position].0 - progress).abs() < (progress - knots[position - 1].0).abs() {
        position
    } else {
        position - 1
    };
    knots[candidate].1
}
