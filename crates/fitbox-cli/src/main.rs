use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fitbox_core::export::{export_csv_with_fields, export_json_with_fields, export_summary};
use fitbox_core::{format, Activity, Formula};

const USAGE: &str = "fitbox-cli [--format summary|json|csv|gpx|report] [--out DIR] [--fields PRESET.json] [--field 'name[unit]=expression']... FILE...\n\
    report requires --out. Fields are available for json, csv and report.\n\
    Example: fitbox-cli --format report --out reports --field 'kmh[km/h]=speed*3.6' ride.fit";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Summary,
    Json,
    Csv,
    Gpx,
    Report,
}

struct Batch {
    format: Format,
    out: Option<PathBuf>,
    fields: Vec<Formula>,
    files: Vec<PathBuf>,
}

impl Batch {
    fn parse(args: impl Iterator<Item = OsString>) -> Result<Option<Self>, String> {
        let mut args = args;
        let mut batch = Self {
            format: Format::Summary,
            out: None,
            fields: Vec::new(),
            files: Vec::new(),
        };
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--help" | "-h") => return Ok(None),
                Some("--") => {
                    batch.files.extend(args.map(PathBuf::from));
                    break;
                }
                Some("--out") => {
                    let dir = args
                        .next()
                        .filter(|s| !s.is_empty() && !s.to_string_lossy().starts_with("--"))
                        .ok_or("--out needs a directory")?;
                    batch.out = Some(dir.into());
                }
                Some("--format") => {
                    batch.format = match args.next().as_deref().and_then(|s| s.to_str()) {
                        Some("summary") => Format::Summary,
                        Some("json") => Format::Json,
                        Some("csv") => Format::Csv,
                        Some("gpx") => Format::Gpx,
                        Some("report") => Format::Report,
                        _ => return Err("missing or unsupported --format".into()),
                    }
                }
                Some("--fields") => {
                    let path = args
                        .next()
                        .filter(|s| !s.is_empty() && !s.to_string_lossy().starts_with("--"))
                        .ok_or("--fields needs a preset file")?;
                    let fields = fitbox_core::presets::load_fields(Path::new(&path))
                        .map_err(|err| format!("--fields: {err}"))?;
                    for field in fields {
                        field
                            .add_to(&mut batch.fields)
                            .map_err(|err| format!("--fields: {err}"))?;
                    }
                }
                Some("--field") => {
                    let field = args
                        .next()
                        .and_then(|s| s.into_string().ok())
                        .ok_or("--field needs a formula")?;
                    field
                        .parse::<Formula>()
                        .and_then(|f| f.add_to(&mut batch.fields))
                        .map_err(|err| format!("--field: {err}"))?;
                }
                Some(s) if s.starts_with('-') => return Err(format!("unknown option: {s}")),
                _ => batch.files.push(arg.into()),
            }
        }
        if batch.files.is_empty() {
            return Err("no FIT files".into());
        }
        if batch.format == Format::Report && batch.out.is_none() {
            return Err("report requires --out DIR".into());
        }
        if !batch.fields.is_empty() && matches!(batch.format, Format::Summary | Format::Gpx) {
            return Err("use --field or --fields with json, csv or report".into());
        }
        Ok(Some(batch))
    }

    fn process(&self, path: &Path) -> io::Result<()> {
        let activity = fitbox_core::load_activity(path).map_err(io::Error::other)?;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let (suffix, content) = match self.format {
            Format::Summary => {
                return io::stdout()
                    .lock()
                    .write_all(summary_line(path, &activity).as_bytes());
            }
            Format::Json => (
                "json",
                export_json_with_fields(&activity, &self.fields).map_err(io::Error::other)?,
            ),
            Format::Csv => ("csv", export_csv_with_fields(&activity, &self.fields)),
            Format::Gpx if !activity.has_gps() => return Err(io::Error::other("no GPS track")),
            Format::Gpx => ("gpx", fitbox_core::export_gpx(&activity)),
            Format::Report => {
                let dir = self
                    .out
                    .as_ref()
                    .expect("validated --out")
                    .join(format!("{stem}-report"));
                fitbox_core::report::write_report_with_fields(&activity, &dir, None, &self.fields)
                    .map_err(io::Error::other)?;
                return writeln!(io::stdout().lock(), "{}", dir.display());
            }
        };
        if let Some(dir) = &self.out {
            let output = dir.join(format!("{stem}.{suffix}"));
            fitbox_core::write_new_file(&output, content.as_bytes())
                .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", output.display())))
        } else {
            let mut stdout = io::stdout().lock();
            stdout.write_all(content.as_bytes())?;
            if !content.ends_with('\n') {
                stdout.write_all(b"\n")?;
            }
            Ok(())
        }
    }
}

fn summary_line(path: &Path, activity: &Activity) -> String {
    let summary = export_summary(activity);
    let sport = if activity.sessions.len() > 1 {
        "multisport"
    } else {
        &activity.sport_name
    };
    let distance = summary
        .distance
        .map(|d| format!("{:.2} km", d / 1000.))
        .unwrap_or_else(|| "--".into());
    let moving = summary
        .moving
        .map(format::duration)
        .unwrap_or_else(|| "--".into());
    let ascent = summary
        .ascent
        .map(|h| format!("{h:.0} m"))
        .unwrap_or_else(|| "--".into());
    format!(
        "{}\t{sport}\t{distance}\t{moving}\t{ascent}\n",
        path.display()
    )
}

fn main() -> ExitCode {
    let batch = match Batch::parse(env::args_os().skip(1)) {
        Ok(Some(batch)) => batch,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(err) => {
            eprintln!("{err}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Some(dir) = &batch.out {
        if let Err(err) = fs::create_dir_all(dir) {
            eprintln!("{}: {err}", dir.display());
            return ExitCode::FAILURE;
        }
    }
    let mut status = ExitCode::SUCCESS;
    for path in &batch.files {
        if let Err(err) = batch.process(path) {
            eprintln!("{}: {err}", path.display());
            status = ExitCode::FAILURE;
        }
    }
    status
}
