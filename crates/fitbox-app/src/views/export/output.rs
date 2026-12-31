//! Background file selection and output. Each job owns the exact activity
//! and time bounds shown when the user pressed the button.
use std::io;
use std::path::{Path, PathBuf};

use fitbox_core::{
    activity_for_range,
    export::{export_csv_with_fields, export_json_with_fields},
    export_gpx, trim_to_fit, write_new_file, Activity, Formula, ReportError, TrimPreview,
};

use super::snapshot;
use crate::i18n::{tr, Language};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Output {
    Fit,
    Json,
    Csv,
    Gpx,
    Png,
    Report,
}

impl Output {
    pub(super) fn label(self, language: Language) -> &'static str {
        match self {
            Self::Fit => tr(language, "另存为新 FIT", "Save new FIT"),
            Self::Json => "JSON",
            Self::Csv => "CSV",
            Self::Gpx => "GPX",
            Self::Png => "PNG",
            Self::Report => tr(language, "报告包", "Report"),
        }
    }

    pub(super) fn pick(self, name: &str, trimmed: bool, language: Language) -> Option<PathBuf> {
        let stem = Path::new(name).file_stem()?.to_string_lossy();
        let suffix = if trimmed {
            "-trimmed"
        } else if self == Self::Fit {
            "-copy"
        } else {
            ""
        };
        let base = format!("{stem}{suffix}");
        let dialog = rfd::FileDialog::new();
        if self == Self::Report {
            let parent = dialog
                .set_title(tr(
                    language,
                    "选择存放新报告包的位置",
                    "Choose a parent folder for the new report",
                ))
                .pick_folder()?;
            return Some(parent.join(format!("{base}-report")));
        }
        let ext = self.label(language);
        let extension = if self == Self::Fit {
            "fit".to_owned()
        } else {
            ext.to_ascii_lowercase()
        };
        let mut path = dialog
            .set_title(format!("{} · {ext}", tr(language, "另存为", "Save as")))
            .set_file_name(format!("{base}.{extension}"))
            .add_filter(ext, &[&extension])
            .save_file()?;
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(&extension))
        {
            path.as_mut_os_string().push(format!(".{extension}"));
        }
        Some(path)
    }

    pub(super) fn write(
        self,
        path: &Path,
        source: &Activity,
        preview: &TrimPreview,
        fields: &[Formula],
    ) -> io::Result<()> {
        if !preview.valid {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let (a, b) = (preview.start_t, preview.end_t);
        if self == Self::Fit {
            let bytes = trim_to_fit(source, a, b).map_err(io::Error::other)?;
            return write_new_file(path, &bytes);
        }
        let scoped;
        let activity = if preview.removed_records == 0 {
            source
        } else {
            scoped = activity_for_range(source, a, b).map_err(io::Error::other)?;
            &scoped
        };
        match self {
            Self::Fit => unreachable!(),
            Self::Csv => write_new_file(path, export_csv_with_fields(activity, fields).as_bytes()),
            Self::Json => write_new_file(
                path,
                export_json_with_fields(activity, fields)
                    .map_err(io::Error::other)?
                    .as_bytes(),
            ),
            Self::Gpx if !activity.has_gps() => Err(io::ErrorKind::InvalidInput.into()),
            Self::Gpx => write_new_file(path, export_gpx(activity).as_bytes()),
            Self::Png => write_new_file(path, &snapshot::render(activity)?),
            Self::Report => {
                let png = snapshot::render(activity)?;
                fitbox_core::report::write_report_with_fields(activity, path, Some(&png), fields)
                    .map(|_| ())
                    .map_err(|err| match err {
                        ReportError::CreateDir { source, .. }
                        | ReportError::Write { source, .. } => source,
                        ReportError::Export(error) => io::Error::other(error),
                    })
            }
        }
    }
}
