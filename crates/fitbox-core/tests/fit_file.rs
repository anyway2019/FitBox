//! End-to-end checks against synthetic FIT files.
//!
//! The files are built byte by byte with the crate's own writer, so the tests
//! state exactly what the parser must recover, including profile scale and
//! offset handling.

use fitbox_core::geo;
use fitbox_core::metrics::{self, Athlete, ValueSource};
use fitbox_core::model::Sport;
use fitbox_core::series;
use fitbox_core::synth::{
    self, altitude, distance, i8v, sample_file, sample_file_without_laps, seconds, speed,
    timestamp, u16v, u8v, Base, FieldDef, SampleOptions, SampleSport, Writer,
};
use fitbox_core::{parse_activity, Activity};

const RECORD: u16 = synth::mesg::RECORD;
const SESSION: u16 = synth::mesg::SESSION;
const LAP: u16 = synth::mesg::LAP;
const START_UNIX: i64 = 1_763_000_000;

/// Ten minutes of one-second samples with known channels.
fn sample_activity() -> Activity {
    let mut writer = Writer::new();
    writer.define(
        RECORD,
        &[
            FieldDef::new(253, Base::Uint32), // timestamp
            FieldDef::new(0, Base::Sint32),   // position_lat
            FieldDef::new(1, Base::Sint32),   // position_long
            FieldDef::new(2, Base::Uint16),   // altitude
            FieldDef::new(3, Base::Uint8),    // heart_rate
            FieldDef::new(4, Base::Uint8),    // cadence
            FieldDef::new(5, Base::Uint32),   // distance
            FieldDef::new(6, Base::Uint16),   // speed
            FieldDef::new(7, Base::Uint16),   // power
            FieldDef::new(13, Base::Sint8),   // temperature
        ],
    );
    writer.define(
        LAP,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(2, Base::Uint32), // start_time
            FieldDef::new(7, Base::Uint32), // total_elapsed_time
            FieldDef::new(9, Base::Uint32), // total_distance
            FieldDef::new(24, Base::Enum),  // lap_trigger
            FieldDef::new(25, Base::Enum),  // sport
        ],
    );
    writer.define(
        SESSION,
        &[
            FieldDef::new(253, Base::Uint32),
            FieldDef::new(2, Base::Uint32),  // start_time
            FieldDef::new(5, Base::Enum),    // sport
            FieldDef::new(7, Base::Uint32),  // total_elapsed_time
            FieldDef::new(9, Base::Uint32),  // total_distance
            FieldDef::new(11, Base::Uint16), // total_calories
            FieldDef::new(22, Base::Uint16), // total_ascent
        ],
    );

    for i in 0..600i64 {
        let altitude_m = 100.0 + (i as f64 * 0.05).sin() * 10.0;
        writer.write(
            RECORD,
            &[
                timestamp(START_UNIX + i),
                synth::semicircles(31.2304 + i as f64 * 0.0001),
                synth::semicircles(121.4737 + i as f64 * 0.0001),
                altitude(altitude_m),
                u8v(120 + (i % 40) as u8),
                u8v(80 + (i % 10) as u8),
                distance(i as f64 * 5.0),
                speed(5.0),
                u16v(200),
                i8v(20),
            ],
        );
    }

    for lap in 0..2i64 {
        writer.write(
            LAP,
            &[
                timestamp(START_UNIX + lap * 300 + 299),
                timestamp(START_UNIX + lap * 300),
                seconds(299.0),
                distance(1495.0),
                u8v(1),
                u8v(1),
            ],
        );
    }

    writer.write(
        SESSION,
        &[
            timestamp(START_UNIX + 599),
            timestamp(START_UNIX),
            u8v(1), // running
            seconds(599.0),
            distance(2995.0),
            u16v(123),
            u16v(42),
        ],
    );

    let bytes = writer.finish();
    parse_activity("synthetic.fit".to_string(), &bytes).expect("synthetic file must parse")
}

#[test]
fn parses_records_with_profile_scaling() {
    let activity = sample_activity();
    assert_eq!(activity.records.len(), 600);
    assert!(activity.parse_warning.is_none());
    assert_eq!(activity.sport, Sport::Running);

    let first = &activity.records[0];
    assert_eq!(first.t, 0.0);
    assert!((first.altitude.expect("altitude") - 100.0).abs() < 0.2);
    assert!((first.speed.expect("speed") - 5.0).abs() < 1e-6);
    assert!((first.distance.expect("distance") - 0.0).abs() < 1e-6);
    assert_eq!(first.heart_rate, Some(120.0));
    assert_eq!(first.cadence, Some(80.0));
    assert_eq!(first.power, Some(200.0));
    assert_eq!(first.temperature, Some(20.0));
    assert!((first.lat.expect("lat") - 31.2304).abs() < 1e-5);
    assert!((first.lon.expect("lon") - 121.4737).abs() < 1e-5);

    let last = activity.records.last().expect("last record");
    assert_eq!(last.t, 599.0);
    assert!((last.distance.expect("distance") - 2995.0).abs() < 0.01);
    assert!((last.lat.expect("lat") - (31.2304 + 0.0599)).abs() < 1e-5);
}

