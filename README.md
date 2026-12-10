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

## Tests

```bash
cargo test --workspace
```

## Map providers

The primary raster provider is AMap's public keyless endpoint. When unavailable, FitBox falls back to OpenStreetMap. Set `FITBOX_TILE_URL` to override the primary XYZ template; `{z}`, `{x}`, and `{y}` placeholders are supported.

Mapbox is intentionally not configured by default because it requires an access token.

## License

Apache-2.0