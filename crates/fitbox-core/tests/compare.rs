use fitbox_core::compare::{
    align_channel, compare_metrics, largest_divergence, AlignedComparison, AlignedPoint, Alignment,
    CompareChannel,
};
use fitbox_core::metrics::summarize_records;
use fitbox_core::synth::{self, SampleOptions, SampleSport};
use fitbox_core::{parse_activity, Activity};

const START_UNIX: i64 = 1_763_100_000;

fn ride(sport: SampleSport) -> Activity {
    let bytes = synth::sample_file(SampleOptions {
        sport,
        start_unix: START_UNIX,
    });
    parse_activity("compare.fit".to_string(), &bytes).expect("sample ride")
}

#[test]
fn time_alignment_normalises_timelines_and_preserves_gaps() {
    let mut a = ride(SampleSport::Ride);
    let mut b = ride(SampleSport::Ride);
    a.records.truncate(4);
    b.records.truncate(4);
    for (index, record) in a.records.iter_mut().enumerate() {
        record.t = index as f64;
        record.power = if index == 2 {
            None
        } else {
            Some(index as f64 * 100.0 + 100.0)
        };
    }
    for (index, record) in b.records.iter_mut().enumerate() {
        record.t = index as f64;
        record.power = Some(index as f64 * 100.0 + 200.0);
    }

    let aligned = align_channel(
        &a.records,
        &b.records,
        CompareChannel::Power,
        Alignment::ElapsedTime,
        4,
    );
    assert_eq!(aligned.points.len(), 5);
    assert_eq!(aligned.points[0].progress, 0.0);
    assert_eq!(aligned.points[4].progress, 1.0);
    assert_eq!(aligned.points[0].a, Some(100.0));
    assert_eq!(aligned.points[0].b, Some(200.0));
    assert_eq!(
        aligned.points[2].a, None,
        "missing channel value must stay missing"
    );
    assert_eq!(aligned.points[2].b, Some(400.0));
}

#[test]
fn distance_alignment_requires_recorded_distance() {
    let a = ride(SampleSport::Ride);
    let mut b = ride(SampleSport::Ride);
    for record in &mut b.records {
        record.distance = None;
    }
    let empty = align_channel(
        &a.records,
        &b.records,
        CompareChannel::Speed,
        Alignment::Distance,
        40,
    );
    assert!(
        empty.points.is_empty(),
        "must not fabricate a distance axis"
    );

    let aligned = align_channel(
        &a.records,
        &a.records,
        CompareChannel::Speed,
        Alignment::Distance,
        40,
    );
    assert_eq!(aligned.points.len(), 41);
    assert!(aligned.points.first().is_some_and(|p| p.progress == 0.0));
    assert!(aligned.points.last().is_some_and(|p| p.progress == 1.0));
    assert!(aligned.has_overlap());
}

#[test]
fn metric_deltas_show_absolute_and_percent_difference() {
    let a = ride(SampleSport::Ride);
    let b = ride(SampleSport::Ride);
    let summary_a = summarize_records(&a.records);
    let mut records_b = b.records.clone();
    for record in &mut records_b {
        if let Some(power) = &mut record.power {
            *power += 20.0;
        }
    }
    let summary_b = summarize_records(&records_b);
    let metrics = compare_metrics(&summary_a, &summary_b);
    let power = metrics
        .iter()
        .find(|metric| metric.key == "avg_power")
        .expect("avg power metric");
    assert!(power.a.is_some() && power.b.is_some());
    assert!((power.delta.unwrap() + 20.0).abs() < 1e-6);
    assert!(power.percent.is_some_and(|value| value < 0.0));
}

#[test]
fn largest_divergence_locates_the_most_different_window() {
    let points = (0..=40)
        .map(|index| {
            let progress = index as f64 / 40.0;
            let difference = if (25..=31).contains(&index) {
                80.0
            } else {
                5.0
            };
            AlignedPoint {
                progress,
                a: Some(100.0),
                b: Some(100.0 - difference),
            }
        })
        .collect();
    let comparison = AlignedComparison {
        channel: CompareChannel::Power,
        alignment: Alignment::ElapsedTime,
        points,
    };
    let divergence = largest_divergence(&comparison).expect("divergence window");
    assert!(
        divergence.start_progress >= 0.5,
        "start {}",
        divergence.start_progress
    );
    assert!(
        divergence.end_progress <= 0.9,
        "end {}",
        divergence.end_progress
    );
    assert!(divergence.mean_difference > 0.5);
}
