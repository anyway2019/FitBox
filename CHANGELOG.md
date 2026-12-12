# Changelog

All notable changes to FitBox are documented here.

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