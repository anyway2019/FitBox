//! Also accepts a platform-separated list of local FIT files via
//! FITBOX_REPLAY_FILES. Print only aggregate sample and session counts.
use fitbox_core::{
    builtin_templates,
    intervals::{detect_intervals_in_records, selected_interval},
    metrics::{self, Athlete},
    review_workout, Activity, Formula, Record, Session,
};

fn mean(records: &[Record], channel: fn(&Record) -> Option<f64>) -> Option<f64> {
    let mut total = 0.;
    let mut elapsed = 0.;
    for pair in records.windows(2) {
        if let Some(v) = channel(&pair[0]) {
            let dt = (pair[1].timestamp - pair[0].timestamp)
                .num_seconds()
                .clamp(0, 10) as f64;
            total += dt * v;
            elapsed += dt;
        }
    }
    (elapsed > 0.).then(|| total / elapsed)
}

fn replay(a: &Activity) {
    let kmh = "kmh[km/h]=speed*3.6"
        .parse::<Formula>()
        .unwrap()
        .evaluate(a);
    assert_eq!(kmh.len(), a.records.len());
    for (record, value) in a.records.iter().zip(&kmh) {
        assert_eq!(*value, record.speed.map(|v| v * 3.6));
    }
    let grade = "slope[%]=grade(30m)"
        .parse::<Formula>()
        .unwrap()
        .evaluate(a);
    let athlete = Athlete::from_activity(a);
    let mut ranges = vec![(0, a.records.len())];
    if a.sessions.len() > 1 {
        ranges = a
            .sessions
            .iter()
            .map(|s| (s.record_start, s.record_end))
            .collect();
    }
    let mut reviewed = 0;
    for (start, end) in ranges {
        let r = &a.records[start..end];
        assert_eq!(grade[start..end], metrics::grade_series(r, 30.));
        if r.len() < 2 || r[0].t >= r[r.len() - 1].t {
            continue;
        }
        let manual = selected_interval(r, (r[0].t, r[r.len() - 1].t)).unwrap();
        assert_eq!(manual.avg_power, mean(r, |s| s.power));
        assert_eq!(manual.avg_heart_rate, mean(r, |s| s.heart_rate));
        let detected = detect_intervals_in_records(r, athlete.ftp, athlete.max_hr);
        assert!(detected
            .iter()
            .all(|i| i.start_t >= manual.start_t && i.end_t <= manual.end_t));
        for template in builtin_templates() {
            let review = review_workout(&template, &detected, &athlete);
            assert_eq!(review.evidence.len(), detected.len());
            let review = review_workout(&template, std::slice::from_ref(&manual), &athlete);
            assert_eq!(review.average_confidence, None);
            assert_eq!(
                review.evidence[0].power_ratio,
                manual.avg_power.zip(athlete.ftp).map(|(v, t)| v / t)
            );
            assert_eq!(
                review.evidence[0].hr_ratio,
                manual
                    .avg_heart_rate
                    .zip(athlete.max_hr)
                    .map(|(v, t)| v / t)
            );
        }
        reviewed += 1;
    }
    let irregular = a
        .records
        .windows(2)
        .filter(|p| p[1].t - p[0].t != 1.)
        .count();
    println!(
        "records={} non_1s={} sessions={} reviewed={} laps={} crc_warning={}",
        a.records.len(),
        irregular,
        a.sessions.len(),
        reviewed,
        a.laps.len(),
        a.parse_warning.is_some()
    );
    assert!(reviewed > 0);
}

#[test]
fn formula_and_workout_replay_per_session() {
    let bytes = fitbox_core::synth::sample_file(Default::default());
    let mut a = fitbox_core::parse_activity("test.fit".into(), &bytes).unwrap();
    a.records.retain(|r| r.t < 300. || r.t % 3. == 0.);
    a.records[304].power = None;
    a.records[305].heart_rate = None;
    a.sessions = vec![
        Session {
            record_end: 302,
            ..Default::default()
        },
        Session {
            record_start: 302,
            record_end: a.records.len(),
            ..Default::default()
        },
    ];
    replay(&a);
    if let Some(paths) = std::env::var_os("FITBOX_REPLAY_FILES") {
        for path in std::env::split_paths(&paths) {
            let bytes = std::fs::read(path).unwrap();
            replay(&fitbox_core::parse_activity("sample.fit".into(), &bytes).unwrap());
        }
    }
}
