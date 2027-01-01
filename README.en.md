[中文](README.md) | [English](README.en.md)

# FitBox

FitBox is a native desktop application for visualizing and analyzing Garmin `.fit` activity files.

The project is being rebuilt in Rust with GPUI Kit. The original React/Vite implementation remains in `src/` as a reference.

## Highlights

- Native desktop UI with a dark, panel-based analysis workspace
- FIT parsing, raw messages, laps, sessions, GPS tracks, and device metadata
- Synced charts with crosshair, drag-to-zoom, and double-click reset
- Speed/pace, heart rate, power, cadence, temperature, elevation, and grade charts
- Training metrics: NP, IF, TSS, FTP estimation, power zones, HR zones, and best efforts
- Import map with activity list and overview
- Interactive AMap basemap with OpenStreetMap fallback; no API key required
- Zone distributions rendered as horizontal bars

## Download

Download the latest Windows, macOS, or Linux package from [GitHub Releases](https://github.com/anyway2019/FitBox/releases).

Release artifacts:

- Windows: NSIS installer and portable ZIP
- A DMG containing `FitBox.app` when the macOS build succeeds
- Linux: DEB package and portable tar.gz

## Build from source

### Windows

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass -Force
. .\scripts\vsenv.ps1
cargo build --release -p fitbox-app
```

The binary is produced at `target\release\fitbox.exe`.

### macOS / Linux

```bash
cargo build --release -p fitbox-app
```

The binary is produced at `target/release/fitbox`.

## Run

```bash
cargo run -p fitbox-app
```

You can also drag a `.fit` file into the application window.

## Trim and export

1. Drag over the Overview or Analysis timeline and click **Export**. For a multisport file, select a session to enter times relative to its start.
2. Adjust the range using seconds, `m:ss` or `h:mm:ss`. The preview compares retained and removed samples, elapsed time, distance and sessions. Both endpoints are inclusive. **View in Analysis** opens the corresponding timeline.
3. Review the warnings and click **Save new FIT**. The copy keeps sample timestamps, basic channels and selected sessions, with distance rebased to the start of the selection. Device metadata, native laps, events, HRV and developer fields are omitted. The source stays read-only and existing files are protected.

The same range can be exported as a JSON summary, CSV records including numeric developer fields, a GPX track or a PNG timeline. **Report** creates a new folder with these files and a Markdown report. GPX is skipped when no positions are available. Exports stay local. Check location, timestamps and sensor readings before sharing.

## Platform and archive imports

Choose **Import from platform or archive** in the empty workspace or under **Overview → Project → Status & features**. Select a platform and check the date, sport, record count and GPS indicator before confirming each import. Local copies live in `imports` beside the library. Importing identical content from the same platform reuses its copy. FitBox never uploads the activity or edits the original. Opening a map requests tiles for the visible area.

- **Offline** accepts FIT, FIT.GZ and ZIPs containing these, including [Garmin original exports](https://support.garmin.com/en-US/?faq=W1TvTPW8JZ6LfJSfK512Q8) and [Strava exports](https://support.strava.com/en-us/articles/15401919-how-do-i-export-my-strava-data). Each activity is limited to 32 MiB. Archive size and cumulative decompression are each limited to 128 MiB. The importer skips GPX, TCX and FIT files with no samples or failed checksums.
- **Online** is off by default. Only **Fetch preview** makes read requests to the selected platform. Use existing credentials. FitBox does not store or refresh tokens or run background sync. Do not enter an account password.
  - [Strava](https://developers.strava.com/docs/reference/) requires a numeric activity ID and an [OAuth access token](https://developers.strava.com/docs/authentication/) with activity read access. Reopen the saved `.strava.json` in the app or CLI. Smoothed speed is attributed to Strava and explicitly estimated power is labeled Estimated. Streams support JSON, CSV, PNG, reports and GPX with GPS. Use an offline export for the original FIT.
  - [Intervals.icu](https://forum.intervals.icu/t/intervals-icu-api-integration-cookbook/80090) uses an activity ID such as `i123` and a personal API key to request the original file.
  - [Garmin Connect](https://developer.garmin.com/gc-developer-program/enterprise/activity-api/) requires Activity API access, an `activityFile` file ID and an access token. Personal accounts can use original exports.

Online import tests use simulated responses. Live account authorization and response formats still need verification.

## Derived fields and workout review

Open **Analysis → Derived fields**, enter `speed_kmh[km/h]=speed * 3.6` and click **Add field** to see its chart and sample count. Each open activity supports up to eight fields.

Use **Save preset** to export formulas or **Load preset** to merge a [sample JSON preset](docs/examples/fields.json). A name conflict rejects the whole import. **Set as default** appends `.fields.json` to the library filename and saves formulas for newly opened activities. Use **Apply defaults** on an already open activity. **Disable defaults** keeps its current fields. The CLI only uses explicitly supplied formulas.

- Write `name[unit]=expression`. The unit is optional. Start the name with an ASCII letter and use up to 32 ASCII letters, digits or underscores. Expressions support numbers, parentheses and `+ - * /` up to 160 bytes.
- Inputs include `speed` (m/s), `distance` and `altitude` (m), `power` (W), `heart_rate` (bpm), `cadence`, `temperature` (°C), `weight_kg` and `grade(30m)` (%). Use `dev(0,1)` for developer index 0, field 1. Missing inputs, ambiguous identities and division by zero leave gaps.
- Exports recalculate fields for the selected range. Distance starts at the selection and grade windows stay within each session. CSV includes per-record `derived:` columns. JSON records the source, expression, unit, sample count and extrema. FIT, GPX and PNG omit custom fields.

Open **Zones → Workout review** and choose Threshold, VO₂max or Tempo. Review detected intervals or drag across a chart to check just that range. Select one session in a multisport file. Steps match in order when duration is 70–135% of the target and either time-weighted power relative to FTP or heart rate relative to maximum HR is in range. Check the threshold sources above the review. Click a time to return to Analysis. Reviews do not create laps.

Use **Load plan** with the [example workout](docs/examples/workout.json) or **Save template** to customize a built-in plan in JSON. One imported plan is available at a time. Steps alternate in order until each reaches its own `repeat` count. Specify duration in seconds and at least one pair of targets. A ratio of `1.0` represents 100% of FTP for power or maximum HR for heart rate. Cadence is a reference only. Presets are limited to 64 KiB and plans to 64 steps.

## Batch processing

Run this example from the repository. On Windows, load the build environment as described above first.

```powershell
cargo run -p fitbox-cli -- --format report --out reports --field 'kmh[km/h]=speed*3.6' --field 'wkg[W/kg]=power/weight_kg' ride.fit run.fit
cargo run -p fitbox-cli -- --format csv --out tables --fields docs/examples/fields.json --field 'kw[kW]=power/1000' ride.fit
```

`--format` accepts `summary` (default), `json`, `csv`, `gpx` and `report`. Summaries go to standard output. Repeat `--field` for JSON, CSV or reports. Reports require `--out` and create one `<stem>-report` folder per input with Markdown, JSON, CSV and, when available, GPX. PNG charts are generated by the desktop app. Existing files and report folders are protected. The batch continues after an individual failure. Exit codes are 0 for success, 1 for processing errors and 2 for invalid arguments.

## Tests

```bash
cargo test --workspace
```

## Map providers

The primary raster provider is AMap's public keyless endpoint. When unavailable, FitBox falls back to OpenStreetMap. Set `FITBOX_TILE_URL` to override the primary XYZ template; `{z}`, `{x}`, and `{y}` placeholders are supported.

Mapbox is intentionally not configured by default because it requires an access token.


## Automated releases

Each push to the `release` branch builds packages and publishes a GitHub Release. Pushing only `main` or a tag does not start packaging.

1. For a new version, update the workspace version in `Cargo.toml`, refresh `Cargo.lock`, add the corresponding entry to `CHANGELOG.md`, test and commit.
2. From the intended commit, run `git push origin HEAD:refs/heads/release`. The workflow reads the Cargo version and publishes `vX.Y.Z` at the pushed commit. You may also create the tag at that commit beforehand.
3. If that version tag already points elsewhere, the workflow publishes a `vX.Y.Z-build.<short-sha>` prerelease and preserves the stable release. Windows and Linux are required. A successful macOS build is included in the same release.

## Windows code signing

Windows SmartScreen verifies Authenticode signatures and publisher reputation. A self-signed certificate is not sufficient for public downloads; use a trusted OV or EV code-signing certificate.

The release workflow signs both `fitbox.exe` and the NSIS installer when these repository secrets are configured:

- `WINDOWS_CERTIFICATE`: the PFX file encoded as one Base64 string
- `WINDOWS_CERTIFICATE_PASSWORD`: the PFX export password

Create the Base64 value locally:

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("fitbox-code-signing.pfx")) | Set-Clipboard
```

Do not commit the PFX or its password. The signing script uses SHA-256 file digests and a DigiCert timestamp server.

SmartScreen warnings can still appear temporarily with a new OV certificate. An EV certificate generally provides the strongest immediate reputation; the exact publisher experience is controlled by Microsoft, not by the installer itself.
## License

Apache-2.0
