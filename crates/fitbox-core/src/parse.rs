//! FIT file parsing: raw messages in, an `Activity` out.
//!
//! `fitparser` applies the FIT profile's scale and offset, so values arrive in
//! real units (metres, m/s, watts). Positions are the exception: they stay in
//! semicircles and are converted here.

use std::path::Path;

use chrono::{DateTime, Utc};
use fitparser::de::{from_reader_with_options, DecodeOption};
use fitparser::profile::MesgNum;
use fitparser::{FitDataField, FitDataRecord, Value};

use crate::geo::semicircles_to_degrees;
use crate::metrics::{auto_lap_ranges, fill_distance_from_gps, fill_speed_from_distance, lap_stats};
use crate::model::{Activity, Lap, RawMessage, Record, Session, Sport};

/// Why a file could not be turned into an activity.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("读取文件失败: {0}")]
    Io(#[from] std::io::Error),
    #[error("FIT 解析失败: {0}")]
    Fit(String),
}

/// Read and parse a FIT file from disk.
pub fn load_activity(path: &Path) -> Result<Activity, ParseError> {
    let bytes = std::fs::read(path)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    parse_activity(name, &bytes)
}

/// Parse a FIT file held in memory.
pub fn parse_activity(file_name: String, bytes: &[u8]) -> Result<Activity, ParseError> {
    let (raw, warning) = decode(bytes)?;
    Ok(build(file_name, bytes.len() as u64, &raw, warning))
}

/// Decode the raw messages, retrying without CRC validation when the file is
/// truncated or has a bad checksum so the user still sees their activity.
fn decode(bytes: &[u8]) -> Result<(Vec<FitDataRecord>, Option<String>), ParseError> {
    match fitparser::from_bytes(bytes) {
        Ok(raw) => Ok((raw, None)),
        Err(strict) => {
            let options: std::collections::HashSet<DecodeOption> = [
                DecodeOption::SkipHeaderCrcValidation,
                DecodeOption::SkipDataCrcValidation,
            ]
            .into_iter()
            .collect();
            let mut cursor = std::io::Cursor::new(bytes);
            match from_reader_with_options(&mut cursor, &options) {
                Ok(raw) => Ok((
                    raw,
                    Some(format!("文件校验和未通过，已忽略校验读取（{strict}）")),
                )),
                Err(relaxed) => Err(ParseError::Fit(format!("{strict}；忽略校验后仍失败：{relaxed}"))),
            }
        }
    }
}

/// A lap message before it is resolved against the record timeline.
struct PendingLap {
    start_time: Option<DateTime<Utc>>,
    end_time: Option<DateTime<Utc>>,
    trigger: Option<String>,
}

fn build(
    file_name: String,
    file_size: u64,
    raw: &[FitDataRecord],
    parse_warning: Option<String>,
) -> Activity {
    let mut activity = Activity {
        file_name,
        file_size,
        parse_warning,
        ..Activity::default()
    };
    let mut pending_laps: Vec<PendingLap> = Vec::new();
    let mut sport_code: Option<u8> = None;
    let mut sport_text: Option<String> = None;

    for message in raw {
        let fields = message.fields();
        activity.raw_messages.push(RawMessage {
            kind: message_kind_name(message.kind()),
            fields: fields
                .iter()
                .map(|f| (f.name().to_string(), f.to_string()))
                .collect(),
        });

        match message.kind() {
            MesgNum::Record => {
                if let Some(record) = build_record(fields) {
                    activity.records.push(record);
                }
            }
            MesgNum::Lap => {
                pending_laps.push(PendingLap {
                    start_time: timestamp_field(fields, &["start_time", "timestamp"]),
                    end_time: timestamp_field(fields, &["timestamp"]),
                    trigger: text_field(fields, &["lap_trigger"]),
                });
                if sport_code.is_none() {
                    sport_code = code_field(fields, &["sport"]);
                }
            }
            MesgNum::Session => {
                activity.session = Some(build_session(fields));
                if let Some(code) = code_field(fields, &["sport"]) {
                    sport_code = Some(code);
                }
                if let Some(text) = text_field(fields, &["sport"]) {
                    sport_text = Some(text);
                }
            }
            MesgNum::FileId | MesgNum::DeviceInfo => {
                if activity.device_name.is_none() {
                    activity.device_name = text_field(fields, &["product_name", "device_name"]);
                }
                if activity.manufacturer.is_none() {
                    activity.manufacturer = text_field(fields, &["manufacturer"])
                        .or_else(|| code_field(fields, &["manufacturer"]).map(manufacturer_name));
                }
            }
            _ => {
                // Threshold settings live in several message types depending on
                // the device (user profile, zones target, sport zones).
                if activity.threshold_power.is_none() {
                    activity.threshold_power = numeric_field(
                        fields,
                        &["functional_threshold_power", "threshold_power"],
                    )
                    .filter(|v| *v > 0.0);
                }
                if activity.max_heart_rate.is_none() {
                    activity.max_heart_rate =
                        numeric_field(fields, &["max_heart_rate", "max_hr"]).filter(|v| *v > 0.0);
                }
                if activity.resting_heart_rate.is_none() {
                    activity.resting_heart_rate =
                        numeric_field(fields, &["resting_heart_rate", "resting_hr"])
                            .filter(|v| *v > 0.0);
                }
                if activity.weight_kg.is_none() {
                    activity.weight_kg = numeric_field(fields, &["weight"]).filter(|v| *v > 0.0);
                }
                if activity.device_name.is_none() {
                    activity.device_name = text_field(fields, &["product_name", "device_name"]);
                }
                if sport_code.is_none() {
                    sport_code = code_field(fields, &["sport"]);
                }
            }
        }
    }

    finalize(&mut activity, pending_laps, sport_code, sport_text);
    activity
}

