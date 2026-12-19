//! Read-only exports and repair previews.
//!
//! FitBox never rewrites the source FIT file. This module creates sidecar
//! outputs (JSON, CSV, GPX) and reports issues that a future safe-copy repair
//! workflow could preview without modifying the original.

use std::fmt::Write;

use serde_json::json;
use thiserror::Error;

use crate::metrics::{self, Athlete};
use crate::model::Activity;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RepairPreview {
    pub issues: Vec<String>,
    pub can_export: bool,
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("could not serialize export: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn repair_preview(activity: &Activity) -> RepairPreview {
    let mut issues = Vec::new();
    if activity.records.is_empty() {
        issues.push("no_records".to_string());
    }
    if !activity.has_gps() {
        issues.push("no_gps".to_string());
    }
    if !activity.has_power() {
        issues.push("no_power".to_string());
    }
    if !activity.has_heart_rate() {
        issues.push("no_heart_rate".to_string());
    }
    if let Some(warning) = &activity.parse_warning {
        issues.push(warning.clone());
    }
    RepairPreview {
        can_export: !activity.records.is_empty(),
        issues,
    }
}

pub fn export_json(activity: &Activity) -> Result<String, ExportError> {
    let athlete = Athlete::from_activity(activity);
    let summary = metrics::summarize(activity, &athlete);
    let value = json!({
        "file_name": activity.file_name,
        "file_size": activity.file_size,
        "sport": activity.sport_name,
        "sub_sport": activity.sub_sport,
        "start_time": activity.start_time.map(|time| time.to_rfc3339()),
        "device_name": activity.device_name,
        "manufacturer": activity.manufacturer,
        "record_count": activity.records.len(),
        "lap_count": activity.laps.len(),
        "session_count": activity.sessions.len(),
        "summary": {
            "distance_m": summary.distance,
            "moving_time_s": summary.moving_time,
            "elapsed_time_s": summary.elapsed_time,
            "ascent_m": summary.ascent,
            "descent_m": summary.descent,
            "avg_power_w": summary.avg_power,
            "max_power_w": summary.max_power,
            "normalized_power_w": summary.normalized_power,
            "avg_heart_rate_bpm": summary.avg_heart_rate,
            "max_heart_rate_bpm": summary.max_heart_rate,
            "tss": summary.tss,
        },
        "repair_preview": {
            "issues": repair_preview(activity).issues,
        }
    });
    serde_json::to_string_pretty(&value).map_err(ExportError::Json)
}

pub fn export_csv(activity: &Activity) -> String {
    let mut out = String::from(
        "t,timestamp,lat,lon,distance_m,speed_ms,altitude_m,heart_rate_bpm,power_w,cadence_rpm,temperature_c\n",
    );
    for record in &activity.records {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{}",
            record.t,
            record.timestamp.to_rfc3339(),
            optional(record.lat),
            optional(record.lon),
            optional(record.distance),
            optional(record.speed),
            optional(record.altitude),
            optional(record.heart_rate),
            optional(record.power),
            optional(record.cadence),
            optional(record.temperature),
        );
    }
    out
}

pub fn export_gpx(activity: &Activity) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(
        "<gpx version=\"1.1\" creator=\"FitBox\" xmlns=\"http://www.topografix.com/GPX/1/1\">\n",
    );
    out.push_str("  <trk>\n");
    out.push_str("    <name>");
    out.push_str(&xml_escape(&activity.file_name));
    out.push_str("</name>\n");
    out.push_str("    <trkseg>\n");
    for record in &activity.records {
        let (Some(lat), Some(lon)) = (record.lat, record.lon) else {
            continue;
        };
        out.push_str("      <trkpt lat=\"");
        out.push_str(&format!("{lat:.7}"));
        out.push_str("\" lon=\"");
        out.push_str(&format!("{lon:.7}"));
        out.push_str("\">\n");
        if let Some(altitude) = record.altitude {
            out.push_str("        <ele>");
            out.push_str(&format!("{altitude:.1}"));
            out.push_str("</ele>\n");
        }
        out.push_str("        <time>");
        out.push_str(&record.timestamp.to_rfc3339());
        out.push_str("</time>\n");
        out.push_str("      </trkpt>\n");
    }
    out.push_str("    </trkseg>\n  </trk>\n</gpx>\n");
    out
}

fn optional(value: Option<f64>) -> String {
    value
        .filter(|value| value.is_finite())
        .map(|value| value.to_string())
        .unwrap_or_default()
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn smoke_activity() -> Activity {
        let bytes = crate::synth::sample_file(Default::default());
        crate::parse::parse_activity("smoke.fit".to_string(), &bytes).expect("parse smoke")
    }

    #[test]
    fn json_export_includes_summary_and_repair_preview() {
        let activity = smoke_activity();

        let json = export_json(&activity).expect("json export");
        let value: Value = serde_json::from_str(&json).expect("valid json");

        assert_eq!(value["file_name"], "smoke.fit");
        assert!(value["summary"]["distance_m"].as_f64().unwrap() > 0.0);
        assert!(value["repair_preview"]["issues"].is_array());
    }

    #[test]
    fn csv_and_gpx_exports_are_sidecar_outputs() {
        let activity = smoke_activity();

        let csv = export_csv(&activity);
        let gpx = export_gpx(&activity);

        assert!(csv.starts_with("t,timestamp,lat,lon"));
        assert!(csv.lines().count() > 1);
        assert!(gpx.contains("<trkpt lat="));
        assert!(gpx.contains("</gpx>"));
    }

    #[test]
    fn repair_preview_does_not_claim_to_rewrite_source() {
        let activity = smoke_activity();

        let preview = repair_preview(&activity);

        assert!(preview.can_export);
        assert!(!preview.issues.iter().any(|issue| issue.contains("rewrite")));
    }
}
