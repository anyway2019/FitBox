//! Foundation tests for channels, developer fields, HRV, multi-session files,
//! and explainable interval detection.

use fitbox_core::channels::{ChannelRegistry, ChannelSource};
use fitbox_core::intervals::{self, IntervalEdit, IntervalSource};
use fitbox_core::metrics::Athlete;
use fitbox_core::synth::{
    self, distance, seconds, semicircles, speed, stringv, timestamp, u16_values, u16v, u32v, u8v,
    Base, DevFieldDef, FieldDef, SampleOptions, SampleSport, Writer,
};
use fitbox_core::{parse_activity, Activity};

const START_UNIX: i64 = 1_763_000_000;

fn sample_ride() -> Activity {
    let bytes = synth::sample_file(SampleOptions {
        sport: SampleSport::Ride,
        start_unix: START_UNIX,
    });
    parse_activity("sample-ride.fit".to_string(), &bytes).expect("sample ride")
}

fn sample_run() -> Activity {
    let bytes = synth::sample_file(SampleOptions {
        sport: SampleSport::Run,
        start_unix: START_UNIX,
    });
    parse_activity("sample-run.fit".to_string(), &bytes).expect("sample run")
}

#[test]
fn channel_registry_reports_coverage_without_filling_missing_channels() {
    let ride = sample_ride();
    let registry = ChannelRegistry::build(&ride);
    let power = registry.channel("power").expect("power channel");
    assert!(power.has_data());
    assert_eq!(power.sample_count, ride.records.len());
    assert_eq!(power.coverage, Some(1.0));
    assert_eq!(power.source, ChannelSource::Native);
    assert_eq!(power.unit, "W");
    assert!(registry
        .channel("grade")
        .is_some_and(|grade| grade.source == ChannelSource::Derived));
    assert!(
        registry.health.quality_score >= 80,
        "score was {}",
        registry.health.quality_score
    );

    let run = sample_run();
    let run_registry = ChannelRegistry::build(&run);
    let power = run_registry.channel("power").expect("power slot");
    assert!(!power.has_data());
    assert_eq!(power.sample_count, 0);
    assert_eq!(power.coverage, Some(0.0));
}

#[test]
fn parses_developer_field_with_application_and_units() {
    use synth::mesg::{DEVELOPER_DATA_ID, FIELD_DESCRIPTION, RECORD};
    let mut writer = Writer::new();

    writer.define(
        DEVELOPER_DATA_ID,
        &[
            FieldDef::new(2, Base::Enum),
            FieldDef::new(3, Base::Uint8),
            FieldDef::new(4, Base::Uint32),
        ],
    );
    writer.write(
        DEVELOPER_DATA_ID,
        &[u8v(1), u8v(0), u32v(3)], // Garmin, developer index 0, v3
    );

    writer.define(
        FIELD_DESCRIPTION,
        &[
            FieldDef::new(0, Base::Uint8),
            FieldDef::new(1, Base::Uint8),
            FieldDef::new(2, Base::Enum),
            FieldDef::sized(3, Base::String, 28),
            FieldDef::new(6, Base::Uint8),
            FieldDef::new(7, Base::Sint8),
            FieldDef::sized(8, Base::String, 12),
        ],
    );
    writer.write(
        FIELD_DESCRIPTION,
        &[
            u8v(0),
            u8v(0),
            u8v(132), // FIT base type uint16
            stringv("running_dynamics_balance", 28),
            u8v(1),
            synth::i8v(0),
            stringv("rpm", 12),
        ],
    );

    writer.define_with_developer(
        RECORD,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(3, Base::Uint8),
        ],
        &[DevFieldDef::new(0, 2, 0)],
    );
    writer.write_with_developer(RECORD, &[timestamp(START_UNIX), u8v(142)], &[u16v(300)]);

    let bytes = writer.finish();
    let activity = parse_activity("developer.fit".to_string(), &bytes).expect("developer file");
    assert_eq!(activity.records.len(), 1);
    assert_eq!(activity.developer_field_descriptions.len(), 1);
    let info = &activity.developer_field_descriptions[0];
    assert_eq!(info.name, "running_dynamics_balance");
    assert_eq!(info.units, "rpm");
    assert_eq!(info.developer_data_index, 0);
    assert!(info
        .application
        .as_deref()
        .is_some_and(|app| app.contains("Garmin")));
    assert_eq!(activity.records[0].developer_fields.len(), 1);
    assert_eq!(activity.records[0].developer_fields[0].value, 300.0);

    let registry = ChannelRegistry::build(&activity);
    let channel = registry
        .channel("dev:0:0:running_dynamics_balance")
        .expect("developer channel");
    assert_eq!(channel.source, ChannelSource::Developer);
    assert_eq!(channel.unit, "rpm");
    assert_eq!(channel.sample_count, 1);
    assert_eq!(channel.coverage, Some(1.0));
}