/// Sort the timeline, derive missing channels, and resolve laps.
fn finalize(
    activity: &mut Activity,
    pending_laps: Vec<PendingLap>,
    sport_code: Option<u8>,
    sport_text: Option<String>,
) {
    activity.records.sort_by_key(|r| r.timestamp);
    if let Some(first) = activity.records.first().map(|r| r.timestamp) {
        for record in &mut activity.records {
            record.t = (record.timestamp - first).num_milliseconds() as f64 / 1000.0;
        }
    }

    if let Some(text) = sport_text {
        activity.sport_name = text;
    } else if let Some(code) = sport_code {
        activity.sport_name = sport_name(code).to_string();
    }
    if activity.sport_name.is_empty() {
        activity.sport_name = "generic".to_string();
    }
    activity.sport = Sport::from_fit_name(&activity.sport_name);

    if activity.start_time.is_none() {
        activity.start_time = activity.records.first().map(|r| r.timestamp);
    }

    fill_distance_from_gps(&mut activity.records);
    fill_speed_from_distance(&mut activity.records);

    activity.laps = resolve_laps(activity, &pending_laps);
}

/// Map lap messages onto record index ranges, or synthesise distance splits.
fn resolve_laps(activity: &Activity, pending: &[PendingLap]) -> Vec<Lap> {
    let records = &activity.records;
    if records.is_empty() {
        return Vec::new();
    }

    let mut laps = Vec::new();
    if pending.is_empty() {
        let every = if activity.sport.prefers_pace() { 1000.0 } else { 5000.0 };
        for (i, (start, end)) in auto_lap_ranges(records, every).into_iter().enumerate() {
            laps.push(make_lap(i + 1, records, start, end, None, None));
        }
        return laps;
    }

    let mut cursor = 0usize;
    for (i, lap) in pending.iter().enumerate() {
        let start = match lap.start_time {
            Some(t) => records
                .partition_point(|r| r.timestamp < t)
                .max(cursor)
                .min(records.len()),
            None => cursor,
        };
        let end = match lap.end_time {
            Some(t) if start < records.len() => {
                let mut e = records.partition_point(|r| r.timestamp <= t);
                if e <= start {
                    e = start + 1;
                }
                e.min(records.len())
            }
            _ => records.len(),
        };
        if start >= end {
            continue;
        }
        cursor = end;
        laps.push(make_lap(
            i + 1,
            records,
            start,
            end,
            lap.start_time,
            lap.trigger.clone(),
        ));
    }
    if laps.is_empty() {
        laps.push(make_lap(1, records, 0, records.len(), None, None));
    }
    laps
}

fn make_lap(
    index: usize,
    records: &[Record],
    start: usize,
    end: usize,
    start_time: Option<DateTime<Utc>>,
    trigger: Option<String>,
) -> Lap {
    let start_t = records[start].t;
    let end_t = records[end - 1].t;
    Lap {
        index,
        start_time,
        record_start: start,
        record_end: end,
        start_t,
        end_t,
        trigger,
        stats: lap_stats(records, (start, end)),
    }
}

fn build_record(fields: &[FitDataField]) -> Option<Record> {
    let timestamp = timestamp_field(fields, &["timestamp"])?;
    Some(Record {
        timestamp,
        t: 0.0,
        lat: numeric_field(fields, &["position_lat"]).map(semicircles_to_degrees),
        lon: numeric_field(fields, &["position_long"]).map(semicircles_to_degrees),
        distance: numeric_field(fields, &["distance"]),
        speed: numeric_field(fields, &["enhanced_speed", "speed"]),
        altitude: numeric_field(fields, &["enhanced_altitude", "altitude"]),
        heart_rate: numeric_field(fields, &["heart_rate"]),
        power: numeric_field(fields, &["power"]),
        cadence: numeric_field(fields, &["cadence"]),
        temperature: numeric_field(fields, &["temperature"]),
    })
}

