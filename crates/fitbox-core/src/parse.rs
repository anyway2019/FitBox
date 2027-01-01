//! FIT file parsing: raw messages in, an `Activity` out.
//!
//! `fitparser` applies the FIT profile's scale and offset, so values arrive in
//! real units (metres, m/s, watts). Positions are the exception: they stay in
//! semicircles and are converted here.

use std::collections::HashMap;
use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use fitparser::de::{from_reader_with_options, DecodeOption};
use fitparser::profile::field_types::{
    Event as FitEvent, EventType, LapTrigger, Sport as FitSport, SubSport,
};
use fitparser::profile::MesgNum;
use fitparser::{FitDataField, FitDataRecord, Value};

use crate::geo::semicircles_to_degrees;
use crate::metrics::{fill_distance_from_gps, fill_speed_from_distance, lap_stats};
use crate::model::{
    Activity, ActivityEvent, DeveloperFieldInfo, DeveloperSample, HrvSample, Lap, RawMessage,
    Record, Session, Sport,
};

/// Why a file could not be turned into an activity.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("读取文件失败: {0}")]
    Io(#[from] std::io::Error),
    #[error("FIT 解析失败: {0}")]
    Fit(String),
    #[error("Strava: {0}")]
    Streams(String),
}

/// Read a FIT file or a saved Strava stream snapshot from disk.
pub fn load_activity(path: &Path) -> Result<Activity, ParseError> {
    let bytes = std::fs::read(path)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    if name.to_ascii_lowercase().ends_with(".strava.json") {
        return crate::connectors::parse_snapshot(name, &bytes)
            .map_err(|e| ParseError::Streams(e.to_string()));
    }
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
                Err(relaxed) => Err(ParseError::Fit(format!(
                    "{strict}；忽略校验后仍失败：{relaxed}"
                ))),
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

struct DeveloperCatalog {
    descriptions: Vec<DeveloperFieldInfo>,
    by_name: HashMap<String, DeveloperFieldInfo>,
    by_name_and_number: HashMap<(String, u8), DeveloperFieldInfo>,
}

fn build(
    file_name: String,
    file_size: u64,
    raw: &[FitDataRecord],
    parse_warning: Option<String>,
) -> Activity {
    let catalog = collect_developer_fields(raw);
    let mut activity = Activity {
        file_name,
        file_size,
        parse_warning,
        developer_field_descriptions: catalog.descriptions.clone(),
        ..Activity::default()
    };
    let mut pending_laps: Vec<PendingLap> = Vec::new();
    let mut sport_code: Option<u8> = None;
    let mut sport_text: Option<String> = None;
    let mut last_record_timestamp: Option<DateTime<Utc>> = None;

    for message in raw {
        let fields = message.fields();
        let raw_kind = message_kind_name(message.kind());
        activity.raw_messages.push(RawMessage {
            kind: raw_kind,
            fields: fields
                .iter()
                .map(|f| (f.name().to_string(), f.to_string()))
                .collect(),
        });

        match message.kind() {
            MesgNum::Record => {
                if let Some(record) = build_record(fields, &catalog) {
                    last_record_timestamp = Some(record.timestamp);
                    activity.records.push(record);
                }
            }
            MesgNum::Lap => {
                pending_laps.push(PendingLap {
                    start_time: timestamp_field(fields, &["start_time", "timestamp"]),
                    end_time: timestamp_field(fields, &["timestamp"]),
                    trigger: profile_enum_field(fields, &["lap_trigger"], |code| {
                        LapTrigger::from(code).to_string()
                    }),
                });
                if sport_code.is_none() {
                    sport_code = code_field(fields, &["sport"]);
                }
            }
            MesgNum::Session => {
                let session = build_session(fields);
                activity.session = Some(session.clone());
                activity.sessions.push(session);
                if let Some(code) = code_field(fields, &["sport"]) {
                    sport_code = Some(code);
                }
                if let Some(text) = text_field(fields, &["sport"]) {
                    sport_text = Some(text);
                }
            }
            MesgNum::Event => {
                activity.events.push(ActivityEvent {
                    timestamp: timestamp_field(fields, &["timestamp"]),
                    t: None,
                    category: profile_enum_field(fields, &["event", "category"], |code| {
                        FitEvent::from(code).to_string()
                    })
                    .unwrap_or_default(),
                    kind: profile_enum_field(fields, &["event_type", "kind"], |code| {
                        EventType::from(code).to_string()
                    })
                    .unwrap_or_default(),
                    event_group: numeric_field(fields, &["event_group"]).map(|v| v as u32),
                });
            }
            MesgNum::Hrv => {
                if let Some(rr) = numeric_array_field(fields, "time") {
                    let rr_intervals: Vec<f64> = rr
                        .into_iter()
                        .filter(|seconds| {
                            seconds.is_finite() && *seconds >= 0.2 && *seconds <= 10.0
                        })
                        .collect();
                    if !rr_intervals.is_empty() {
                        activity.hrv_samples.push(HrvSample {
                            timestamp: last_record_timestamp,
                            t: None,
                            rr_intervals,
                        });
                    }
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
                    activity.threshold_power =
                        numeric_field(fields, &["functional_threshold_power", "threshold_power"])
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

fn collect_developer_fields(raw: &[FitDataRecord]) -> DeveloperCatalog {
    let mut applications: HashMap<u8, String> = HashMap::new();
    for message in raw {
        if message.kind() != MesgNum::DeveloperDataId {
            continue;
        }
        let fields = message.fields();
        let Some(index) = code_field(fields, &["developer_data_index"]) else {
            continue;
        };
        let manufacturer = text_field(fields, &["manufacturer_id", "manufacturer"])
            .map(|name| match name.to_ascii_lowercase().as_str() {
                "garmin" => "Garmin".to_string(),
                "polar" => "Polar".to_string(),
                "wahoo" => "Wahoo".to_string(),
                "suunto" => "Suunto".to_string(),
                "stages" => "Stages".to_string(),
                "zwift" => "Zwift".to_string(),
                _ => name,
            })
            .or_else(|| {
                code_field(fields, &["manufacturer_id", "manufacturer"]).map(manufacturer_name)
            });
        let application_id = byte_array_text(first_field(fields, &["application_id"]));
        let developer_id = byte_array_text(first_field(fields, &["developer_id"]));
        let version = numeric_field(fields, &["application_version"]).map(|v| v as u64);
        let mut parts = Vec::new();
        if let Some(name) = manufacturer {
            parts.push(name);
        }
        if let Some(id) = application_id.or(developer_id) {
            parts.push(id);
        }
        if let Some(version) = version {
            parts.push(format!("v{version}"));
        }
        if parts.is_empty() {
            parts.push(format!("Developer #{index}"));
        }
        applications.insert(index, parts.join(" · "));
    }

    let mut descriptions = Vec::new();
    for message in raw {
        if message.kind() != MesgNum::FieldDescription {
            continue;
        }
        let fields = message.fields();
        let Some(index) = code_field(fields, &["developer_data_index"]) else {
            continue;
        };
        let number = code_field(fields, &["field_definition_number"]).unwrap_or(0);
        let name = text_field(fields, &["field_name"])
            .unwrap_or_else(|| format!("unknown_developer_field_{number}"));
        let native_mesg = text_field(fields, &["native_mesg_num"]);
        let native_number = code_field(fields, &["native_field_num"]);
        let native_field = match (native_mesg, native_number) {
            (Some(mesg), Some(field)) => Some(format!("{mesg}.{field}")),
            (Some(mesg), None) => Some(mesg),
            _ => None,
        };
        descriptions.push(DeveloperFieldInfo {
            developer_data_index: index,
            field_definition_number: number,
            name,
            units: text_field(fields, &["units"]).unwrap_or_default(),
            native_field,
            scale: numeric_field(fields, &["scale"]),
            offset: numeric_field(fields, &["offset"]),
            application: applications.get(&index).cloned(),
        });
    }

    let mut by_name = HashMap::new();
    let mut by_name_and_number = HashMap::new();
    for description in &descriptions {
        by_name
            .entry(description.name.clone())
            .or_insert_with(|| description.clone());
        by_name_and_number
            .entry((
                description.name.clone(),
                description.field_definition_number,
            ))
            .or_insert_with(|| description.clone());
    }
    DeveloperCatalog {
        descriptions,
        by_name,
        by_name_and_number,
    }
}

/// Sort the timeline, derive missing channels, and resolve sessions and laps.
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

    let had_distance = activity.records.iter().any(|r| r.distance.is_some());
    let had_speed = activity.records.iter().any(|r| r.speed.is_some());
    fill_distance_from_gps(&mut activity.records);
    fill_speed_from_distance(&mut activity.records);
    let distance_derived = !had_distance && activity.records.iter().any(|r| r.distance.is_some());
    activity.distance_derived_from_gps = distance_derived;
    activity.speed_derived_from_distance =
        !had_speed && activity.records.iter().any(|r| r.speed.is_some());

    resolve_sessions(activity);

    if let Some(first) = activity.records.first().map(|r| r.timestamp) {
        for event in &mut activity.events {
            event.t = event
                .timestamp
                .map(|timestamp| (timestamp - first).num_milliseconds() as f64 / 1000.0);
        }
        for sample in &mut activity.hrv_samples {
            sample.t = sample
                .timestamp
                .map(|timestamp| (timestamp - first).num_milliseconds() as f64 / 1000.0);
        }
    }

    activity.session = activity.sessions.last().cloned();
    activity.laps = resolve_laps(activity, &pending_laps);
    for lap in &mut activity.laps {
        lap.session_index = activity
            .sessions
            .iter()
            .position(|session| {
                lap.record_start >= session.record_start && lap.record_start < session.record_end
            })
            .or_else(|| {
                activity.sessions.iter().position(|session| {
                    lap.record_end > session.record_start && lap.record_start < session.record_end
                })
            });
    }
}

fn resolve_sessions(activity: &mut Activity) {
    if activity.sessions.is_empty() {
        return;
    }
    let records = &activity.records;
    let n = records.len();
    let mut cursor = 0usize;
    let mut ranges = Vec::with_capacity(activity.sessions.len());
    for (index, session) in activity.sessions.iter().enumerate() {
        let mut start = if let Some(start_time) = session.start_time {
            records.partition_point(|record| record.timestamp < start_time)
        } else {
            cursor
        };
        start = start.max(cursor).min(n);
        let next_start = activity
            .sessions
            .get(index + 1)
            .and_then(|next| next.start_time);
        let mut end = if let Some(end_time) = session.timestamp {
            records.partition_point(|record| record.timestamp <= end_time)
        } else if let Some(start_time) = session.start_time {
            let duration = session
                .total_elapsed_time
                .or(session.total_timer_time)
                .unwrap_or(0.0);
            if duration > 0.0 {
                let cutoff = start_time + Duration::milliseconds((duration * 1000.0) as i64);
                records.partition_point(|record| record.timestamp <= cutoff)
            } else if let Some(next_start) = next_start {
                records.partition_point(|record| record.timestamp < next_start)
            } else {
                n
            }
        } else if let Some(next_start) = next_start {
            records.partition_point(|record| record.timestamp < next_start)
        } else {
            n
        };
        if end < start {
            end = start;
        }
        end = end.min(n);
        cursor = end;
        ranges.push((start, end));
    }

    for (session, range) in activity.sessions.iter_mut().zip(ranges) {
        session.record_start = range.0;
        session.record_end = range.1;
        if range.0 < range.1 {
            let stats = lap_stats(&activity.records, range);
            session.start_t = activity.records[range.0].t;
            session.end_t = activity.records[range.1 - 1].t;
            if session.total_elapsed_time.is_none() {
                session.total_elapsed_time = Some(stats.elapsed_time);
            }
            if session.total_distance.is_none()
                && activity.records[range.0].distance.is_some()
                && activity.records[range.1 - 1].distance.is_some()
            {
                session.total_distance = Some(stats.distance);
            }
            if session.avg_speed.is_none() {
                session.avg_speed = stats.avg_speed;
            }
            if session.max_speed.is_none() {
                session.max_speed = stats.max_speed;
            }
            if session.avg_heart_rate.is_none() {
                session.avg_heart_rate = stats.avg_heart_rate;
            }
            if session.max_heart_rate.is_none() {
                session.max_heart_rate = stats.max_heart_rate;
            }
            if session.avg_power.is_none() {
                session.avg_power = stats.avg_power;
            }
            if session.max_power.is_none() {
                session.max_power = stats.max_power;
            }
            if session.avg_cadence.is_none() {
                session.avg_cadence = stats.avg_cadence;
            }
        } else {
            session.start_t = activity
                .records
                .get(range.0)
                .map(|record| record.t)
                .unwrap_or(0.0);
            session.end_t = session.start_t;
        }
    }
}

/// Map native FIT lap messages onto record index ranges.
///
/// Automatic work intervals live in the Analysis pipeline; they must never be
/// promoted into `Activity::laps`, because this collection represents laps the
/// device actually declared. Returning an empty vec keeps that distinction
/// visible in the UI and gives the Laps empty state a real representation.
fn resolve_laps(activity: &Activity, pending: &[PendingLap]) -> Vec<Lap> {
    let records = &activity.records;
    if records.is_empty() || pending.is_empty() {
        return Vec::new();
    }

    let mut laps = Vec::new();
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
        session_index: None,
        stats: lap_stats(records, (start, end)),
    }
}

fn build_record(fields: &[FitDataField], developer_catalog: &DeveloperCatalog) -> Option<Record> {
    let timestamp = timestamp_field(fields, &["timestamp"])?;
    let mut developer_fields: Vec<DeveloperSample> = fields
        .iter()
        .filter_map(|field| {
            let name = field.name();
            let description = developer_catalog
                .by_name_and_number
                .get(&(name.to_string(), field.number()))
                .or_else(|| developer_catalog.by_name.get(name));
            if description.is_none() && !name.starts_with("unknown_dev_field_") {
                return None;
            }
            let value = value_as_f64(field.value()).filter(|v| v.is_finite())?;
            let unknown_identity = name.strip_prefix("unknown_dev_field_").and_then(|rest| {
                let mut parts = rest.split('_');
                Some((
                    parts.next()?.parse::<u8>().ok()?,
                    parts.next()?.parse::<u8>().ok()?,
                ))
            });
            Some(DeveloperSample {
                name: name.to_string(),
                value,
                developer_data_index: description
                    .map(|info| info.developer_data_index)
                    .or_else(|| unknown_identity.map(|(index, _)| index)),
                field_definition_number: description
                    .map(|info| info.field_definition_number)
                    .or_else(|| unknown_identity.map(|(_, number)| number)),
            })
        })
        .collect();
    // fitparser exposes developer fields in a HashMap-backed collection, so
    // their iteration order is not stable. Sort by their FIT identity to keep
    // the catalog, channel registry, and raw CSV export deterministic.
    developer_fields.sort_by(|a, b| {
        (a.developer_data_index, a.field_definition_number, &a.name).cmp(&(
            b.developer_data_index,
            b.field_definition_number,
            &b.name,
        ))
    });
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
        developer_fields,
    })
}

fn build_session(fields: &[FitDataField]) -> Session {
    let sport = profile_enum_field(fields, &["sport"], |code| FitSport::from(code).to_string());
    Session {
        start_time: timestamp_field(fields, &["start_time"]),
        timestamp: timestamp_field(fields, &["timestamp"]),
        sport,
        sub_sport: profile_enum_field(fields, &["sub_sport"], |code| {
            SubSport::from(code).to_string()
        }),
        record_start: 0,
        record_end: 0,
        start_t: 0.0,
        end_t: 0.0,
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

/// Numeric value array of the first matching field.
fn numeric_array_field(fields: &[FitDataField], name: &str) -> Option<Vec<f64>> {
    match first_field(fields, &[name])? {
        Value::Array(items) => Some(items.iter().filter_map(value_as_f64).collect()),
        other => value_as_f64(other).map(|value| vec![value]),
    }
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

/// Read an enum field from fitparser, preserving already-decoded profile names
/// and turning numeric unknown/raw codes into readable FIT profile labels.
fn profile_enum_field(
    fields: &[FitDataField],
    names: &[&str],
    map_code: impl FnOnce(u8) -> String,
) -> Option<String> {
    match first_field(fields, names)? {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        _ => code_field(fields, names).map(map_code),
    }
}

fn byte_array_text(value: Option<&Value>) -> Option<String> {
    let Value::Array(items) = value? else {
        return None;
    };
    let bytes: Vec<u8> = items
        .iter()
        .filter_map(value_as_f64)
        .filter(|v| *v >= 0.0 && *v <= 255.0)
        .map(|v| v as u8)
        .collect();
    if bytes.is_empty() {
        return None;
    }
    if bytes
        .iter()
        .all(|byte| *byte == 0 || (0x20..=0x7E).contains(byte))
    {
        let text: String = bytes
            .iter()
            .copied()
            .filter(|byte| *byte != 0)
            .map(char::from)
            .collect();
        if !text.trim().is_empty() && !text.chars().any(|ch| ch.is_control()) {
            return Some(text);
        }
    }
    let mut hex = String::from("0x");
    for byte in bytes.iter().take(8) {
        hex.push_str(&format!("{byte:02X}"));
    }
    Some(hex)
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
