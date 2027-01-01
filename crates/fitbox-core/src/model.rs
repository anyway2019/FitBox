//! Data model for a parsed FIT activity.
//!
//! Every numeric sample is optional: devices omit channels (a watch without a
//! power meter records no `power`), and older firmware omits derived fields.
//! The model keeps the raw messages around so the data tab can show exactly
//! what the file contained.

use chrono::{DateTime, Utc};

/// Sport of an activity, normalised from the FIT `sport` enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sport {
    Running,
    Cycling,
    Swimming,
    Walking,
    Hiking,
    Rowing,
    Training,
    #[default]
    Other,
}

impl Sport {
    /// Label used in headings and tables.
    pub fn label(self) -> &'static str {
        match self {
            Sport::Running => "跑步",
            Sport::Cycling => "骑行",
            Sport::Swimming => "游泳",
            Sport::Walking => "步行",
            Sport::Hiking => "徒步",
            Sport::Rowing => "划船",
            Sport::Training => "训练",
            Sport::Other => "其他",
        }
    }

    /// Map a FIT profile sport name onto a sport.
    pub fn from_fit_name(name: &str) -> Sport {
        match name.to_ascii_lowercase().as_str() {
            "running" | "run" | "trail_running" => Sport::Running,
            "cycling" | "bike" | "road_biking" | "mountain_biking" | "gravel_cycling" => {
                Sport::Cycling
            }
            "swimming" | "lap_swimming" | "open_water_swimming" => Sport::Swimming,
            "walking" | "walk" => Sport::Walking,
            "hiking" | "hike" => Sport::Hiking,
            "rowing" | "indoor_rowing" => Sport::Rowing,
            "training" | "strength_training" | "cardio_training" | "fitness_equipment" => {
                Sport::Training
            }
            _ => Sport::Other,
        }
    }

    /// Whether pace (minutes per km) reads better than speed for this sport.
    pub fn prefers_pace(self) -> bool {
        matches!(
            self,
            Sport::Running | Sport::Walking | Sport::Hiking | Sport::Swimming
        )
    }
}

/// One per-second sample of the activity (`record` message).
#[derive(Debug, Clone)]
pub struct Record {
    /// Absolute sample time from the device clock.
    pub timestamp: DateTime<Utc>,
    /// Seconds since the first sample in the file.
    pub t: f64,
    /// Latitude in degrees.
    pub lat: Option<f64>,
    /// Longitude in degrees.
    pub lon: Option<f64>,
    /// Cumulative distance in metres.
    pub distance: Option<f64>,
    /// Speed in metres per second.
    pub speed: Option<f64>,
    /// Altitude in metres above sea level.
    pub altitude: Option<f64>,
    /// Heart rate in beats per minute.
    pub heart_rate: Option<f64>,
    /// Power in watts.
    pub power: Option<f64>,
    /// Cadence in revolutions (or strokes) per minute.
    pub cadence: Option<f64>,
    /// Ambient temperature in degrees Celsius.
    pub temperature: Option<f64>,
    /// Numeric developer fields carried by this record, in file order.
    pub developer_fields: Vec<DeveloperSample>,
}

/// One numeric developer field value attached to a record.
#[derive(Debug, Clone, PartialEq)]
pub struct DeveloperSample {
    pub name: String,
    pub value: f64,
    /// Developer identity when it could be resolved from the field catalog.
    pub developer_data_index: Option<u8>,
    /// Field definition number declared by the developer.
    pub field_definition_number: Option<u8>,
}

impl Record {
    /// Whether the sample carries a usable GPS fix.
    pub fn has_position(&self) -> bool {
        self.lat.is_some() && self.lon.is_some()
    }
}

/// Statistics for a lap, computed from the records it contains so that every
/// lap is comparable even when the device omits summary fields.
#[derive(Debug, Clone, Default)]
pub struct LapStats {
    pub elapsed_time: f64,
    pub distance: f64,
    pub ascent: f64,
    pub descent: f64,
    pub avg_speed: Option<f64>,
    pub max_speed: Option<f64>,
    pub avg_heart_rate: Option<f64>,
    pub max_heart_rate: Option<f64>,
    pub avg_power: Option<f64>,
    pub max_power: Option<f64>,
    pub normalized_power: Option<f64>,
    pub avg_cadence: Option<f64>,
    pub max_cadence: Option<f64>,
    pub avg_temperature: Option<f64>,
}

/// One lap resolved against the record timeline.
#[derive(Debug, Clone)]
pub struct Lap {
    /// One-based lap number.
    pub index: usize,
    /// Start time as stored in the file.
    pub start_time: Option<DateTime<Utc>>,
    /// Index of the first record belonging to the lap.
    pub record_start: usize,
    /// One past the index of the last record belonging to the lap.
    pub record_end: usize,
    /// Lap start in seconds since the first record.
    pub start_t: f64,
    /// Lap end in seconds since the first record.
    pub end_t: f64,
    /// Trigger reported by the device, for example `distance` or `manual`.
    pub trigger: Option<String>,
    /// Resolved session containing this lap, when the file has sessions.
    pub session_index: Option<usize>,
    /// Statistics computed from the records inside the lap.
    pub stats: LapStats,
}