#[test]
fn resolves_laps_and_session() {
    let activity = sample_activity();
    assert_eq!(activity.laps.len(), 2);

    let first = &activity.laps[0];
    assert_eq!(first.record_start, 0);
    assert_eq!(first.record_end, 300);
    assert_eq!(first.start_t, 0.0);
    assert_eq!(first.end_t, 299.0);
    assert!((first.stats.distance - 1495.0).abs() < 0.5);
    assert_eq!(first.stats.avg_power, Some(200.0));
    assert_eq!(first.stats.normalized_power, Some(200.0));
    assert!(first.trigger.is_some());

    let second = &activity.laps[1];
    assert_eq!(second.record_start, 300);
    assert_eq!(second.record_end, 600);

    let session = activity.session.expect("session");
    assert!((session.total_elapsed_time.expect("elapsed") - 599.0).abs() < 0.01);
    assert!((session.total_distance.expect("distance") - 2995.0).abs() < 0.01);
    assert_eq!(session.total_calories, Some(123.0));
    assert_eq!(session.total_ascent, Some(42.0));
}

#[test]
fn summary_and_training_load() {
    let activity = sample_activity();
    let athlete = Athlete::from_activity(&activity);
    // No threshold power in the file, and the ride is shorter than 20 minutes,
    // so FTP comes from the best 10-minute window at a steeper discount.
    assert_eq!(athlete.ftp_source, ValueSource::Estimated);
    let ftp = athlete.ftp.expect("ftp");
    assert!((ftp - 180.0).abs() < 1e-6, "ftp was {ftp}");

    let summary = metrics::summarize(&activity, &athlete);
    assert_eq!(summary.record_count, 600);
    assert!((summary.elapsed_time - 599.0).abs() < 1e-6);
    assert!((summary.moving_time - 599.0).abs() < 1e-6);
    assert!((summary.distance - 2995.0).abs() < 0.01);
    assert!((summary.avg_speed.expect("avg speed") - 5.0).abs() < 0.01);
    assert_eq!(summary.max_speed, Some(5.0));
    assert_eq!(summary.avg_power, Some(200.0));
    assert_eq!(summary.normalized_power, Some(200.0));
    assert_eq!(summary.calories, Some(123.0));
    // The session total wins over the record-derived value.
    assert_eq!(summary.ascent, 42.0);

    // Constant 200 W for 599 s against the estimated FTP.
    let intensity = summary.intensity_factor.expect("IF");
    assert!((intensity - 200.0 / ftp).abs() < 1e-9);
    let tss = summary.tss.expect("TSS");
    let expected = 599.0 * 200.0 * intensity / (ftp * 36.0);
    assert!((tss - expected).abs() < 1e-6);

    assert!(summary.max_altitude.expect("max alt") > 109.0);
    assert!(summary.min_altitude.expect("min alt") < 91.0);
}

#[test]
fn zones_and_best_efforts() {
    let activity = sample_activity();
    let athlete = Athlete::from_activity(&activity);
    let ftp = athlete.ftp.expect("ftp");
    let zones = metrics::power_zones(ftp);
    let seconds_in_zones = metrics::time_in_zones(&activity.records, |r| r.power, &zones);
    // 200 W against FTP 180 W is 1.11, which falls in the VO2max zone (1.05-1.20).
    assert!(
        (seconds_in_zones[4] - 599.0).abs() < 1e-6,
        "zone seconds were {seconds_in_zones:?}"
    );
    assert!(seconds_in_zones
        .iter()
        .enumerate()
        .all(|(i, s)| i == 4 || *s == 0.0));

    let hr_zones = metrics::heart_rate_zones(180.0);
    let hr_seconds = metrics::time_in_zones(&activity.records, |r| r.heart_rate, &hr_zones);
    let total: f64 = hr_seconds.iter().sum();
    assert!((total - 599.0).abs() < 1e-6);

    let curve = metrics::power_curve(&activity.records);
    // Only the windows up to 600 s fit inside a 600-sample file; the longer
    // ones are dropped.
    let expected = metrics::EFFORT_DURATIONS
        .iter()
        .filter(|&&d| d <= 600)
        .count();
    assert_eq!(curve.len(), expected);
    assert_eq!(curve.last().map(|e| e.seconds), Some(600));
    for effort in &curve {
        assert!((effort.value - 200.0).abs() < 1e-6, "constant power");
    }
}

