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
    /// Statistics computed from the records inside the lap.
    pub stats: LapStats,
}

/// Session-level totals as stored in the file (`session` message).
#[derive(Debug, Clone, Default)]
pub struct Session {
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

/// One unprocessed FIT message, kept for the raw data tab.
#[derive(Debug, Clone)]
pub struct RawMessage {
    /// Message type name, for example `record` or `session`.
    pub kind: String,
    /// Field name and printable value pairs, in file order.
    pub fields: Vec<(String, String)>,
}

/// A parsed activity file.
#[derive(Debug, Clone, Default)]
pub struct Activity {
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
    pub session: Option<Session>,
    /// Per-second samples ordered by time.
    pub records: Vec<Record>,
    pub laps: Vec<Lap>,
    pub raw_messages: Vec<RawMessage>,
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
