//! Local, shareable report package generation.
//!
//! A report package is a folder of sidecar files. It never rewrites the source
//! FIT and never uploads anything.

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::export::{
    export_csv_with_fields, export_gpx, export_json_with_fields, export_summary, write_new_file,
};
use crate::model::Activity;
use crate::Formula;

#[derive(Debug, Clone, PartialEq)]
pub struct ReportPackage {
    pub output_dir: PathBuf,
    pub files: Vec<String>,
}

#[derive(Debug, Error)]
pub enum ReportError {
    #[error("could not create report directory {path}: {source}")]
    CreateDir {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not write report file {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not build report: {0}")]
    Export(#[from] crate::export::ExportError),
}

pub fn write_report_package(
    activity: &Activity,
    output_dir: &Path,
) -> Result<ReportPackage, ReportError> {
    write_report_with_snapshot(activity, output_dir, None)
}

/// The desktop app supplies a chart rendered from the same selection.
/// Reserve a fresh directory so reruns cannot mix activities or overwrite files.
pub fn write_report_with_snapshot(
    activity: &Activity,
    output_dir: &Path,
    snapshot: Option<&[u8]>,
) -> Result<ReportPackage, ReportError> {
    write_report_with_fields(activity, output_dir, snapshot, &[])
}

pub fn write_report_with_fields(
    activity: &Activity,
    output_dir: &Path,
    snapshot: Option<&[u8]>,
    fields: &[Formula],
) -> Result<ReportPackage, ReportError> {
    let summary = export_json_with_fields(activity, fields)?;
    let csv = export_csv_with_fields(activity, fields);
    let gpx = activity.has_gps().then(|| export_gpx(activity));
    let mut markdown = build_report_markdown(activity, snapshot.is_some());
    if !fields.is_empty() {
        markdown.push_str("\n## Derived fields\n\n");
        for field in fields {
            markdown.push_str(&format!(
                "- `{}` = `{}` {}\n",
                field.channel_id(),
                field.expression(),
                field.unit()
            ));
        }
    }
    if let Some(parent) = output_dir.parent() {
        fs::create_dir_all(parent).map_err(|source| ReportError::CreateDir {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    fs::create_dir(output_dir).map_err(|source| ReportError::CreateDir {
        path: output_dir.to_path_buf(),
        source,
    })?;

    let mut files = vec![
        ("summary.json", summary.as_bytes()),
        ("records.csv", csv.as_bytes()),
        ("report.md", markdown.as_bytes()),
    ];
    if let Some(gpx) = &gpx {
        files.push(("track.gpx", gpx.as_bytes()));
    }
    if let Some(snapshot) = snapshot {
        files.push(("snapshot.png", snapshot));
    }
    let mut written = Vec::new();
    for (name, content) in files {
        let path = output_dir.join(name);
        if let Err(source) = write_new_file(&path, content) {
            // Only roll back files created by this call, never a user's directory tree.
            for name in written {
                let _ = fs::remove_file(output_dir.join(name));
            }
            let _ = fs::remove_dir(output_dir);
            return Err(ReportError::Write { path, source });
        }
        written.push(name.to_string());
    }
    Ok(ReportPackage {
        output_dir: output_dir.to_path_buf(),
        files: written,
    })
}

fn build_report_markdown(activity: &Activity, snapshot: bool) -> String {
    let summary = export_summary(activity);
    let mut out = String::new();
    out.push_str("# FitBox Report\n\n");
    out.push_str("- File: ");
    out.push_str(
        &activity
            .file_name
            .replace(['\r', '\n', '[', ']', '<', '>'], "_"),
    );
    out.push('\n');
    if let Some(start) = activity.start_time {
        out.push_str("- Start: ");
        out.push_str(&start.to_rfc3339());
        out.push('\n');
    }
    out.push_str(&format!("- Records: {}\n", activity.records.len()));
    if let Some(distance) = summary.distance {
        let source = if activity.distance_derived_from_gps {
            "derived from GPS"
        } else if activity.strava.is_some() {
            "Strava distance"
        } else {
            "FIT distance"
        };
        out.push_str(&format!(
            "- Distance: {:.2} km ({source})\n",
            distance / 1000.0
        ));
    }
    if let Some(seconds) = summary.moving {
        out.push_str(&format!(
            "- Moving time: {}\n",
            crate::format::duration(seconds)
        ));
    }
    if let Some(ascent) = summary.ascent {
        out.push_str(&format!("- Ascent: {ascent:.0} m\n"));
    }
    if let (Some(tss), Some(source)) = (summary.stats.tss, summary.ftp_source) {
        out.push_str(&format!("- TSS: {tss:.0} (derived using {source} FTP)\n"));
    }
    if let Some(power) = summary.stats.max_power {
        let source = if activity
            .strava
            .is_some_and(|s| s.device_watts == Some(false))
        {
            "estimated"
        } else {
            "recorded"
        };
        out.push_str(&format!("- Peak {source} power: {power:.0} W\n"));
    }
    if snapshot {
        out.push_str("\n![Activity timeline](snapshot.png)\n");
    }
    out.push_str("\n## Source\n\n");
    out.push_str(if activity.strava.is_some() {
        "Strava activity streams. "
    } else {
        "Original FIT file was not modified. "
    });
    out.push_str("Times are UTC. Distance uses the change in the cumulative counter. Moving time uses speed above 0.5 m/s with a 10 s interval cap or the device timer. See summary.json for channel sources.\n");
    out.push_str("\nGenerated locally. Review timestamps, sensor readings and location data before sharing.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn activity() -> Activity {
        let bytes = crate::synth::sample_file(Default::default());
        crate::parse::parse_activity("smoke.fit".to_string(), &bytes).expect("parse smoke")
    }

    fn temp_dir(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("fitbox-report-{name}-{nonce}"))
    }

    #[test]
    fn writes_local_sidecar_report_package() {
        let activity = activity();
        let output = temp_dir("package");

        let package = write_report_package(&activity, &output).expect("write package");

        assert_eq!(package.files.len(), 4);
        assert!(output.join("summary.json").is_file());
        assert!(output.join("records.csv").is_file());
        assert!(output.join("track.gpx").is_file());
        assert!(output.join("report.md").is_file());
        let _ = fs::remove_dir_all(output);
    }

    #[test]
    fn report_refuses_duplicates_and_omits_missing_track() {
        let mut activity = activity();
        for r in &mut activity.records {
            r.lat = None;
            r.lon = None;
        }
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("report");
        write_report_with_snapshot(&activity, &dir, Some(b"example")).unwrap();
        assert!(!dir.join("track.gpx").exists());
        let duplicate = write_report_with_snapshot(&activity, &dir, Some(b"second"));
        assert!(
            matches!(duplicate, Err(ReportError::CreateDir { source, .. }) if source.kind() == std::io::ErrorKind::AlreadyExists)
        );
        assert_eq!(fs::read(dir.join("snapshot.png")).unwrap(), b"example");
    }

    #[test]
    fn markdown_says_source_was_not_modified() {
        let activity = activity();
        let output = temp_dir("markdown");

        let package = write_report_package(&activity, &output).expect("write package");
        let markdown = fs::read_to_string(output.join("report.md")).expect("read markdown");

        assert!(markdown.contains("Original FIT file was not modified."));
        assert_eq!(package.files.len(), 4);
        let _ = fs::remove_dir_all(output);
    }
}
