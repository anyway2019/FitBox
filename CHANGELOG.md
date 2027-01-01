# Changelog

All notable changes to FitBox are documented here.

## [0.1.5] - 2027-01-01

### Highlights

- Preview FIT, FIT.GZ and ZIP exports from Strava, Garmin Connect and Intervals.icu. Choose which activities to save locally. Repeated imports from the same platform reuse identical files.
- Save and load formula presets in Analysis. Set a default for newly opened activities or use the same JSON file with `--fields` in the source-built CLI.
- Import a workout plan or save a built-in template as JSON. Review intervals against your own durations, repeats and power or heart rate targets.

### Data quality

- Missing distance, moving time and ascent stay distinct from measured zeroes in activity summaries, comparisons and library trends.
- Strava streams retain their source and identify estimated power. Use a platform export when you need the original FIT file.

### Online imports

- Online access is optional and off by default. Fetch one activity with an existing Strava access token, an Intervals.icu API key or authorized Garmin Activity API access. FitBox does not store credentials.
- Import tests used simulated platform responses. Live account authorization still needs verification.

## [0.1.4] - 2026-12-31

### Highlights

- Preview a time range, inspect what will be kept or omitted and save a new FIT file. The original and existing destinations are protected. FIT copies omit device metadata, native laps, events, HRV and developer messages.
- Export the same range as CSV, JSON, GPX or a PNG timeline. Local reports bundle the available files with a Markdown summary.
- Add up to eight custom fields to an open activity in Analysis. Calculations preserve missing samples, show channel coverage and carry their formulas into report metadata.
- Review detected intervals or a chart selection against Threshold, VO₂max and Tempo templates. Click a result to inspect it on the timeline.
- Batch reports and custom fields are available in the source-built CLI with `--format report --out DIR` and `--field`.

### Fixes

- Workout review now compares time-weighted power and heart rate with the athlete's FTP and maximum heart rate, and respects planned repeats.
- Charts and grade calculations stay within the selected sport session. Trimming preserves session boundaries and rebases distance to the start of the selection.

## [0.1.3] - 2026-12-20

### Added

- Universal channel registry that merges native and developer fields with stable sorting and per-field provenance.
- Multi-session and event semantics: sessions scope every metric, chart, map, lap list and event marker.
- Dedicated HRV track that keeps RR intervals separate from per-second records and reports SDNN and RMSSD.
- Automatic interval detection with explanations, confidence scores and manual overrides that never impersonate native laps.
- Multi-activity comparison with normalised curves, deltas, largest-divergence windows and a synced crosshair.
- Power-duration curve, insight cards and a horizontal zone distribution chart.
- Data health centre with field coverage, sampling intervals and per-issue reasons.
- Keyless map tiles with an Esri dark primary source, an OpenStreetMap fallback and a hard zoom-16 ceiling.
- Local activity library with search, stored as a sidecar index in `%APPDATA%\FitBox\library.json`.
- Weekly training trend aggregation with sessions, distance, moving time, ascent, load and peak power.
- Climb detection and repeated-route grouping through a 5x5 GPS occupancy-grid signature.
- Optional weather context from the keyless Open-Meteo archive endpoint and local equipment usage.
- Read-only export to JSON, CSV and GPX plus a repair preview that never rewrites the source FIT.
- Workspace layout presets for Overview, Analyze, Compare and Report.
- Shareable local report package containing `summary.json`, `records.csv`, `track.gpx` and `report.md`.
- Safe derived-field registry with two built-in fields and rejection of high-risk expressions.
- `fitbox-cli` batch tool that summarises or exports many FIT files at once.
- Optional cloud import connector metadata for Strava, Garmin Connect and Intervals.icu, all disabled by default.
- Training structure review with threshold, VO2max and tempo interval templates.

### Fixed

- Project panel content no longer paints over the analysis area below it: the panel keeps its own column, the status cards moved into a collapsible section, and the file list scrolls inside the panel.
- Native lap messages stay the only source of `Activity::laps`; detected intervals remain a separate derived analysis.

### Changed

- Map zoom is capped at the tile source limit so placeholder tiles are never requested.
- Overview splitter keeps a 300 px minimum and switches the metric block to a compact layout below 344 px.
## [0.1.2] - 2026-12-12

### Added

- Authenticode signing steps for the Windows application and NSIS installer.
- GitHub Actions signing through `WINDOWS_CERTIFICATE` and `WINDOWS_CERTIFICATE_PASSWORD` secrets.
- AE-style project panel with the selected activity summary, a scrollable file list, and add/drag import controls.
- Vertically resizable overview splitter with adaptive map, overview, and timeline panels.
- Branded FitBox application icon embedded in Windows executables and platform packages.
- Chinese/English in-app language switch with localized navigation, metrics, charts, zones, tables, and dialogs.
- Chinese README as the default with a linked English README.
- Overview metrics regrouped so ascent, training load, and intensity factor share equal spacing.
- Adaptive overview map sizing while dragging the workspace splitter.
- Automatic map fitting that recalculates zoom and center when GPS track bounds or viewport size change.
- Explicit-size track canvas so route geometry remains visible over raster tiles.
- Removed built-in sample activity buttons.

## [0.1.1] - 2026-12-12

### Fixed

- Removed the Windows console window when launching FitBox by using the GUI subsystem.
- Updated packaged release defaults to version `0.1.1`.

## [0.1.0] - 2026-12-11

### Added

- Rust + GPUI Kit native desktop rewrite of the original React FIT viewer.
- Full FIT parsing with records, laps, sessions, device metadata, and raw messages.
- Interactive synced time-series charts with crosshair, drag zoom, and reset.
- Training metrics including NP, IF, TSS, power zones, heart-rate zones, grade, and best efforts.
- Activity overview with map, summary metrics, and timeline charts.
- Lap, zone, best-effort, and raw-message tables.
- Public keyless map providers: AMap primary with OpenStreetMap fallback.
- Adaptive dark desktop layout inspired by professional analysis and editing tools.

### Fixed

- Removed the invalid Carto tile dependency and cached `API KEY REQUIRED` responses.
- Fixed map tile loading by rendering raster tiles as image layers beneath the route canvas.
- Prevented heart-rate and temperature metrics from overflowing the overview panel.
- Replaced zone lists with horizontal zone distribution bars.

[0.1.2]: https://github.com/anyway2019/FitBox/releases/tag/v0.1.2
[0.1.1]: https://github.com/anyway2019/FitBox/releases/tag/v0.1.1
[0.1.0]: https://github.com/anyway2019/FitBox/releases/tag/v0.1.0