#[test]
fn keeps_same_named_developer_fields_distinct_by_identity() {
    use synth::mesg::{DEVELOPER_DATA_ID, FIELD_DESCRIPTION, RECORD};
    let mut writer = Writer::new();

    writer.define(
        DEVELOPER_DATA_ID,
        &[
            FieldDef::new(2, Base::Enum),
            FieldDef::new(3, Base::Uint8),
            FieldDef::new(4, Base::Uint32),
        ],
    );
    writer.write(DEVELOPER_DATA_ID, &[u8v(1), u8v(0), u32v(1)]);
    writer.write(DEVELOPER_DATA_ID, &[u8v(1), u8v(1), u32v(2)]);

    writer.define(
        FIELD_DESCRIPTION,
        &[
            FieldDef::new(0, Base::Uint8),
            FieldDef::new(1, Base::Uint8),
            FieldDef::new(2, Base::Enum),
            FieldDef::sized(3, Base::String, 28),
            FieldDef::new(6, Base::Uint8),
            FieldDef::new(7, Base::Sint8),
            FieldDef::sized(8, Base::String, 12),
        ],
    );
    writer.write(
        FIELD_DESCRIPTION,
        &[
            u8v(0),
            u8v(0),
            u8v(132),
            stringv("shared_metric", 28),
            u8v(1),
            synth::i8v(0),
            stringv("W", 12),
        ],
    );
    writer.write(
        FIELD_DESCRIPTION,
        &[
            u8v(1),
            u8v(1),
            u8v(132),
            stringv("shared_metric", 28),
            u8v(1),
            synth::i8v(0),
            stringv("bpm", 12),
        ],
    );

    writer.define_with_developer(
        RECORD,
        &[FieldDef::new(253, Base::Uint32)],
        &[DevFieldDef::new(0, 2, 0), DevFieldDef::new(1, 2, 1)],
    );
    writer.write_with_developer(RECORD, &[timestamp(START_UNIX)], &[u16v(205), u16v(142)]);

    let bytes = writer.finish();
    let activity = parse_activity("shared-name.fit".to_string(), &bytes).expect("shared-name file");
    assert_eq!(activity.developer_field_descriptions.len(), 2);
    assert_eq!(activity.records[0].developer_fields.len(), 2);
    let samples = &activity.records[0].developer_fields;
    assert_eq!(samples[0].developer_data_index, Some(0));
    assert_eq!(samples[0].field_definition_number, Some(0));
    assert_eq!(samples[0].value, 205.0);
    assert_eq!(samples[1].developer_data_index, Some(1));
    assert_eq!(samples[1].field_definition_number, Some(1));
    assert_eq!(samples[1].value, 142.0);

    let registry = ChannelRegistry::build(&activity);
    let first = registry
        .channel("dev:0:0:shared_metric")
        .expect("first developer channel");
    let second = registry
        .channel("dev:1:1:shared_metric")
        .expect("second developer channel");
    assert_eq!(first.unit, "W");
    assert_eq!(second.unit, "bpm");
    assert_eq!(first.developer_application.as_deref(), Some("Garmin · v1"));
    assert_eq!(second.developer_application.as_deref(), Some("Garmin · v2"));
}

#[test]
fn keeps_hrv_intervals_separate_and_computes_descriptive_summary() {
    use synth::mesg::{HRV, RECORD};
    let mut writer = Writer::new();
    writer.define(
        RECORD,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(3, Base::Uint8),
        ],
    );
    writer.write(RECORD, &[timestamp(START_UNIX), u8v(120)]);
    writer.define(HRV, &[FieldDef::sized(0, Base::Uint16, 8)]);
    writer.write(HRV, &[u16_values(&[0.80, 0.82, 0.79, 0.81], 1000.0)]);
    let bytes = writer.finish();
    let activity = parse_activity("hrv.fit".to_string(), &bytes).expect("hrv file");
    assert_eq!(activity.records.len(), 1);
    assert_eq!(activity.hrv_samples.len(), 1);
    assert_eq!(activity.hrv_samples[0].rr_intervals.len(), 4);
    let registry = ChannelRegistry::build(&activity);
    let hrv = registry.hrv.as_ref().expect("hrv summary");
    assert_eq!(hrv.rr_count, 4);
    assert!(hrv.mean_rr_ms.is_some_and(|v| (v - 805.0).abs() < 2.0));
    assert!(hrv.rmssd_ms.is_some_and(|v| v > 10.0));
    let channel = registry.channel("hrv:rr").expect("hrv channel");
    assert_eq!(channel.source, ChannelSource::Hrv);
    assert_eq!(channel.sample_count, 4);
    assert_eq!(channel.coverage, None);
}

