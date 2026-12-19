//! Workout structure review and interval templates.

use crate::intervals::Interval;

#[derive(Debug, Clone, PartialEq)]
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

#[derive(Debug, Clone, PartialEq)]
pub struct IntervalTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub steps: Vec<WorkoutStep>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkoutReview {
    pub template_id: String,
    pub total_intervals: usize,
    pub matched_intervals: usize,
    pub matched_duration_s: f64,
    pub average_confidence: u8,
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

pub fn review_workout(template: &IntervalTemplate, intervals: &[Interval]) -> WorkoutReview {
    let mut matched_intervals = 0usize;
    let mut matched_duration_s = 0.0;
    let mut confidence_sum = 0u32;
    for interval in intervals {
        confidence_sum += interval.confidence as u32;
        if matches_any_step(template, interval) {
            matched_intervals += 1;
            matched_duration_s += interval.duration.max(0.0);
        }
    }
    WorkoutReview {
        template_id: template.id.clone(),
        total_intervals: intervals.len(),
        matched_intervals,
        matched_duration_s,
        average_confidence: if intervals.is_empty() {
            0
        } else {
            (confidence_sum / intervals.len() as u32).min(100) as u8
        },
    }
}

fn matches_any_step(template: &IntervalTemplate, interval: &Interval) -> bool {
    template
        .steps
        .iter()
        .any(|step| matches_step(step, interval))
}

fn matches_step(step: &WorkoutStep, interval: &Interval) -> bool {
    let duration_ok =
        interval.duration >= step.duration_s * 0.70 && interval.duration <= step.duration_s * 1.35;
    let power_ok = match (step.target_power_low, step.target_power_high) {
        (Some(low), Some(high)) => interval
            .avg_power
            .is_some_and(|value| value >= low && value <= high),
        _ => true,
    };
    let hr_ok = match (step.target_hr_low, step.target_hr_high) {
        (Some(low), Some(high)) => interval
            .avg_heart_rate
            .is_some_and(|value| value >= low && value <= high),
        _ => true,
    };
    duration_ok && (power_ok || hr_ok)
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

    #[test]
    fn review_matches_threshold_interval() {
        let template = template_by_id("threshold").expect("template");
        let intervals = vec![interval(8.0 * 60.0, 1.0)];

        let review = review_workout(&template, &intervals);

        assert_eq!(review.matched_intervals, 1);
        assert_eq!(review.matched_duration_s, 480.0);
        assert_eq!(review.average_confidence, 80);
    }
}
