//! Safe repair: trim an activity into a new FIT file.
//!
//! The source file is never touched. A trim produces a new, valid FIT file that
//! holds only the samples inside the selected time range, so the user can hand
//! the copy to another tool and keep the original intact.
//!
//! The trimmed copy keeps the scalar record channels (position, distance,
//! speed, altitude, heart rate, cadence, power, temperature). File-level content
//! that cannot be reproduced faithfully - developer fields, HRV messages, events
//! and native laps - is reported as dropped content so the UI can warn before
//! the copy is written.

use std::ops::Range;

use fitparser::profile::field_types::{Sport as FitSport, SubSport};
use thiserror::Error;

use crate::metrics;
use crate::model::{Activity, Record, Session, Sport};
use crate::synth::{self, mesg, Base, FieldDef, Writer};

/// Channel identifiers reported by the preview, so the UI can localise them.
pub const CHANNEL_GPS: &str = "gps";
pub const CHANNEL_DISTANCE: &str = "distance";
pub const CHANNEL_SPEED: &str = "speed";
pub const CHANNEL_ALTITUDE: &str = "altitude";
pub const CHANNEL_HEART_RATE: &str = "heart_rate";
pub const CHANNEL_POWER: &str = "power";
pub const CHANNEL_CADENCE: &str = "cadence";
pub const CHANNEL_TEMPERATURE: &str = "temperature";

/// File-level content that a trimmed copy cannot preserve.
pub const DROPPED_DEVELOPER_FIELDS: &str = "developer_fields";
pub const DROPPED_HRV: &str = "hrv";
pub const DROPPED_EVENTS: &str = "events";
pub const DROPPED_LAPS: &str = "laps";
pub const DROPPED_SESSIONS: &str = "excluded_sessions";

/// What a trim would keep and drop.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrimPreview {
    /// Start of the selected range in seconds since the first sample.
    pub start_t: f64,
    /// End of the selected range in seconds since the first sample.
    pub end_t: f64,
    pub kept_records: usize,
    pub kept_sessions: usize,
    /// Actual sample bounds, which may be inside the requested interval.
    pub sample_range: Option<(f64, f64)>,
    pub removed_records: usize,
    pub kept_duration_s: f64,
    pub removed_duration_s: f64,
    /// Distance inside the kept range, when the file carries a distance channel.
    pub kept_distance_m: Option<f64>,
    pub removed_distance_m: Option<f64>,
    /// Channels that lose every sample inside the kept range.
    pub emptied_channels: Vec<String>,
    /// File-level content the trimmed copy cannot preserve.
    pub dropped_content: Vec<String>,
    /// Whether the range can be trimmed at all.
    pub valid: bool,
    /// Machine-readable reason when the range cannot be trimmed.
    pub reason: Option<String>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RepairError {
    #[error("the selected range needs finite start and end times in increasing order")]
    InvertedRange,
    #[error("the selected range keeps no samples")]
    EmptyRange,
}

// parse::finalize sorts by timestamp. Include both endpoints, even for
// duplicates, and never infer a record count from a duration.
fn record_range(
    activity: &Activity,
    start_t: f64,
    end_t: f64,
) -> Result<Range<usize>, RepairError> {
    if !start_t.is_finite() || !end_t.is_finite() || start_t >= end_t {
        return Err(RepairError::InvertedRange);
    }
    let start = activity.records.partition_point(|r| r.t < start_t);
    let end = activity.records.partition_point(|r| r.t <= end_t);
    if start >= end {
        return Err(RepairError::EmptyRange);
    }
    Ok(start..end)
}

fn session_ranges(
    activity: &Activity,
    range: Range<usize>,
) -> impl Iterator<Item = (&Session, Range<usize>)> {
    activity.sessions.iter().filter_map(move |session| {
        let start = session.record_start.max(range.start);
        let end = session.record_end.min(range.end);
        (start < end).then(|| (session, start - range.start..end - range.start))
    })
}

// A device may reset its counter at a sport change. Accumulate the measured
// deltas, retaining gaps instead of turning them into zeroes.
fn rebased_distances(records: &[Record]) -> impl Iterator<Item = Option<f64>> + '_ {
    let mut previous: Option<f64> = None;
    let mut total = 0.0;
    records.iter().map(move |r| {
        let value = r.distance.filter(|d| d.is_finite())?;
        if let Some(last) = previous {
            total += (value - last).max(0.0);
        }
        previous = Some(value);
        // FIT stores cumulative distance in centimetres. Round the output,
        // not each delta, so CSV/JSON and a reloaded FIT agree.
        Some((total * 100.0).round() / 100.0)
    })
}

