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

pub mod format;
pub mod geo;
pub mod metrics;
pub mod model;
pub mod parse;
pub mod series;
pub mod synth;
pub mod tiles;

pub use model::{Activity, Lap, LapStats, RawMessage, Record, Session, Sport};
pub use parse::{load_activity, parse_activity, ParseError};
