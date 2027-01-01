//! Read-only exports and repair previews.
//!
//! FitBox never rewrites the source FIT file. Save completed output beside
//! the destination and publish only when the requested name is still free.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::io::{self, Write as _};
use std::path::Path;

use serde_json::json;
use thiserror::Error;

use crate::metrics::{self, Athlete};
use crate::model::{Activity, DeveloperSample};
use crate::Formula;

/// Never truncate an existing file, even if the file chooser confirmed a
/// replacement, the name aliases the source, or another writer wins the race.
pub fn write_new_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    temporary.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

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

/// The UI summary uses numeric placeholders for several totals. Export only
/// totals with evidence, and never substitute the final sport's totals for
/// those of a multisport activity.
pub struct ExportSummary {
    pub stats: metrics::Summary,
    pub distance: Option<f64>,
    pub moving: Option<f64>,
    pub ascent: Option<f64>,
    pub descent: Option<f64>,
    pub ftp_source: Option<&'static str>,
}

pub fn export_summary(activity: &Activity) -> ExportSummary {
    let records = &activity.records;
    let session = match activity.sessions.as_slice() {
        [] => activity.session.as_ref(),
        [session] => Some(session),
        _ => None,
    };
    let athlete = Athlete::from_activity(activity);
    let stats = metrics::summarize_slice(records, session, &athlete);
    let has_altitude = records.iter().filter_map(|r| r.altitude).nth(1).is_some();
    ExportSummary {
        distance: crate::repair::distance_span(records).or_else(|| session?.total_distance),
        moving: stats.has_motion.then_some(stats.moving_time),
        ascent: session
            .and_then(|s| s.total_ascent)
            .or_else(|| has_altitude.then_some(stats.ascent)),
        descent: session
            .and_then(|s| s.total_descent)
            .or_else(|| has_altitude.then_some(stats.descent)),
        ftp_source: athlete.ftp.map(|_| match athlete.ftp_source {
            metrics::ValueSource::FromFile => "Native",
            metrics::ValueSource::Estimated => "Estimated",
            metrics::ValueSource::User => "User",
        }),
        stats,
    }
}

pub fn export_json(activity: &Activity) -> Result<String, ExportError> {
    export_json_with_fields(activity, &[])
}