#[test]
fn preserves_multiple_sessions_and_assigns_record_ranges() {
    use synth::mesg::{RECORD, SESSION};
    let mut writer = Writer::new();
    writer.define(
        RECORD,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(3, Base::Uint8),
        ],
    );
    for i in 0..6 {
        writer.write(RECORD, &[timestamp(START_UNIX + i), u8v(120 + i as u8)]);
    }
    writer.define(
        SESSION,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(2, Base::Uint32),
            FieldDef::new(5, Base::Enum),
            FieldDef::new(7, Base::Uint32),
            FieldDef::new(9, Base::Uint32),
        ],
    );
    writer.write(
        SESSION,
        &[
            timestamp(START_UNIX + 2),
            timestamp(START_UNIX),
            u8v(1), // running
            seconds(2.0),
            distance(1200.0),
        ],
    );
    writer.write(
        SESSION,
        &[
            timestamp(START_UNIX + 5),
            timestamp(START_UNIX + 3),
            u8v(2), // cycling
            seconds(2.0),
            distance(2500.0),
        ],
    );
    let bytes = writer.finish();
    let activity = parse_activity("multisport.fit".to_string(), &bytes).expect("multisport");
    assert_eq!(activity.sessions.len(), 2);
    assert_eq!(activity.sessions[0].record_start, 0);
    assert_eq!(activity.sessions[0].record_end, 3);
    assert_eq!(activity.sessions[0].sport.as_deref(), Some("running"));
    assert_eq!(activity.sessions[1].record_start, 3);
    assert_eq!(activity.sessions[1].record_end, 6);
    assert_eq!(activity.sessions[1].sport.as_deref(), Some("cycling"));
    assert!(activity.laps.iter().all(|lap| lap.session_index.is_some()));
    assert_eq!(activity.session.as_ref().map(|s| s.record_start), Some(3));
}

#[test]
fn detects_sustained_power_intervals_and_ignores_short_spikes() {
    let mut activity = sample_ride();
    for record in &mut activity.records {
        record.power = Some(150.0);
        if (100.0..=399.0).contains(&record.t) {
            record.power = Some(320.0);
        }
        if (1000.0..=1060.0).contains(&record.t) {
            record.power = Some(520.0);
        }
    }
    let detected = intervals::detect_power_intervals(&activity.records, 200.0);
    assert_eq!(detected.len(), 1, "detected {detected:#?}");
    let interval = &detected[0];
    assert!(interval.start_t <= 105.0, "start was {}", interval.start_t);
    assert!(interval.end_t >= 395.0, "end was {}", interval.end_t);
    assert!(interval.duration >= 285.0);
    assert!(interval.avg_power.is_some_and(|v| v > 250.0));
    assert_eq!(interval.source, IntervalSource::Power);
    assert!(
        interval.confidence >= 70,
        "confidence {}",
        interval.confidence
    );
    assert!(interval.evidence.contains(&"sustained_duration"));
    assert!(interval.automatic);
}

#[test]
fn run_without_power_does_not_fabricate_power_intervals() {
    let activity = sample_run();
    let athlete = Athlete::from_activity(&activity);
    let detected = intervals::detect_intervals(&activity, athlete.ftp, athlete.max_hr);
    assert!(detected
        .iter()
        .all(|interval| interval.source == IntervalSource::HeartRate));
    assert!(detected.iter().all(|interval| interval.avg_power.is_none()));
    assert!(intervals::detect_power_intervals(&activity.records, 250.0).is_empty());
}

#[test]
fn manual_interval_edits_are_explainable() {
    let mut activity = sample_ride();
    for record in &mut activity.records {
        record.power = Some(150.0);
        if (100.0..=399.0).contains(&record.t) {
            record.power = Some(320.0);
        }
    }
    let mut detected = intervals::detect_power_intervals(&activity.records, 200.0);
    assert!(!detected.is_empty());
    intervals::apply_edits(
        &activity.records,
        &mut detected,
        &[
            IntervalEdit::Rename {
                index: 0,
                label: "Threshold reps".to_string(),
            },
            IntervalEdit::SetRange {
                index: 0,
                start_t: 120.0,
                end_t: 380.0,
            },
        ],
    );
    assert_eq!(detected[0].label, "Threshold reps");
    assert_eq!(detected[0].source, IntervalSource::Manual);
    assert!(!detected[0].automatic);
    assert!((detected[0].start_t - 120.0).abs() < 1.0);
    assert!((detected[0].end_t - 380.0).abs() < 1.0);
    assert_eq!(detected[0].confidence, 100);
    intervals::apply_edits(
        &activity.records,
        &mut detected,
        &[IntervalEdit::Remove { index: 0 }],
    );
    assert!(detected.is_empty());
}

