//! Only the fields needed to replay the activity are retained. No athlete
//! profile, social metadata, arbitrary description or raw response is cached.
use super::{ImportError, MAX_FILE};
use crate::{model::StravaSource, Activity, Record, Sport};
use chrono::{DateTime, Duration};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Info {
    id: u64,
    sport_type: String,
    start_date: String,
    device_watts: Option<bool>,
}

#[derive(Serialize, Deserialize)]
struct Stream<T> {
    data: Vec<T>,
}

type Values = Option<Stream<Option<f64>>>;

#[derive(Serialize, Deserialize)]
struct Streams {
    time: Stream<u32>,
    latlng: Option<Stream<Option<[f64; 2]>>>,
    distance: Values,
    altitude: Values,
    velocity_smooth: Values,
    heartrate: Values,
    cadence: Values,
    watts: Values,
    temp: Values,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u8,
    info: Info,
    streams: Streams,
}

pub(super) fn snapshot(id: u64, info: &[u8], streams: &[u8]) -> Result<Vec<u8>, ImportError> {
    let info: Info = serde_json::from_slice(info).map_err(|_| ImportError::InvalidData)?;
    if info.id != id {
        return Err(ImportError::InvalidData);
    }
    let streams = serde_json::from_slice(streams).map_err(|_| ImportError::InvalidData)?;
    serde_json::to_vec(&Snapshot {
        version: 1,
        info,
        streams,
    })
    .map_err(|_| ImportError::InvalidData)
}

pub(crate) fn parse_snapshot(name: String, bytes: &[u8]) -> Result<Activity, ImportError> {
    if bytes.len() > MAX_FILE {
        return Err(ImportError::TooLarge);
    }
    let Snapshot {
        version,
        info,
        streams: s,
    } = serde_json::from_slice(bytes).map_err(|_| ImportError::InvalidData)?;
    let start = DateTime::parse_from_rfc3339(&info.start_date)
        .map_err(|_| ImportError::InvalidData)?
        .to_utc();
    let time = &s.time.data;
    let first = *time.first().ok_or(ImportError::NoActivity)?;
    let values = [
        &s.distance,
        &s.altitude,
        &s.velocity_smooth,
        &s.heartrate,
        &s.cadence,
        &s.watts,
        &s.temp,
    ];
    if version != 1
        || info.id == 0
        || info.sport_type.is_empty()
        || info.sport_type.len() > 64
        || !info
            .sport_type
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || time.len() > 500_000
        || time.windows(2).any(|p| p[1] < p[0])
        || time.last().is_some_and(|t| *t > 14 * 86400)
        || values
            .into_iter()
            .flatten()
            .any(|v| v.data.len() != time.len() || v.data.iter().flatten().any(|n| n.abs() > 1e8))
        || s.latlng.as_ref().is_some_and(|v| {
            v.data.len() != time.len()
                || v.data
                    .iter()
                    .flatten()
                    .any(|[lat, lon]| lat.abs() > 90. || lon.abs() > 180.)
        })
    {
        return Err(ImportError::InvalidData);
    }
    if !values
        .into_iter()
        .flatten()
        .any(|v| v.data.iter().any(Option::is_some))
        && !s
            .latlng
            .as_ref()
            .is_some_and(|v| v.data.iter().any(Option::is_some))
    {
        return Err(ImportError::NoActivity);
    }
    let sport = match info.sport_type.as_str() {
        "Run" | "TrailRun" | "VirtualRun" => Sport::Running,
        "Ride" | "GravelRide" | "MountainBikeRide" | "EBikeRide" | "VirtualRide"
        | "EMountainBikeRide" => Sport::Cycling,
        "Swim" => Sport::Swimming,
        "Workout" | "WeightTraining" => Sport::Training,
        other => Sport::from_fit_name(other),
    };
    let mut records = Vec::with_capacity(time.len());
    for (i, &offset) in time.iter().enumerate() {
        let value = |v: &Values| v.as_ref().and_then(|v| v.data[i]);
        let xy = s.latlng.as_ref().and_then(|v| v.data[i]);
        records.push(Record {
            timestamp: start
                .checked_add_signed(Duration::seconds(offset.into()))
                .ok_or(ImportError::InvalidData)?,
            t: (offset - first).into(),
            lat: xy.map(|xy| xy[0]),
            lon: xy.map(|xy| xy[1]),
            distance: value(&s.distance),
            speed: value(&s.velocity_smooth),
            altitude: value(&s.altitude),
            heart_rate: value(&s.heartrate),
            power: value(&s.watts),
            cadence: value(&s.cadence),
            temperature: value(&s.temp),
            developer_fields: vec![],
        });
    }
    Ok(Activity {
        strava: Some(StravaSource {
            id: info.id,
            device_watts: info.device_watts,
        }),
        file_name: name,
        file_size: bytes.len() as u64,
        sport,
        sport_name: info.sport_type,
        start_time: Some(records[0].timestamp),
        records,
        ..Activity::default()
    })
}