pub(crate) fn distance_span(records: &[Record]) -> Option<f64> {
    records.first()?.distance?;
    rebased_distances(records).last()?
}

/// Describe what a trim would keep and drop, without touching any file.
pub fn trim_preview(activity: &Activity, start_t: f64, end_t: f64) -> TrimPreview {
    let mut preview = TrimPreview {
        start_t,
        end_t,
        ..Default::default()
    };
    let range = match record_range(activity, start_t, end_t) {
        Ok(range) => range,
        Err(error) => {
            preview.reason = Some(
                match error {
                    RepairError::InvertedRange => "inverted_range",
                    RepairError::EmptyRange => "empty_range",
                }
                .to_string(),
            );
            return preview;
        }
    };
    let kept = &activity.records[range.clone()];
    let first = &kept[0];
    let last = &kept[kept.len() - 1];
    preview.valid = true;
    preview.sample_range = Some((first.t, last.t));
    preview.kept_records = kept.len();
    preview.removed_records = activity.records.len() - kept.len();
    preview.kept_sessions = session_ranges(activity, range).count();
    preview.kept_duration_s = last.t - first.t;
    preview.removed_duration_s = (activity.elapsed_time() - preview.kept_duration_s).max(0.0);
    preview.kept_distance_m = distance_span(kept);
    preview.removed_distance_m = distance_span(&activity.records)
        .zip(preview.kept_distance_m)
        .map(|(total, kept)| (total - kept).max(0.0));
    preview.emptied_channels = emptied_channels(activity, kept);
    preview.dropped_content = dropped_content(activity, preview.kept_sessions);
    preview
}