#[test]
fn synthetic_file_still_exposes_geographic_track_after_foundation_changes() {
    let mut writer = Writer::new();
    writer.define(
        synth::mesg::RECORD,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(0, Base::Sint32),
            FieldDef::new(1, Base::Sint32),
            FieldDef::new(6, Base::Uint16),
        ],
    );
    writer.write(
        synth::mesg::RECORD,
        &[
            timestamp(START_UNIX),
            semicircles(31.2304),
            semicircles(121.4737),
            speed(5.5),
        ],
    );
    writer.write(
        synth::mesg::RECORD,
        &[
            timestamp(START_UNIX + 1),
            semicircles(31.2305),
            semicircles(121.4740),
            speed(5.8),
        ],
    );
    let bytes = writer.finish();
    let activity = parse_activity("track.fit".to_string(), &bytes).expect("track file");
    assert!(activity.has_gps());
    assert!(activity
        .records
        .iter()
        .all(|record| record.distance.is_some()));
    assert!(activity.distance_derived_from_gps);
    assert!(!activity.speed_derived_from_distance);
}

#[test]
fn parses_event_lap_and_sub_sport_as_profile_semantics() {
    use synth::mesg::{EVENT, LAP, RECORD, SESSION};
    let mut writer = Writer::new();
    writer.define(
        RECORD,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(3, Base::Uint8),
        ],
    );
    for i in 0..5u64 {
        writer.write(RECORD, &[timestamp(START_UNIX + i as i64), u8v(140)]);
    }
    writer.define(
        EVENT,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(0, Base::Enum),
            FieldDef::new(1, Base::Enum),
            FieldDef::new(4, Base::Uint8),
        ],
    );
    writer.write(EVENT, &[timestamp(START_UNIX), u8v(0), u8v(0), u8v(0)]);
    writer.write(EVENT, &[timestamp(START_UNIX + 2), u8v(9), u8v(3), u8v(0)]);
    writer.write(EVENT, &[timestamp(START_UNIX + 4), u8v(0), u8v(1), u8v(0)]);
    writer.define(
        LAP,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(2, Base::Uint32),
            FieldDef::new(7, Base::Uint32),
            FieldDef::new(24, Base::Enum),
            FieldDef::new(25, Base::Enum),
            FieldDef::new(39, Base::Enum),
        ],
    );
    writer.write(
        LAP,
        &[
            timestamp(START_UNIX + 2),
            timestamp(START_UNIX),
            seconds(2.0),
            u8v(2), // distance trigger
            u8v(1), // running
            u8v(3), // trail
        ],
    );
    writer.write(
        LAP,
        &[
            timestamp(START_UNIX + 4),
            timestamp(START_UNIX + 3),
            seconds(1.0),
            u8v(0), // manual trigger
            u8v(1),
            u8v(3),
        ],
    );
    writer.define(
        SESSION,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(2, Base::Uint32),
            FieldDef::new(5, Base::Enum),
            FieldDef::new(6, Base::Enum),
            FieldDef::new(7, Base::Uint32),
        ],
    );
    writer.write(
        SESSION,
        &[
            timestamp(START_UNIX + 4),
            timestamp(START_UNIX),
            u8v(1),
            u8v(3), // trail
            seconds(4.0),
        ],
    );

    let bytes = writer.finish();
    let activity = parse_activity("semantics.fit".to_string(), &bytes).expect("semantics");
    assert_eq!(activity.sessions.len(), 1);
    assert_eq!(activity.sessions[0].sport.as_deref(), Some("running"));
    assert_eq!(activity.sessions[0].sub_sport.as_deref(), Some("trail"));
    assert_eq!(activity.events.len(), 3);
    assert_eq!(activity.events[0].category, "timer");
    assert_eq!(activity.events[0].kind, "start");
    assert_eq!(activity.events[1].category, "lap");
    assert_eq!(activity.events[1].kind, "marker");
    assert_eq!(activity.events[2].category, "timer");
    assert_eq!(activity.events[2].kind, "stop");
    assert_eq!(activity.events[1].t, Some(2.0));
    assert_eq!(activity.laps.len(), 2);
    assert_eq!(activity.laps[0].trigger.as_deref(), Some("distance"));
    assert_eq!(activity.laps[1].trigger.as_deref(), Some("manual"));
    assert_eq!(activity.laps[0].session_index, Some(0));
    assert_eq!(activity.laps[1].session_index, Some(0));
}
