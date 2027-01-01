use std::{fs, process::Command};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_fitbox-cli"))
}

#[test]
fn presets_mix_with_direct_fields_and_fail_before_writing_on_duplicates() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(
        dir.join("ride.fit"),
        fitbox_core::synth::sample_file(Default::default()),
    )
    .unwrap();
    fitbox_core::presets::save_fields(
        &dir.join("预设.json"),
        &["kmh[km/h]=speed*3.6".parse().unwrap()],
    )
    .unwrap();
    let run = |field: &str| {
        cli()
            .current_dir(dir)
            .args([
                "--format",
                "csv",
                "--fields",
                "预设.json",
                "--field",
                field,
                "--out",
                "out",
                "ride.fit",
            ])
            .output()
            .unwrap()
    };
    assert!(!run("kmh=1").status.success());
    assert!(!dir.join("out").exists());
    assert!(run("kw=power/1000").status.success());
    assert!(fs::read_to_string(dir.join("out/ride.csv"))
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .ends_with("derived:kmh,derived:kw"));
}

#[test]
fn summary_still_uses_stdout_when_an_output_directory_is_supplied() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("ride.fit"),
        fitbox_core::synth::sample_file(Default::default()),
    )
    .unwrap();
    let result = cli()
        .current_dir(dir.path())
        .args(["--out", "out", "ride.fit"])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .starts_with("ride.fit\tcycling\t"));
    assert!(!dir.path().join("out/ride.txt").exists());
}

#[test]
fn report_batch_continues_after_failure_and_never_replaces_an_existing_package() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("骑行.fit");
    let bytes = fitbox_core::synth::sample_file(Default::default());
    fs::write(&path, &bytes).unwrap();
    let mut batch = cli();
    batch.current_dir(dir.path()).args([
        "--format",
        "report",
        "--out",
        "reports",
        "--field",
        "kmh[km/h]=speed*3.6",
        "--field",
        "x=dev(1,99)",
        "missing.fit",
        "骑行.fit",
    ]);
    let result = batch.output().unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("missing.fit"));
    let report = dir.path().join("reports/骑行-report");
    let csv = report.join("records.csv");
    let records = fs::read_to_string(&csv).unwrap();
    assert!(records
        .lines()
        .next()
        .unwrap()
        .ends_with("derived:kmh,derived:x"));
    assert!(records
        .lines()
        .skip(1)
        .any(|line| line.ends_with(',') && !line.ends_with(",,")));
    assert!(fs::read_to_string(report.join("summary.json"))
        .unwrap()
        .contains("speed*3.6"));
    assert!(fs::read_to_string(report.join("report.md"))
        .unwrap()
        .contains("derived:kmh"));
    fs::write(&csv, b"keep").unwrap();
    let retry = cli()
        .current_dir(dir.path())
        .args(["--format", "report", "--out", "reports", "骑行.fit"])
        .output()
        .unwrap();
    assert_eq!(retry.status.code(), Some(1));
    assert_eq!(fs::read(&csv).unwrap(), b"keep");
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn validate_options_before_creating_any_directories() {
    let dir = tempfile::tempdir().unwrap();
    for options in [
        &["--format", "report"][..],
        &["--out", "bad", "--format", "bogus"],
        &["--out", "bad", "--format", "csv", "--field", "x=unknown(2)"],
        &[
            "--out", "bad", "--format", "json", "--field", "x=power", "--field", "x=1",
        ],
        &["--out", "bad", "--format", "gpx", "--field", "y=speed"],
    ] {
        let result = cli()
            .current_dir(dir.path())
            .args(options)
            .arg("a.fit")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2), "{options:?}");
        assert!(!dir.path().join("bad").exists());
    }
}

#[test]
fn csv_stdout_includes_custom_fields_and_protects_prior_outputs() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("-ride.fit"),
        fitbox_core::synth::sample_file(Default::default()),
    )
    .unwrap();
    let args = ["--format", "csv", "--field", "p=power", "--", "-ride.fit"];
    let mut cmd = cli();
    cmd.current_dir(dir.path());
    let result = cmd.args(args).output().unwrap();
    assert!(result.status.success());
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .ends_with("derived:p"));
    let mut files = cli();
    files
        .current_dir(dir.path())
        .args(["--out", "results"])
        .args(args);
    assert!(files.output().unwrap().status.success());
    assert_eq!(files.output().unwrap().status.code(), Some(1));
}