fn emptied_channels(activity: &Activity, kept: &[Record]) -> Vec<String> {
    type Channel = (&'static str, fn(&Record) -> bool);
    let channels: [Channel; 8] = [
        (CHANNEL_GPS, Record::has_position),
        (CHANNEL_DISTANCE, |record| record.distance.is_some()),
        (CHANNEL_SPEED, |record| record.speed.is_some()),
        (CHANNEL_ALTITUDE, |record| record.altitude.is_some()),
        (CHANNEL_HEART_RATE, |record| record.heart_rate.is_some()),
        (CHANNEL_POWER, |record| record.power.is_some()),
        (CHANNEL_CADENCE, |record| record.cadence.is_some()),
        (CHANNEL_TEMPERATURE, |record| record.temperature.is_some()),
    ];
    channels
        .into_iter()
        .filter(|(_, has_value)| {
            !kept.iter().any(has_value) && activity.records.iter().any(has_value)
        })
        .map(|(id, _)| id.to_string())
        .collect()
}

/// File-level content that the trimmed copy cannot reproduce.
fn dropped_content(activity: &Activity, kept_sessions: usize) -> Vec<String> {
    let mut dropped = Vec::new();
    if !activity.developer_field_descriptions.is_empty()
        || activity
            .records
            .iter()
            .any(|r| !r.developer_fields.is_empty())
    {
        dropped.push(DROPPED_DEVELOPER_FIELDS.to_string());
    }
    if !activity.hrv_samples.is_empty() {
        dropped.push(DROPPED_HRV.to_string());
    }
    if !activity.events.is_empty() {
        dropped.push(DROPPED_EVENTS.to_string());
    }
    if !activity.laps.is_empty() {
        dropped.push(DROPPED_LAPS.to_string());
    }
    if activity.sessions.len() > kept_sessions {
        dropped.push(DROPPED_SESSIONS.to_string());
    }
    dropped
}

/// A scoped analysis view keeps developer samples for CSV but never reuses
/// out-of-range records, raw messages or whole-file summary fields.
pub fn activity_for_range(
    activity: &Activity,
    start_t: f64,
    end_t: f64,
) -> Result<Activity, RepairError> {
    let range = record_range(activity, start_t, end_t)?;
    let kept = &activity.records[range.clone()];
    let mut records = kept.to_vec();
    for (record, distance) in records.iter_mut().zip(rebased_distances(kept)) {
        record.t -= kept[0].t;
        record.distance = distance;
        if activity.speed_derived_from_distance {
            record.speed = None;
        }
    }
    if activity.speed_derived_from_distance {
        metrics::fill_speed_from_distance(&mut records);
    }
    let mut sessions = Vec::new();
    for (source, indices) in session_ranges(activity, range) {
        let segment = &records[indices.clone()];
        let first = &segment[0];
        let last = &segment[segment.len() - 1];
        sessions.push(Session {
            sport: source.sport.clone(),
            sub_sport: source.sub_sport.clone(),
            start_time: Some(first.timestamp),
            timestamp: Some(last.timestamp),
            record_start: indices.start,
            record_end: indices.end,
            start_t: first.t,
            end_t: last.t,
            total_elapsed_time: Some(last.t - first.t),
            total_distance: distance_span(segment),
            ..Session::default()
        });
    }
    let sport_name = match sessions.as_slice() {
        [session] => session
            .sport
            .clone()
            .unwrap_or_else(|| activity.sport_name.clone()),
        [] => activity.sport_name.clone(),
        _ => "multisport".to_string(),
    };
    let sub_sport = match sessions.as_slice() {
        [session] => session.sub_sport.clone(),
        [] => activity.sub_sport.clone(),
        _ => None,
    };
    Ok(Activity {
        strava: activity.strava,
        file_name: activity.file_name.clone(),
        file_size: activity.file_size,
        start_time: Some(records[0].timestamp),
        sport: Sport::from_fit_name(&sport_name),
        sport_name,
        sub_sport,
        device_name: activity.device_name.clone(),
        manufacturer: activity.manufacturer.clone(),
        threshold_power: activity.threshold_power,
        max_heart_rate: activity.max_heart_rate,
        resting_heart_rate: activity.resting_heart_rate,
        weight_kg: activity.weight_kg,
        session: sessions.last().cloned(),
        sessions,
        records,
        distance_derived_from_gps: activity.distance_derived_from_gps,
        speed_derived_from_distance: activity.speed_derived_from_distance,
        parse_warning: activity.parse_warning.clone(),
        ..Activity::default()
    })
}

/// Build a new FIT file in memory. Never modify the source.
pub fn trim_to_fit(activity: &Activity, start_t: f64, end_t: f64) -> Result<Vec<u8>, RepairError> {
    let scoped = activity_for_range(activity, start_t, end_t)?;
    let first = &scoped.records[0];
    let last = &scoped.records[scoped.records.len() - 1];
    let mut writer = Writer::new();
    writer.define(
        mesg::FILE_ID,
        &[
            FieldDef::new(0, Base::Enum),
            FieldDef::new(1, Base::Uint16),
            FieldDef::new(4, Base::Uint32),
        ],
    );
    writer.write(
        mesg::FILE_ID,
        &[
            synth::u8v(4),
            synth::u16v(255),
            synth::timestamp(first.timestamp.timestamp()),
        ],
    );

    // Enhanced FIT fields use the same scale and offset with wider storage.
    // The legacy 16-bit encoding would turn high readings into invalid sentinels.
    writer.define(
        mesg::RECORD,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(0, Base::Sint32),
            FieldDef::new(1, Base::Sint32),
            FieldDef::new(78, Base::Uint32),
            FieldDef::new(3, Base::Uint8),
            FieldDef::new(4, Base::Uint8),
            FieldDef::new(5, Base::Uint32),
            FieldDef::new(73, Base::Uint32),
            FieldDef::new(7, Base::Uint16),
            FieldDef::new(13, Base::Sint8),
        ],
    );
    for record in &scoped.records {
        writer.write(mesg::RECORD, &record_values(record, &scoped));
    }
    writer.define(
        mesg::SESSION,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(2, Base::Uint32),
            FieldDef::new(5, Base::Enum),
            FieldDef::new(6, Base::Enum),
            FieldDef::new(7, Base::Uint32),
            FieldDef::new(9, Base::Uint32),
        ],
    );
    let mut write_session = |records: &[Record], sport: Option<&str>, sub_sport: Option<&str>| {
        let first = &records[0];
        let last = &records[records.len() - 1];
        let distance = distance_span(records).filter(|_| !scoped.distance_derived_from_gps);
        writer.write(
            mesg::SESSION,
            &[
                synth::timestamp(last.timestamp.timestamp()),
                synth::timestamp(first.timestamp.timestamp()),
                synth::u8v(sport.map(|s| FitSport::from(s).as_u8()).unwrap_or(u8::MAX)),
                synth::u8v(
                    sub_sport
                        .map(|s| SubSport::from(s).as_u8())
                        .unwrap_or(u8::MAX),
                ),
                synth::seconds(last.t - first.t),
                distance
                    .map(synth::distance)
                    .unwrap_or_else(|| synth::u32v(u32::MAX)),
            ],
        );
    };
    if scoped.sessions.is_empty() {
        write_session(
            &scoped.records,
            Some(&scoped.sport_name),
            scoped.sub_sport.as_deref(),
        );
    } else {
        for session in &scoped.sessions {
            write_session(
                &scoped.records[session.record_start..session.record_end],
                session.sport.as_deref(),
                session.sub_sport.as_deref(),
            );
        }
    }
    writer.define(
        mesg::ACTIVITY,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(1, Base::Uint16),
        ],
    );
    writer.write(
        mesg::ACTIVITY,
        &[
            synth::timestamp(last.timestamp.timestamp()),
            synth::u16v(scoped.sessions.len().max(1) as u16),
        ],
    );
    Ok(writer.finish())
}