#[test]
fn grade_and_series_helpers() {
    let activity = sample_activity();
    let grade = metrics::grade_series(&activity.records, 20.0);
    assert_eq!(grade.len(), activity.records.len());
    assert!(grade.iter().any(|g| g.is_some()));

    let speed_series = series::extract(&activity.records, |r| r.speed);
    assert_eq!(speed_series.len(), 600);
    let reduced = series::downsample(&speed_series, 100);
    assert!(reduced.len() <= 104);
    assert_eq!(reduced.first().map(|p| p.0), Some(0.0));
    assert_eq!(reduced.last().map(|p| p.0), Some(599.0));
    let (min, max) = series::value_range(&reduced).expect("range");
    assert!((min - 5.0).abs() < 1e-9 && (max - 5.0).abs() < 1e-9);

    let clipped = series::clip_range(&speed_series, 100.0, 200.0);
    assert!(clipped.first().map(|p| p.0).unwrap_or(0.0) <= 100.0);
    assert!(clipped.last().map(|p| p.0).unwrap_or(0.0) >= 200.0);
}

#[test]
fn derives_distance_and_speed_when_absent() {
    let mut activity = sample_activity();
    for record in &mut activity.records {
        record.distance = None;
        record.speed = None;
    }
    metrics::fill_distance_from_gps(&mut activity.records);
    metrics::fill_speed_from_distance(&mut activity.records);

    let last = activity.records.last().expect("last");
    let derived = last.distance.expect("derived distance");
    // 599 steps of 0.0001 degrees in both latitude and longitude near 31
    // degrees north: about 6.7 km north and 5.7 km east.
    assert!(
        derived > 8_000.0 && derived < 9_500.0,
        "distance was {derived}"
    );
    assert!(last.speed.expect("derived speed") > 8.0);
}

#[test]
fn rejects_non_fit_input() {
    let error = parse_activity("notes.txt".to_string(), b"this is not a fit file at all")
        .expect_err("must fail");
    assert!(matches!(error, fitbox_core::ParseError::Fit(_)));
}

#[test]
fn sample_ride_is_realistic() {
    let bytes = sample_file(SampleOptions {
        sport: SampleSport::Ride,
        start_unix: START_UNIX,
    });
    let activity = parse_activity("sample-ride.fit".to_string(), &bytes).expect("sample parses");
    assert_eq!(activity.sport, Sport::Cycling);
    assert_eq!(activity.records.len(), 3600);
    assert_eq!(activity.laps.len(), 12);
    assert!(activity.has_gps() && activity.has_power() && activity.has_heart_rate());

    let summary = metrics::summarize(&activity, &Athlete::from_activity(&activity));
    assert!(summary.distance > 25_000.0 && summary.distance < 45_000.0);
    assert!(summary.ascent > 100.0);
    let np = summary.normalized_power.expect("NP");
    assert!(np > 170.0 && np < 240.0, "NP was {np}");
}

#[test]
fn sample_without_laps_keeps_records_and_session() {
    let bytes = sample_file_without_laps(SampleOptions {
        sport: SampleSport::Run,
        start_unix: START_UNIX,
    });
    let activity = parse_activity("sample-no-laps.fit".to_string(), &bytes).expect("sample parses");
    assert_eq!(activity.records.len(), 2400);
    assert!(activity.laps.is_empty());
    assert!(activity.session.is_some());
}

#[test]
fn sample_run_has_no_power() {
    let bytes = sample_file(SampleOptions {
        sport: SampleSport::Run,
        start_unix: START_UNIX,
    });
    let activity = parse_activity("sample-run.fit".to_string(), &bytes).expect("sample parses");
    assert_eq!(activity.sport, Sport::Running);
    assert!(!activity.has_power());
    assert!(activity.has_heart_rate());
    let summary = metrics::summarize(&activity, &Athlete::from_activity(&activity));
    assert!(summary.distance > 7_000.0 && summary.distance < 10_000.0);
    assert!(summary.normalized_power.is_none());
}

#[test]
fn geometry_and_tiles() {
    assert!((geo::semicircles_to_degrees(2_147_483_648.0) - 180.0).abs() < 1e-9);
    let metres = geo::haversine(0.0, 0.0, 0.0, 1.0);
    assert!((metres - 111_195.0).abs() < 200.0);

    let (x, y) = geo::world_xy(0.0, 0.0, 2.0);
    assert!((x - 512.0).abs() < 1e-6);
    assert!((y - 512.0).abs() < 1e-6);
    let (lat, lon) = geo::lat_lon(x, y, 2);
    assert!(lat.abs() < 1e-6 && lon.abs() < 1e-6);
    assert_eq!(geo::tile_index(0.0, 0.0, 2), (2, 2));

    let bounds = geo::GeoBounds {
        min_lat: 31.2,
        max_lat: 31.3,
        min_lon: 121.4,
        max_lon: 121.5,
    };
    let zoom = geo::fit_zoom(&bounds, 600.0, 400.0, 17);
    assert!((10..=14).contains(&zoom), "zoom was {zoom}");
}
