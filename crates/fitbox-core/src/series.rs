//! Series extraction, smoothing, and downsampling for charts.

use crate::model::Record;

/// Extract `(t, value)` points from records with a channel accessor.
pub fn extract(records: &[Record], value: impl Fn(&Record) -> Option<f64>) -> Vec<(f64, f64)> {
    records
        .iter()
        .filter_map(|r| value(r).map(|v| (r.t, v)))
        .collect()
}

/// Extract `(t, value)` points, carrying the previous value across short gaps
/// so that brief dropouts do not break a line.
pub fn extract_filled(
    records: &[Record],
    value: impl Fn(&Record) -> Option<f64>,
    max_gap: f64,
) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(records.len());
    let mut last: Option<(f64, f64)> = None;
    for r in records {
        match value(r) {
            Some(v) => {
                last = Some((r.t, v));
                out.push((r.t, v));
            }
            None => {
                if let Some((lt, lv)) = last {
                    if r.t - lt <= max_gap {
                        out.push((r.t, lv));
                    }
                }
            }
        }
    }
    out
}

/// Centred moving average over `window` samples (odd, at least 1).
pub fn smooth(points: &[(f64, f64)], window: usize) -> Vec<(f64, f64)> {
    if window <= 1 || points.len() < 3 {
        return points.to_vec();
    }
    let half = window / 2;
    // Prefix sums keep the cost linear regardless of window size.
    let mut prefix = Vec::with_capacity(points.len() + 1);
    prefix.push(0.0);
    for (_, v) in points {
        prefix.push(prefix.last().copied().unwrap_or(0.0) + v);
    }
    let n = points.len();
    (0..n)
        .map(|i| {
            let lo = i.saturating_sub(half);
            let hi = (i + half + 1).min(n);
            let sum = prefix[hi] - prefix[lo];
            (points[i].0, sum / (hi - lo) as f64)
        })
        .collect()
}

/// Reduce a series to at most `max_points` samples while preserving peaks.
///
/// Each bucket keeps its minimum and maximum sample (in time order), so the
/// rendered line has the same silhouette as the full series.
pub fn downsample(points: &[(f64, f64)], max_points: usize) -> Vec<(f64, f64)> {
    if max_points < 4 || points.len() <= max_points {
        return points.to_vec();
    }
    let buckets = (max_points / 2).max(2);
    let n = points.len();
    let mut out = Vec::with_capacity(max_points + 2);
    out.push(points[0]);
    for b in 0..buckets {
        let lo = b * n / buckets;
        let hi = ((b + 1) * n / buckets).min(n);
        if lo >= hi {
            continue;
        }
        let slice = &points[lo..hi];
        let mut min = slice[0];
        let mut max = slice[0];
        for p in slice {
            if p.1 < min.1 {
                min = *p;
            }
            if p.1 > max.1 {
                max = *p;
            }
        }
        if min.0 <= max.0 {
            out.push(min);
            if max.0 != min.0 {
                out.push(max);
            }
        } else {
            out.push(max);
            out.push(min);
        }
    }
    out.push(points[n - 1]);
    out
}

/// Clamp points to a visible x range, keeping one sample on each side so the
/// line enters and leaves the viewport without a gap.
pub fn clip_range(points: &[(f64, f64)], x_min: f64, x_max: f64) -> Vec<(f64, f64)> {
    if points.is_empty() {
        return Vec::new();
    }
    let start = points.partition_point(|p| p.0 < x_min);
    let end = points.partition_point(|p| p.0 <= x_max);
    let lo = start.saturating_sub(1);
    let hi = (end + 1).min(points.len());
    points[lo..hi].to_vec()
}

/// Value range of a series, ignoring non-finite samples.
pub fn value_range(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for (_, v) in points {
        if v.is_finite() {
            min = min.min(*v);
            max = max.max(*v);
        }
    }
    if min <= max {
        Some((min, max))
    } else {
        None
    }
}