/// Leave derived channels for the reader to recompute. Writing them as
/// measurements would silently change their provenance.
fn record_values(record: &Record, scoped: &Activity) -> Vec<Vec<u8>> {
    vec![
        synth::timestamp(record.timestamp.timestamp()),
        match record.lat {
            Some(value) => synth::semicircles(value),
            None => synth::i32v(i32::MAX),
        },
        match record.lon {
            Some(value) => synth::semicircles(value),
            None => synth::i32v(i32::MAX),
        },
        synth::u32v(
            record
                .altitude
                .map(|v| ((v + 500.) * 5.).round() as u32)
                .unwrap_or(u32::MAX),
        ),
        match record.heart_rate {
            Some(value) => synth::u8v(value.round().clamp(0.0, 254.0) as u8),
            None => synth::u8v(u8::MAX),
        },
        match record.cadence {
            Some(value) => synth::u8v(value.round().clamp(0.0, 254.0) as u8),
            None => synth::u8v(u8::MAX),
        },
        match record
            .distance
            .filter(|_| !scoped.distance_derived_from_gps)
        {
            Some(value) => synth::distance(value),
            None => synth::u32v(u32::MAX),
        },
        synth::u32v(
            record
                .speed
                .filter(|_| !scoped.speed_derived_from_distance)
                .map(|v| (v * 1000.).round() as u32)
                .unwrap_or(u32::MAX),
        ),
        match record.power {
            Some(value) => synth::u16v(value.round().clamp(0.0, 65534.0) as u16),
            None => synth::u16v(u16::MAX),
        },
        match record.temperature {
            Some(value) => synth::i8v(value.round().clamp(-128.0, 126.0) as i8),
            None => synth::i8v(0x7F),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{sample_file, SampleOptions, SampleSport};

    const START_UNIX: i64 = 1_763_000_000;

    fn ride() -> Activity {
        let bytes = sample_file(SampleOptions {
            sport: SampleSport::Ride,
            start_unix: START_UNIX,
        });
        crate::parse::parse_activity("ride.fit".to_string(), &bytes).expect("sample parses")
    }

    #[test]
    fn preview_reports_kept_and_dropped_samples() {
        let activity = ride();

        let preview = trim_preview(&activity, 600.0, 1200.0);

        assert!(preview.valid);
        assert_eq!(preview.reason, None);
        assert_eq!(preview.kept_records, 601);
        assert_eq!(preview.removed_records, activity.records.len() - 601);
        assert!((preview.kept_duration_s - 600.0).abs() < 1e-6);
        assert!((preview.removed_duration_s - (activity.elapsed_time() - 600.0)).abs() < 1e-6);
        assert!(preview.kept_distance_m.unwrap_or(0.0) > 0.0);
    }

    #[test]
    fn preview_flags_channels_that_lose_every_sample() {
        let mut activity = ride();
        for record in activity.records.iter_mut() {
            if record.t < 600.0 || record.t > 1200.0 {
                record.power = None;
            }
        }

        let preview = trim_preview(&activity, 600.0, 1200.0);

        assert!(preview.valid);
        assert!(preview.emptied_channels.is_empty());
        let no_power = trim_preview(&activity, 100.0, 500.0);
        assert_eq!(no_power.emptied_channels, [CHANNEL_POWER]);

        let mut without_power = ride();
        for record in without_power.records.iter_mut() {
            record.power = None;
        }
        let preview = trim_preview(&without_power, 600.0, 1200.0);
        assert!(!preview
            .emptied_channels
            .contains(&CHANNEL_POWER.to_string()));
    }

    #[test]
    fn preview_rejects_ranges_that_cannot_be_trimmed() {
        let activity = ride();

        let inverted = trim_preview(&activity, 900.0, 600.0);
        assert!(!inverted.valid);
        assert_eq!(inverted.reason.as_deref(), Some("inverted_range"));

        let empty = trim_preview(&activity, 10_000.0, 20_000.0);
        assert!(!empty.valid);
        assert_eq!(empty.reason.as_deref(), Some("empty_range"));
    }

    #[test]
    fn trimmed_file_round_trips_into_a_readable_activity() {
        let activity = ride();
        let source_distance = activity
            .records
            .last()
            .and_then(|record| record.distance)
            .unwrap_or(0.0);

        let bytes = trim_to_fit(&activity, 600.0, 1200.0).expect("trim writes a file");
        let reparsed =
            crate::parse::parse_activity("trimmed.fit".to_string(), &bytes).expect("trim parses");

        assert_eq!(reparsed.records.len(), 601);
        assert!(reparsed.parse_warning.is_none());
        assert_eq!(
            reparsed.records[0].timestamp,
            activity.records[600].timestamp
        );
        assert_eq!(reparsed.records[0].distance, Some(0.0));
        assert!(reparsed.laps.is_empty());
        assert!((reparsed.records.last().expect("last").t - 600.0).abs() < 1e-6);
        assert!(reparsed.has_gps());
        assert!(reparsed.has_power());
        assert!(reparsed.has_heart_rate());

        let trimmed_distance = reparsed
            .records
            .last()
            .and_then(|record| record.distance)
            .unwrap_or(0.0);
        assert!(trimmed_distance > 0.0);
        assert!(trimmed_distance < source_distance);
        let expected = trim_preview(&activity, 600.0, 1200.0)
            .kept_distance_m
            .unwrap();
        assert!((expected - trimmed_distance).abs() < 0.01);

        let session = reparsed.session.expect("trimmed session");
        assert_eq!(session.total_distance, Some(trimmed_distance));
        assert!((session.total_elapsed_time.unwrap_or(0.0) - 600.0).abs() < 1.0);
    }

    #[test]
    fn trimmed_file_never_touches_the_source_bytes() {
        let bytes = sample_file(SampleOptions {
            sport: SampleSport::Ride,
            start_unix: START_UNIX,
        });
        let before = bytes.len();
        let activity = crate::parse::parse_activity("ride.fit".to_string(), &bytes).expect("parse");

        let trimmed = trim_to_fit(&activity, 60.0, 600.0).expect("trim");

        assert_eq!(bytes.len(), before);
        assert_eq!(
            &bytes[..],
            &sample_file(SampleOptions {
                sport: SampleSport::Ride,
                start_unix: START_UNIX
            })[..]
        );
        assert!(!trimmed.is_empty());
    }

    #[test]
    fn irregular_range_respects_gaps_and_absent_channels() {
        let mut activity = ride();
        activity
            .records
            .retain(|r| [0., 10., 13., 42., 53.].contains(&r.t));
        for r in &mut activity.records {
            r.speed = None;
            r.distance = None;
            r.lat = None;
            r.lon = None;
            r.altitude = None;
            r.heart_rate = None;
        }
        assert_eq!(
            trim_to_fit(&activity, 14., 41.),
            Err(RepairError::EmptyRange)
        );
        let preview = trim_preview(&activity, 5.1, 42.7);
        assert_eq!(preview.sample_range, Some((10., 42.)));
        assert_eq!(preview.kept_duration_s, 32.);
        assert_eq!(preview.kept_distance_m, None);
        let bytes = trim_to_fit(&activity, 5.1, 42.7).unwrap();
        let copy = crate::parse_activity("indoor.fit".into(), &bytes).unwrap();
        assert!(copy.parse_warning.is_none());
        assert_eq!(
            copy.records.iter().map(|r| r.t).collect::<Vec<_>>(),
            [0., 3., 32.]
        );
        for r in &copy.records {
            assert_eq!(
                (r.distance, r.speed, r.altitude, r.heart_rate),
                (None, None, None, None)
            );
        }
        let json: serde_json::Value =
            serde_json::from_str(&crate::export_json(&copy).unwrap()).unwrap();
        for field in [
            "distance_m",
            "moving_time_s",
            "ascent_m",
            "avg_heart_rate_bpm",
        ] {
            assert!(json["summary"][field].is_null(), "{field}");
        }
        let session = copy.session.unwrap();
        assert_eq!((session.total_distance, session.total_ascent), (None, None));
    }

    #[test]
    fn sessions_are_clipped_with_original_sports_and_no_synthetic_laps() {
        let mut activity = ride();
        activity.sessions = vec![
            Session {
                sport: Some("running".into()),
                sub_sport: Some("trail".into()),
                record_start: 0,
                record_end: 60,
                ..Session::default()
            },
            Session {
                sport: Some("cycling".into()),
                sub_sport: Some("road".into()),
                record_start: 60,
                record_end: 120,
                ..Session::default()
            },
        ];
        for (i, r) in activity.records.iter_mut().enumerate() {
            r.distance = Some((i % 60) as f64);
        }
        let preview = trim_preview(&activity, 40., 80.);
        assert_eq!(preview.kept_sessions, 2);
        assert_eq!(preview.kept_distance_m, Some(39.));
        assert!(!preview.dropped_content.contains(&DROPPED_SESSIONS.into()));
        let bytes = trim_to_fit(&activity, 40., 80.).unwrap();
        let copy = crate::parse_activity("both.fit".into(), &bytes).unwrap();
        assert_eq!(copy.sessions.len(), 2);
        assert_eq!(
            (copy.sessions[0].record_start, copy.sessions[0].record_end),
            (0, 20)
        );
        assert_eq!(
            (copy.sessions[1].record_start, copy.sessions[1].record_end),
            (20, 41)
        );
        assert_eq!(copy.sessions[1].sub_sport.as_deref(), Some("road"));
        assert_eq!(copy.sessions[1].total_distance, Some(20.));
        assert_eq!(
            copy.records.last().unwrap().distance,
            preview.kept_distance_m
        );
        let run = trim_to_fit(&activity, 20., 30.).unwrap();
        let run = crate::parse_activity("run.fit".into(), &run).unwrap();
        assert_eq!(run.sport, Sport::Running);
        assert_eq!(run.sessions[0].sub_sport.as_deref(), Some("trail"));
        assert_eq!(run.sessions.len(), 1);
        assert!(run.laps.is_empty());
    }

    #[test]
    fn enhanced_channels_and_missing_samples_round_trip_without_clamping() {
        let mut activity = ride();
        activity.records[10].speed = Some(67.123);
        activity.records[10].altitude = Some(12800.6);
        activity.records[11].speed = None;
        activity.records[11].altitude = None;
        activity.records[11].distance = None;
        let bytes = trim_to_fit(&activity, 10., 13.).unwrap();
        let copy = crate::parse_activity("enhanced.fit".into(), &bytes).unwrap();
        assert_eq!(copy.records[0].speed, Some(67.123));
        assert_eq!(copy.records[0].altitude, Some(12800.6));
        assert_eq!(copy.records[1].speed, None);
        assert_eq!(copy.records[1].altitude, None);
        assert_eq!(copy.records[1].distance, None);
    }

    #[test]
    fn derived_values_are_not_promoted_to_native_fit_fields() {
        let mut activity = ride();
        activity.speed_derived_from_distance = true;
        activity.distance_derived_from_gps = true;
        let bytes = trim_to_fit(&activity, 10., 40.).unwrap();
        let copy = crate::parse_activity("gps.fit".into(), &bytes).unwrap();
        assert!(copy.distance_derived_from_gps);
        assert!(copy.speed_derived_from_distance);
        assert!(copy.records.last().unwrap().distance.unwrap() > 0.);
    }

    #[test]
    fn trimming_rejects_invalid_ranges() {
        let activity = ride();
        for (a, b) in [(0., 0.), (f64::NAN, 1.), (0., f64::INFINITY)] {
            assert!(!trim_preview(&activity, a, b).valid);
            assert_eq!(
                trim_to_fit(&activity, a, b),
                Err(RepairError::InvertedRange)
            );
        }

        assert_eq!(
            trim_to_fit(&activity, 900.0, 600.0).unwrap_err(),
            RepairError::InvertedRange
        );
        assert_eq!(
            trim_to_fit(&activity, 10_000.0, 20_000.0).unwrap_err(),
            RepairError::EmptyRange
        );
    }
}
