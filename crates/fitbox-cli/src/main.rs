use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: fitbox-cli [--format summary|json|csv|gpx] [--out DIR] FILE...");
        return;
    }

    let mut format = "summary".to_string();
    let mut out_dir: Option<PathBuf> = None;
    let mut files = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--format" => {
                index += 1;
                if let Some(value) = args.get(index) {
                    format = value.clone();
                }
            }
            "--out" => {
                index += 1;
                if let Some(value) = args.get(index) {
                    out_dir = Some(PathBuf::from(value));
                }
            }
            value => files.push(PathBuf::from(value)),
        }
        index += 1;
    }

    if files.is_empty() {
        eprintln!("no FIT files");
        return;
    }
    if let Some(dir) = &out_dir {
        if let Err(error) = fs::create_dir_all(dir) {
            eprintln!("could not create output directory: {error}");
            return;
        }
    }

    for path in files {
        let Ok(activity) = fitbox_core::load_activity(&path) else {
            eprintln!("failed to load {}", path.display());
            continue;
        };
        match format.as_str() {
            "summary" => print_summary(&path, &activity),
            "json" => print_or_write(&path, &out_dir, "json", &activity, fitbox_core::export_json),
            "csv" => print_or_write(&path, &out_dir, "csv", &activity, |activity| {
                Ok(fitbox_core::export_csv(activity))
            }),
            "gpx" => print_or_write(&path, &out_dir, "gpx", &activity, |activity| {
                Ok(fitbox_core::export_gpx(activity))
            }),
            _ => eprintln!("unsupported format: {format}"),
        }
    }
}

fn print_summary(path: &Path, activity: &fitbox_core::Activity) {
    let athlete = fitbox_core::metrics::Athlete::from_activity(activity);
    let summary = fitbox_core::metrics::summarize(activity, &athlete);
    println!(
        "{}\t{}\t{:.2} km\t{}\t{:.0} m",
        path.display(),
        activity.sport_name,
        summary.distance / 1000.0,
        fitbox_core::format::duration(summary.moving_time),
        summary.ascent
    );
}

fn print_or_write(
    path: &Path,
    out_dir: &Option<PathBuf>,
    extension: &str,
    activity: &fitbox_core::Activity,
    export: impl Fn(&fitbox_core::Activity) -> Result<String, fitbox_core::ExportError>,
) {
    let Ok(content) = export(activity) else {
        eprintln!("export failed for {}", path.display());
        return;
    };
    if let Some(dir) = out_dir {
        let stem = path
            .file_stem()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "activity".to_string());
        let output = dir.join(format!("{stem}.{extension}"));
        if let Err(error) = fitbox_core::write_new_file(&output, content.as_bytes()) {
            eprintln!("could not write {}: {error}", output.display());
        }
    } else {
        print!("{content}");
    }
}