/// Session-level totals as stored in the file (`session` message).
#[derive(Debug, Clone, Default)]
pub struct Session {
    /// Session start time (`start_time`, field 2).
    pub start_time: Option<DateTime<Utc>>,
    /// Session end time (`timestamp`, field 253).
    pub timestamp: Option<DateTime<Utc>>,
    /// Session sport when present in the message.
    pub sport: Option<String>,
    pub sub_sport: Option<String>,
    /// Record range resolved after the activity timeline is sorted.
    pub record_start: usize,
    pub record_end: usize,
    pub start_t: f64,
    pub end_t: f64,
    pub total_elapsed_time: Option<f64>,
    pub total_timer_time: Option<f64>,
    pub total_distance: Option<f64>,
    pub total_calories: Option<f64>,
    pub total_ascent: Option<f64>,
    pub total_descent: Option<f64>,
    pub avg_speed: Option<f64>,
    pub max_speed: Option<f64>,
    pub avg_heart_rate: Option<f64>,
    pub max_heart_rate: Option<f64>,
    pub avg_power: Option<f64>,
    pub max_power: Option<f64>,
    pub avg_cadence: Option<f64>,
    pub threshold_power: Option<f64>,
}

/// Metadata for one developer field declared in the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeveloperFieldInfo {
    pub developer_data_index: u8,
    pub field_definition_number: u8,
    pub name: String,
    pub units: String,
    pub native_field: Option<String>,
    pub scale: Option<f64>,
    pub offset: Option<f64>,
    pub application: Option<String>,
}

/// One HRV message. FIT stores RR intervals as an array, not as per-record
/// scalar samples, so this stays a separate timeline object.
#[derive(Debug, Clone, Default)]
pub struct HrvSample {
    /// Timestamp of the preceding record when one was available.
    pub timestamp: Option<DateTime<Utc>>,
    /// Seconds since the first record.
    pub t: Option<f64>,
    /// RR intervals in seconds, as decoded by fitparser.
    pub rr_intervals: Vec<f64>,
}

/// Timer, sport-change, or other FIT event retained for session reconstruction.
#[derive(Debug, Clone, Default)]
pub struct ActivityEvent {
    pub timestamp: Option<DateTime<Utc>>,
    pub t: Option<f64>,
    pub category: String,
    pub kind: String,
    pub event_group: Option<u32>,
}

/// One unprocessed FIT message, kept for the raw data tab.
#[derive(Debug, Clone)]
pub struct RawMessage {
    /// Message type name, for example `record` or `session`.
    pub kind: String,
    /// Field name and printable value pairs, in file order.
    pub fields: Vec<(String, String)>,
}

/// Provenance for an activity downloaded as streams instead of a FIT.
#[derive(Debug, Clone, Copy)]
pub struct StravaSource {
    pub id: u64,
    pub device_watts: Option<bool>,
}

/// A parsed activity file.
#[derive(Debug, Clone, Default)]
pub struct Activity {
    pub strava: Option<StravaSource>,
    pub file_name: String,
    pub file_size: u64,
    pub sport: Sport,
    /// Sport name exactly as the device reported it.
    pub sport_name: String,
    pub sub_sport: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub device_name: Option<String>,
    pub manufacturer: Option<String>,
    /// Functional threshold power in watts, when the file carries one.
    pub threshold_power: Option<f64>,
    /// Athlete maximum heart rate in bpm, when the file carries one.
    pub max_heart_rate: Option<f64>,
    pub resting_heart_rate: Option<f64>,
    pub weight_kg: Option<f64>,
    /// Primary session kept for backwards compatibility (the last session).
    pub session: Option<Session>,
    /// Every session message in file order, with resolved record ranges.
    pub sessions: Vec<Session>,
    /// Per-record samples ordered by time. Samples are not assumed to be 1 Hz.
    pub records: Vec<Record>,
    pub laps: Vec<Lap>,
    /// HRV messages are kept separate from scalar record channels.
    pub hrv_samples: Vec<HrvSample>,
    pub events: Vec<ActivityEvent>,
    /// Declarations for numeric developer channels found in the file.
    pub developer_field_descriptions: Vec<DeveloperFieldInfo>,
    pub raw_messages: Vec<RawMessage>,
    /// Whether missing channels were reconstructed rather than read from file.
    pub distance_derived_from_gps: bool,
    pub speed_derived_from_distance: bool,
    /// Set when the file had to be read with CRC validation switched off.
    pub parse_warning: Option<String>,
}

impl Activity {
    /// Elapsed seconds between the first and last sample.
    pub fn elapsed_time(&self) -> f64 {
        match (self.records.first(), self.records.last()) {
            (Some(first), Some(last)) => (last.t - first.t).max(0.0),
            _ => 0.0,
        }
    }

    /// Whether any sample carries a GPS position.
    pub fn has_gps(&self) -> bool {
        self.records.iter().any(Record::has_position)
    }

    /// Whether any sample carries power.
    pub fn has_power(&self) -> bool {
        self.records.iter().any(|r| r.power.is_some())
    }

    /// Whether any sample carries heart rate.
    pub fn has_heart_rate(&self) -> bool {
        self.records.iter().any(|r| r.heart_rate.is_some())
    }

    /// Whether any sample carries cadence.
    pub fn has_cadence(&self) -> bool {
        self.records.iter().any(|r| r.cadence.is_some())
    }

    /// Whether any sample carries temperature.
    pub fn has_temperature(&self) -> bool {
        self.records.iter().any(|r| r.temperature.is_some())
    }
}
