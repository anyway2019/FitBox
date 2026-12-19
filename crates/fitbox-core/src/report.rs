//! Local, shareable report package generation.
//!
//! A report package is a folder of sidecar files. It never rewrites the source
//! FIT and never uploads anything.

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::export::{export_csv, export_gpx, export_json};
use crate::model::Activity;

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
    fs::create_dir_all(output_dir).map_err(|source| ReportError::CreateDir {
        path: output_dir.to_path_buf(),
        source,
    })?;

    let summary = export_json(activity)?;
    let csv = export_csv(activity);
    let gpx = export_gpx(activity);
    let markdown = build_report_markdown(activity);
    let files = [
        ("summary.json", summary.as_bytes()),
        ("records.csv", csv.as_bytes()),
        ("track.gpx", gpx.as_bytes()),
        ("report.md", markdown.as_bytes()),
    ];
    let mut written = Vec::new();
    for (name, content) in files {
        let path = output_dir.join(name);
        fs::write(&path, content).map_err(|source| ReportError::Write {
            path: path.clone(),
            source,
        })?;
        written.push(name.to_string());
    }
    Ok(ReportPackage {
        output_dir: output_dir.to_path_buf(),
        files: written,
    })
}

fn build_report_markdown(activity: &Activity) -> String {
    let athlete = crate::metrics::Athlete::from_activity(activity);
    let summary = crate::metrics::summarize(activity, &athlete);
    let mut out = String::new();
    out.push_str("# FitBox Report\n\n");
    out.push_str("- File: ");
    out.push_str(&activity.file_name);
    out.push('\n');
    if let Some(start) = activity.start_time {
        out.push_str("- Start: ");
        out.push_str(&start.to_rfc3339());
        out.push('\n');
    }
    out.push_str(&format!(
        "- Distance: {:.2} km\n",
        summary.distance / 1000.0
    ));
    out.push_str(&format!(
        "- Moving time: {}\n",
        crate::format::duration(summary.moving_time)
    ));
    out.push_str(&format!("- Ascent: {:.0} m\n", summary.ascent));
    if let Some(tss) = summary.tss {
        out.push_str(&format!("- TSS: {tss:.0}\n"));
    }
    out.push_str("\n## Source\n\n");
    out.push_str("Original FIT file was not modified.\n");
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
