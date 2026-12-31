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
- macOS: DMG containing `FitBox.app`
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

## Tests

```bash
cargo test --workspace
```

## Map providers

The primary raster provider is AMap's public keyless endpoint. When unavailable, FitBox falls back to OpenStreetMap. Set `FITBOX_TILE_URL` to override the primary XYZ template; `{z}`, `{x}`, and `{y}` placeholders are supported.

Mapbox is intentionally not configured by default because it requires an access token.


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