fn build_session(fields: &[FitDataField]) -> Session {
    Session {
        total_elapsed_time: numeric_field(fields, &["total_elapsed_time"]),
        total_timer_time: numeric_field(fields, &["total_timer_time"]),
        total_distance: numeric_field(fields, &["total_distance"]),
        total_calories: numeric_field(fields, &["total_calories"]),
        total_ascent: numeric_field(fields, &["total_ascent"]),
        total_descent: numeric_field(fields, &["total_descent"]),
        avg_speed: numeric_field(fields, &["enhanced_avg_speed", "avg_speed"]),
        max_speed: numeric_field(fields, &["enhanced_max_speed", "max_speed"]),
        avg_heart_rate: numeric_field(fields, &["avg_heart_rate"]),
        max_heart_rate: numeric_field(fields, &["max_heart_rate"]),
        avg_power: numeric_field(fields, &["avg_power"]),
        max_power: numeric_field(fields, &["max_power"]),
        avg_cadence: numeric_field(fields, &["avg_cadence"]),
        threshold_power: numeric_field(fields, &["threshold_power"]),
    }
}

fn first_field<'a>(fields: &'a [FitDataField], names: &[&str]) -> Option<&'a Value> {
    fields
        .iter()
        .find(|f| names.iter().any(|n| f.name().eq_ignore_ascii_case(n)))
        .map(FitDataField::value)
}

/// Numeric value of the first matching field.
fn numeric_field(fields: &[FitDataField], names: &[&str]) -> Option<f64> {
    first_field(fields, names).and_then(value_as_f64)
}

/// Unsigned enum code of the first matching field.
fn code_field(fields: &[FitDataField], names: &[&str]) -> Option<u8> {
    match first_field(fields, names)? {
        Value::Enum(code) => Some(*code),
        Value::UInt8(code) => Some(*code),
        Value::Byte(code) => Some(*code),
        Value::UInt16(code) => Some(u8::try_from(*code).ok()?),
        other => value_as_f64(other).map(|v| v as u8),
    }
}

/// String value of the first matching field.
fn text_field(fields: &[FitDataField], names: &[&str]) -> Option<String> {
    match first_field(fields, names)? {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Enum(code) => Some(code.to_string()),
        _ => None,
    }
}

/// Timestamp value of the first matching field, normalised to UTC.
fn timestamp_field(fields: &[FitDataField], names: &[&str]) -> Option<DateTime<Utc>> {
    match first_field(fields, names)? {
        Value::Timestamp(dt) => Some(dt.with_timezone(&Utc)),
        _ => None,
    }
}

fn value_as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Byte(v) => Some(*v as f64),
        Value::Enum(v) => Some(*v as f64),
        Value::SInt8(v) => Some(*v as f64),
        Value::UInt8(v) => Some(*v as f64),
        Value::SInt16(v) => Some(*v as f64),
        Value::UInt16(v) => Some(*v as f64),
        Value::SInt32(v) => Some(*v as f64),
        Value::UInt32(v) => Some(*v as f64),
        Value::SInt64(v) => Some(*v as f64),
        Value::UInt64(v) => Some(*v as f64),
        Value::UInt8z(v) => Some(*v as f64),
        Value::UInt16z(v) => Some(*v as f64),
        Value::UInt32z(v) => Some(*v as f64),
        Value::UInt64z(v) => Some(*v as f64),
        Value::Float32(v) => Some(*v as f64),
        Value::Float64(v) => Some(*v),
        Value::Array(items) => items.first().and_then(value_as_f64),
        Value::Timestamp(_) | Value::String(_) | Value::Invalid => None,
    }
}

/// Message type name, lower-cased with underscores.
fn message_kind_name(kind: MesgNum) -> String {
    let debug = format!("{kind:?}");
    let mut out = String::with_capacity(debug.len() + 4);
    for (i, ch) in debug.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// FIT `sport` enum code to profile name.
fn sport_name(code: u8) -> &'static str {
    match code {
        0 => "generic",
        1 => "running",
        2 => "cycling",
        3 => "transition",
        4 => "fitness_equipment",
        5 => "swimming",
        10 => "training",
        11 => "walking",
        15 => "rowing",
        16 => "mountaineering",
        17 => "hiking",
        18 => "multisport",
        19 => "paddling",
        21 => "e_biking",
        25 => "golf",
        31 => "rock_climbing",
        35 => "snowshoeing",
        41 => "kayaking",
        _ => "other",
    }
}

/// FIT `manufacturer` enum code to a readable name for the common vendors.
fn manufacturer_name(code: u8) -> String {
    match code {
        1 => "Garmin".to_string(),
        2 => "Garmin".to_string(),
        23 => "Polar".to_string(),
        32 => "Wahoo".to_string(),
        34 => "Suunto".to_string(),
        69 => "Stages".to_string(),
        115 => "Zwift".to_string(),
        255 => "开发".to_string(),
        other => format!("厂商 #{other}"),
    }
}
