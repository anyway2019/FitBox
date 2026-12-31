//! FitBox core: FIT parsing, training metrics, and map geometry.
//!
//! The crate has no UI dependency, so every number the desktop app shows is
//! computed here and can be tested without a window.
//!
//! ```no_run
//! let activity = fitbox_core::load_activity(std::path::Path::new("ride.fit"))?;
//! let athlete = fitbox_core::metrics::Athlete::from_activity(&activity);
//! let summary = fitbox_core::metrics::summarize(&activity, &athlete);
//! println!("{:.2} km", summary.distance / 1000.0);
//! # Ok::<(), fitbox_core::ParseError>(())
//! ```

pub mod channels;
pub mod compare;
pub mod connectors;
pub mod derived;
pub mod export;
pub mod format;
pub mod geo;
pub mod intervals;
pub mod library;
pub mod metrics;
pub mod model;
pub mod parse;
pub mod presets;
pub mod repair;
pub mod report;
pub mod routes;
pub mod series;
pub mod synth;
pub mod tiles;
pub mod training;
pub mod trends;
pub mod weather;

pub use channels::{ChannelDescriptor, ChannelRegistry, ChannelSource, DataHealth, HrvSummary};
pub use compare::{
    align_channel, compare_metrics, largest_divergence, AlignedComparison, AlignedPoint, Alignment,
    CompareChannel, Divergence, MetricDelta,
};
pub use connectors::{available_connectors, token_is_local_only, CloudProvider, Connector};
pub use derived::{
    valid_expression, DerivedFieldKind, DerivedFieldRegistry, DerivedFieldSpec, Formula,
    FormulaError,
};
pub use export::{
    export_csv, export_gpx, export_json, repair_preview, write_new_file, ExportError, RepairPreview,
};
pub use intervals::{apply_edits, detect_intervals, Interval, IntervalEdit, IntervalSource};
pub use library::{
    default_library_path, equipment_usage, load_library, save_library, upsert_activity,
    EquipmentUsage, LibraryEntry, LibraryError, LibraryIndex,
};
pub use model::{
    Activity, ActivityEvent, DeveloperFieldInfo, DeveloperSample, HrvSample, Lap, LapStats,
    RawMessage, Record, Session, Sport,
};
pub use parse::{load_activity, parse_activity, ParseError};
pub use presets::{layout_presets, LayoutPreset, WorkspacePreset};
pub use repair::{activity_for_range, trim_preview, trim_to_fit, RepairError, TrimPreview};
pub use report::{write_report_package, ReportError, ReportPackage};
pub use routes::{detect_climbs, repeated_routes, route_signature, Climb, RepeatedRoute};
pub use training::{
    builtin_templates, review_workout, template_by_id, IntervalTemplate, WorkoutEvidence,
    WorkoutReview, WorkoutStep,
};
pub use trends::{weekly_trends, WeeklyTrend};
pub use weather::{
    fetch_weather, parse_open_meteo_response, WeatherError, WeatherPoint, WeatherQuery,
};
