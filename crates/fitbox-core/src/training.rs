//! Workout structure review and interval templates.

use crate::{intervals::Interval, metrics::Athlete};

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkoutStep {
    pub name: String,
    pub duration_s: f64,
    pub target_power_low: Option<f64>,
    pub target_power_high: Option<f64>,
    pub target_hr_low: Option<f64>,
    pub target_hr_high: Option<f64>,
    pub cadence: Option<f64>,
    pub repeat: usize,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IntervalTemplate {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub steps: Vec<WorkoutStep>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkoutReview {
    pub template_id: String,
    pub total_intervals: usize,
    pub matched_intervals: usize,
    pub matched_duration_s: f64,
    /// Detector confidence, absent when there are no automatic intervals.
    pub average_confidence: Option<u8>,
    /// In the same order as the supplied intervals, including unmatched ones.
    pub evidence: Vec<WorkoutEvidence>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkoutEvidence {
    pub power_ratio: Option<f64>,
    pub hr_ratio: Option<f64>,
    pub step_index: Option<usize>,
    pub power_matched: bool,
    pub hr_matched: bool,
    /// The duration and intensity fit, but the step has no occurrence left
    /// in the remaining plan.
    pub outside_plan: bool,
}

pub fn builtin_templates() -> Vec<IntervalTemplate> {
    vec![
        IntervalTemplate {
            id: "threshold".to_string(),
            name: "Threshold repeats".to_string(),
            description: "Sustained threshold efforts separated by active recovery.".to_string(),
            steps: vec![
                WorkoutStep {
                    name: "Threshold".to_string(),
                    duration_s: 8.0 * 60.0,
                    target_power_low: Some(0.95),
                    target_power_high: Some(1.05),
                    target_hr_low: Some(0.88),
                    target_hr_high: Some(0.94),
                    cadence: Some(90.0),
                    repeat: 3,
                },
                WorkoutStep {
                    name: "Recovery".to_string(),
                    duration_s: 3.0 * 60.0,
                    target_power_low: Some(0.50),
                    target_power_high: Some(0.65),
                    target_hr_low: Some(0.60),
                    target_hr_high: Some(0.75),
                    cadence: Some(90.0),
                    repeat: 2,
                },
            ],
        },
        IntervalTemplate {
            id: "vo2max".to_string(),
            name: "VO2max short intervals".to_string(),
            description: "Short, high-intensity repeats above threshold.".to_string(),
            steps: vec![WorkoutStep {
                name: "VO2max".to_string(),
                duration_s: 3.0 * 60.0,
                target_power_low: Some(1.10),
                target_power_high: Some(1.20),
                target_hr_low: Some(0.92),
                target_hr_high: Some(0.98),
                cadence: Some(95.0),
                repeat: 6,
            }],
        },
        IntervalTemplate {
            id: "tempo".to_string(),
            name: "Tempo block".to_string(),
            description: "A long aerobic block under threshold.".to_string(),
            steps: vec![WorkoutStep {
                name: "Tempo".to_string(),
                duration_s: 20.0 * 60.0,
                target_power_low: Some(0.78),
                target_power_high: Some(0.90),
                target_hr_low: Some(0.75),
                target_hr_high: Some(0.85),
                cadence: Some(88.0),
                repeat: 1,
            }],
        },
    ]
}

pub fn template_by_id(id: &str) -> Option<IntervalTemplate> {
    builtin_templates()
        .into_iter()
        .find(|template| template.id == id)
}

/// Match chronological intervals using absolute watts/bpm and the athlete's
/// thresholds. Repeats are interleaved (work, recovery, work, ...). A missing
/// step may be skipped, but a later interval cannot claim an earlier slot.
pub fn review_workout(
    template: &IntervalTemplate,
    intervals: &[Interval],
    athlete: &Athlete,
) -> WorkoutReview {
    let mut review = WorkoutReview {
        template_id: template.id.clone(),
        total_intervals: intervals.len(),
        matched_intervals: 0,
        matched_duration_s: 0.,
        average_confidence: None,
        evidence: Vec::with_capacity(intervals.len()),
    };
    let mut confidence_sum = 0usize;
    let mut automatic = 0;
    let (mut round, mut next) = (0usize, 0usize);
    for interval in intervals {
        if interval.automatic {
            automatic += 1;
            confidence_sum += usize::from(interval.confidence.min(100));
        }
        let power_ratio = ratio(interval.avg_power, athlete.ftp);
        let hr_ratio = ratio(interval.avg_heart_rate, athlete.max_hr);
        let mut evidence = WorkoutEvidence {
            power_ratio,
            hr_ratio,
            step_index: None,
            power_matched: false,
            hr_matched: false,
            outside_plan: false,
        };
        // Try the rest of this round, then the next occurrence of earlier steps.
        // Later rounds have identical targets and cannot add any candidates.
        for i in (next..template.steps.len()).chain(0..next) {
            let step = &template.steps[i];
            if !step.duration_s.is_finite()
                || step.duration_s <= 0.
                || !(step.duration_s * 0.70..=step.duration_s * 1.35).contains(&interval.duration)
            {
                continue;
            }
            let power = in_target(power_ratio, step.target_power_low, step.target_power_high);
            let hr = in_target(hr_ratio, step.target_hr_low, step.target_hr_high);
            if !power && !hr {
                continue;
            }
            let occurrence = round + usize::from(i < next);
            if occurrence >= step.repeat {
                evidence.outside_plan = true;
                continue;
            }
            round = occurrence;
            next = i + 1;
            evidence.step_index = Some(i);
            evidence.power_matched = power;
            evidence.hr_matched = hr;
            evidence.outside_plan = false;
            review.matched_intervals += 1;
            review.matched_duration_s += interval.duration;
            break;
        }
        review.evidence.push(evidence);
    }
    review.average_confidence = confidence_sum.checked_div(automatic).map(|mean| mean as u8);
    review
}

fn ratio(value: Option<f64>, threshold: Option<f64>) -> Option<f64> {
    let ratio = value? / threshold.filter(|x| x.is_finite() && *x > 0.)?;
    ratio.is_finite().then_some(ratio)
}

fn in_target(value: Option<f64>, low: Option<f64>, high: Option<f64>) -> bool {
    matches!((value,low,high),(Some(v),Some(lo),Some(hi)) if (lo..=hi).contains(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interval(duration: f64, power: f64) -> Interval {
        Interval {
            id: 1,
            label: "test".to_string(),
            record_start: 0,
            record_end: 1,
            start_t: 0.0,
            end_t: duration,
            duration,
            distance: 1_000.0,
            avg_power: Some(power),
            normalized_power: Some(power),
            avg_heart_rate: None,
            avg_cadence: None,
            intensity_factor: None,
            confidence: 80,
            evidence: vec![],
            source: crate::intervals::IntervalSource::Power,
            automatic: true,
        }
    }

    #[test]
    fn builtin_templates_cover_primary_workout_structures() {
        let templates = builtin_templates();

        assert_eq!(templates.len(), 3);
        assert!(template_by_id("vo2max").is_some());
        assert!(template_by_id("unknown").is_none());
    }

    fn athlete() -> Athlete {
        use crate::metrics::ValueSource::User;
        Athlete {
            ftp: Some(250.),
            max_hr: Some(200.),
            ftp_source: User,
            max_hr_source: User,
            rest_hr: None,
        }
    }

    #[test]
    fn chart_selection_uses_elapsed_weights_and_excludes_time_past_the_last_record() {
        let mut a = crate::parse_activity(
            "range.fit".into(),
            &crate::synth::sample_file(Default::default()),
        )
        .unwrap();
        a.records.truncate(5);
        for (r, (t, p)) in
            a.records
                .iter_mut()
                .zip([(0., 900.), (1., 100.), (3., 200.), (9., 999.), (18., 999.)])
        {
            r.t = t;
            r.power = Some(p);
            r.heart_rate = None;
        }
        let interval = crate::intervals::selected_interval(&a.records, (0.5, 9.)).unwrap();
        assert_eq!(interval.duration, 8.);
        assert_eq!(interval.avg_power, Some(175.));
        assert_eq!(
            crate::intervals::interval_stats(&a.records, &interval).avg_power,
            interval.avg_power
        );
        assert_eq!(interval.avg_heart_rate, None);
        assert!(!interval.automatic);
        assert!(crate::intervals::selected_interval(&a.records, (3., 8.)).is_none());
        assert!(crate::intervals::selected_interval(&a.records, (9., 1.)).is_none());
    }

    #[test]
    fn review_uses_physical_units_and_identifies_the_matched_channel() {
        let template = template_by_id("threshold").unwrap();
        let mut hr = interval(180., 0.);
        hr.avg_power = None;
        hr.avg_heart_rate = Some(130.);
        let review = review_workout(
            &template,
            &[interval(480., 250.), hr, interval(480., 1.)],
            &athlete(),
        );
        assert_eq!(review.matched_intervals, 2);
        assert_eq!(review.matched_duration_s, 660.);
        assert_eq!(review.average_confidence, Some(80));
        assert_eq!(review.evidence[0].power_ratio, Some(1.));
        assert!(review.evidence[0].power_matched);
        assert_eq!(review.evidence[1].power_ratio, None);
        assert!(review.evidence[1].hr_matched);
        assert_eq!(review.evidence[1].step_index, Some(1));
        assert_eq!(review.evidence[2].step_index, None);
    }

    #[test]
    fn unavailable_targets_and_thresholds_cannot_create_matches() {
        let mut template = template_by_id("tempo").unwrap();
        template.steps[0].target_hr_low = None;
        let mut data = interval(1200., 200.);
        data.avg_heart_rate = Some(160.);
        data.automatic = false;
        for ftp in [None, Some(0.), Some(f64::NAN), Some(f64::INFINITY)] {
            let review = review_workout(
                &template,
                std::slice::from_ref(&data),
                &Athlete { ftp, ..athlete() },
            );
            assert_eq!(review.matched_intervals, 0);
            assert_eq!(review.evidence[0].power_ratio, None);
            assert_eq!(review.average_confidence, None);
        }
        assert_eq!(
            review_workout(&template, &[interval(60., 200.)], &athlete()).matched_intervals,
            0
        );
    }

    #[test]
    fn order_and_repeat_limits_are_respected_when_recoveries_are_missing() {
        let template = template_by_id("threshold").unwrap();
        let mut data = vec![interval(480., 245.); 4];
        data.push(interval(180., 150.));
        let review = review_workout(&template, &data, &athlete());
        assert_eq!(review.matched_intervals, 3);
        assert_eq!(review.matched_duration_s, 1440.);
        assert!(review.evidence[4].step_index.is_none());
        assert!(review.evidence[3].outside_plan);
        assert!(review.evidence[4].outside_plan);
    }
}