pub fn export_json_with_fields(
    activity: &Activity,
    fields: &[Formula],
) -> Result<String, ExportError> {
    let export = export_summary(activity);
    let summary = &export.stats;
    let source = if activity.strava.is_some() {
        "Strava"
    } else {
        "Native"
    };
    let mut value = json!({
        "file_name": activity.file_name,
        "file_size": activity.file_size,
        "sport": if activity.sessions.len() > 1 { "multisport" } else { &activity.sport_name },
        "sub_sport": match activity.sessions.as_slice() {
            [session] => session.sub_sport.as_ref().or(activity.sub_sport.as_ref()),
            [] => activity.sub_sport.as_ref(),
            _ => None,
        },
        "start_time": activity.start_time.map(|time| time.to_rfc3339()),
        "device_name": activity.device_name,
        "manufacturer": activity.manufacturer,
        "record_count": activity.records.len(),
        "lap_count": activity.laps.len(),
        "session_count": activity.sessions.len(),
        "sessions": activity.sessions.iter().map(|s| json!({
            "sport": s.sport, "sub_sport": s.sub_sport,
            "start_s": s.start_t, "end_s": s.end_t,
            "record_count": s.record_end.saturating_sub(s.record_start),
        })).collect::<Vec<_>>(),
        "sources": {
            "distance": export.distance.map(|_| if activity.distance_derived_from_gps { "Derived" } else { source }),
            "speed": activity.records.iter().any(|r| r.speed.is_some()).then_some(if activity.speed_derived_from_distance { "Derived" } else { source }),
            "power": activity.has_power().then_some(if activity.strava.is_some_and(|s| s.device_watts == Some(false)) { "Estimated" } else { source }),
            "records": source,
            "ftp": export.ftp_source,
            "normalized_power": summary.normalized_power.map(|_| "Derived"),
        },
        "summary": {
            "distance_m": export.distance,
            "moving_time_s": export.moving,
            "elapsed_time_s": (!activity.records.is_empty()).then_some(summary.elapsed_time),
            "ascent_m": export.ascent,
            "descent_m": export.descent,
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
    if !fields.is_empty() {
        value["derived_fields"] = serde_json::Value::Array(
            fields
                .iter()
                .map(|field| {
                    let samples = field.evaluate(activity);
                    let finite = || samples.iter().flatten().copied();
                    json!({
                        "id": field.channel_id(), "source": "Derived", "unit": field.unit(),
                        "expression": field.expression(), "sample_count": finite().count(),
                        "min": finite().reduce(f64::min), "max": finite().reduce(f64::max),
                    })
                })
                .collect(),
        );
    }
    serde_json::to_string_pretty(&value).map_err(ExportError::Json)
}

fn developer_key(s: &DeveloperSample) -> (Option<u8>, Option<u8>, &str) {
    (
        s.developer_data_index,
        s.field_definition_number,
        s.name.as_str(),
    )
}

pub fn export_csv(activity: &Activity) -> String {
    export_csv_with_fields(activity, &[])
}

pub fn export_csv_with_fields(activity: &Activity, fields: &[Formula]) -> String {
    let mut out = String::from(
        "t,timestamp,lat,lon,distance_m,speed_ms,altitude_m,heart_rate_bpm,power_w,cadence_rpm,temperature_c",
    );
    let developer: BTreeSet<_> = activity
        .records
        .iter()
        .flat_map(|r| r.developer_fields.iter().map(developer_key))
        .collect();
    let id = |code: Option<u8>| code.map(|v| v.to_string()).unwrap_or_default();
    for &(index, field, name) in &developer {
        let _ = write!(
            out,
            ",\"dev:{}:{}:{}\"",
            id(index),
            id(field),
            name.replace('"', "\"\"")
        );
    }
    let computed: Vec<_> = fields
        .iter()
        .map(|field| {
            let _ = write!(out, ",{}", field.channel_id());
            field.evaluate(activity)
        })
        .collect();
    out.push('\n');
    for (index, record) in activity.records.iter().enumerate() {
        let _ = write!(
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
        // Keep HRV on its independent timeline. Only record samples belong here.
        for &key in &developer {
            let sample = record
                .developer_fields
                .iter()
                .find(|s| developer_key(s) == key);
            out.push(',');
            out.push_str(&optional(sample.map(|s| s.value)));
        }
        for column in &computed {
            out.push(',');
            out.push_str(&optional(column[index]));
        }
        out.push('\n');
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
    let mut in_segment = false;
    let mut boundaries = activity.sessions.iter().map(|s| s.record_start).peekable();
    for (index, record) in activity.records.iter().enumerate() {
        let mut new_session = false;
        while boundaries.next_if(|start| *start <= index).is_some() {
            new_session = true;
        }
        let position = record
            .lat
            .zip(record.lon)
            .filter(|(lat, lon)| (-90.0..=90.0).contains(lat) && (-180.0..180.0).contains(lon));
        if in_segment && (new_session || position.is_none()) {
            out.push_str("    </trkseg>\n");
            in_segment = false;
        }
        let Some((lat, lon)) = position else {
            continue;
        };
        if !in_segment {
            out.push_str("    <trkseg>\n");
            in_segment = true;
        }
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
    if in_segment {
        out.push_str("    </trkseg>\n");
    }
    out.push_str("  </trk>\n</gpx>\n");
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
    fn safe_write_refuses_existing_source_and_existing_export() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("original.fit");
        let out = dir.path().join("trimmed.fit");
        let bytes = crate::synth::sample_file(Default::default());
        std::fs::write(&src, &bytes).unwrap();
        let activity = crate::load_activity(&src).unwrap();
        let trimmed = crate::trim_to_fit(&activity, 10., 60.).unwrap();
        write_new_file(&out, &trimmed).unwrap();
        for path in [&src, &out] {
            assert_eq!(
                write_new_file(path, b"wrong").unwrap_err().kind(),
                io::ErrorKind::AlreadyExists
            );
        }
        assert_eq!(std::fs::read(src).unwrap(), bytes);
        assert_eq!(std::fs::read(&out).unwrap(), trimmed);
        assert_eq!(crate::load_activity(&out).unwrap().records.len(), 51);
    }

    #[test]
    fn csv_preserves_developer_identity_and_gpx_breaks_at_gaps() {
        let mut activity = smoke_activity();
        activity.records.truncate(3);
        activity.records[1].lat = None;
        for (index, value) in [(2, 10.), (1, 11.)] {
            activity.records[0].developer_fields.push(DeveloperSample {
                developer_data_index: Some(index),
                field_definition_number: Some(3),
                name: "a,\"b".into(),
                value,
            });
        }
        let csv = export_csv(&activity);
        let mut lines = csv.lines();
        assert!(lines
            .next()
            .unwrap()
            .ends_with("\"dev:1:3:a,\"\"b\",\"dev:2:3:a,\"\"b\""));
        assert!(lines.next().unwrap().ends_with(",11,10"));
        assert!(lines.next().unwrap().ends_with(",,"));
        let gpx = export_gpx(&activity);
        assert_eq!(gpx.matches("<trkseg>").count(), 2);
        assert_eq!(gpx.matches("<trkpt ").count(), 2);
    }

    #[test]
    fn repair_preview_does_not_claim_to_rewrite_source() {
        let activity = smoke_activity();

        let preview = repair_preview(&activity);

        assert!(preview.can_export);
        assert!(!preview.issues.iter().any(|issue| issue.contains("rewrite")));
    }
}
