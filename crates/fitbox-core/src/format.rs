//! Formatting helpers shared by the UI and the CLI summary.

use chrono::{DateTime, FixedOffset, Utc};

/// Format seconds as `h:mm:ss`, dropping the hour when it is zero.
pub fn duration(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Format seconds as a compact `1h 05m` / `12m 30s` label.
pub fn duration_compact(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

/// Format metres as kilometres with two decimals.
pub fn distance_km(metres: f64) -> String {
    format!("{:.2}", metres / 1000.0)
}

/// Format a distance with an automatic metre / kilometre unit.
pub fn distance(metres: f64) -> String {
    if metres >= 1000.0 {
        format!("{:.2} km", metres / 1000.0)
    } else {
        format!("{:.0} m", metres)
    }
}

/// Format speed in m/s as a pace in minutes per kilometre, such as `4'35"`.
pub fn pace(speed_ms: f64) -> String {
    if speed_ms <= 0.05 {
        return "--'--\"".to_string();
    }
    let secs_per_km = 1000.0 / speed_ms;
    if !secs_per_km.is_finite() || secs_per_km > 59.0 * 60.0 {
        return "--'--\"".to_string();
    }
    let total = secs_per_km.round() as u64;
    format!("{}'{:02}\"", total / 60, total % 60)
}

/// Format speed in m/s as kilometres per hour.
pub fn speed(speed_ms: f64) -> String {
    format!("{:.1}", speed_ms * 3.6)
}

/// Format an altitude or elevation gain in metres.
pub fn elevation(metres: f64) -> String {
    format!("{:.0}", metres)
}

/// Format a rounded integer with no decimals.
pub fn integer(value: f64) -> String {
    format!("{:.0}", value)
}

/// Format a value with one decimal.
pub fn one_decimal(value: f64) -> String {
    format!("{:.1}", value)
}

/// Format a percentage with no decimals.
pub fn percent(fraction: f64) -> String {
    format!("{:.0}%", fraction * 100.0)
}

fn fixed_offset(offset_hours: i32) -> FixedOffset {
    FixedOffset::east_opt(offset_hours * 3600).unwrap_or_else(|| {
        FixedOffset::east_opt(0).expect("UTC offset is always valid")
    })
}

/// Format a timestamp in a fixed offset, for example `2026-12-11 08:30`.
pub fn datetime(dt: DateTime<Utc>, offset_hours: i32) -> String {
    dt.with_timezone(&fixed_offset(offset_hours))
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

/// Format a timestamp as `HH:MM:SS` in a fixed offset.
pub fn clock(dt: DateTime<Utc>, offset_hours: i32) -> String {
    dt.with_timezone(&fixed_offset(offset_hours))
        .format("%H:%M:%S")
        .to_string()
}
