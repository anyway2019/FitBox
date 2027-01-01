//! Weekly training-load trends over the local activity library.
//!
//! The first long-term slice intentionally stays small: it buckets lightweight
//! library metadata into Monday-based weeks so the project panel can show how
//! recent training volume and power peaks changed without loading raw records.

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate};

use crate::library::{add_observation, LibraryEntry};

/// One Monday-to-Sunday bucket of local activities.
#[derive(Debug, Clone, PartialEq)]
pub struct WeeklyTrend {
    pub week_start: NaiveDate,
    pub week_end: NaiveDate,
    pub activity_count: usize,
    pub distance_m: Option<f64>,
    pub moving_time_s: Option<f64>,
    pub ascent_m: Option<f64>,
    pub calories: Option<f64>,
    pub tss: Option<f64>,
    pub avg_power: Option<f64>,
    pub max_power: Option<f64>,
}

impl WeeklyTrend {
    pub fn short_label(&self) -> String {
        format!(
            "{} - {}",
            self.week_start.format("%m-%d"),
            self.week_end.format("%m-%d")
        )
    }
}

#[derive(Default)]
struct WeeklyAccumulator {
    activity_count: usize,
    distance_m: Option<f64>,
    moving_time_s: Option<f64>,
    ascent_m: Option<f64>,
    calories: f64,
    calories_present: bool,
    tss: f64,
    tss_present: bool,
    avg_power_weighted: f64,
    avg_power_weight: f64,
    max_power: Option<f64>,
}

impl WeeklyAccumulator {
    fn add(&mut self, entry: &LibraryEntry) {
        self.activity_count += 1;
        add_observation(&mut self.distance_m, entry.distance_m);
        add_observation(&mut self.moving_time_s, entry.moving_time_s);
        add_observation(&mut self.ascent_m, entry.ascent_m);
        if let Some(calories) = entry.calories.filter(|value| value.is_finite()) {
            self.calories += calories;
            self.calories_present = true;
        }
        if let Some(tss) = entry.tss.filter(|value| value.is_finite()) {
            self.tss += tss;
            self.tss_present = true;
        }
        if let Some((avg_power, weight)) = entry
            .avg_power
            .filter(|value| value.is_finite())
            .zip(entry.moving_time_s.filter(|s| *s > 0. && s.is_finite()))
        {
            self.avg_power_weighted += avg_power * weight;
            self.avg_power_weight += weight;
        }
        if let Some(max_power) = entry.max_power.filter(|value| value.is_finite()) {
            self.max_power = Some(
                self.max_power
                    .map_or(max_power, |current| current.max(max_power)),
            );
        }
    }

    fn finish(self, week_start: NaiveDate) -> WeeklyTrend {
        let week_end = week_start + Duration::days(6);
        WeeklyTrend {
            week_start,
            week_end,
            activity_count: self.activity_count,
            distance_m: self.distance_m,
            moving_time_s: self.moving_time_s,
            ascent_m: self.ascent_m,
            calories: self.calories_present.then_some(self.calories),
            tss: self.tss_present.then_some(self.tss),
            avg_power: (self.avg_power_weight > 0.0)
                .then_some(self.avg_power_weighted / self.avg_power_weight),
            max_power: self.max_power,
        }
    }
}

pub fn weekly_trends(entries: &[LibraryEntry], limit: usize) -> Vec<WeeklyTrend> {
    let mut buckets: BTreeMap<NaiveDate, WeeklyAccumulator> = BTreeMap::new();
    for entry in entries {
        let Some(start_time) = entry.start_time.as_deref() else {
            continue;
        };
        let Ok(start_time) = DateTime::parse_from_rfc3339(start_time) else {
            continue;
        };
        let date = start_time.date_naive();
        let week_start = monday_of(date);
        buckets.entry(week_start).or_default().add(entry);
    }

    let mut trends: Vec<WeeklyTrend> = buckets
        .into_iter()
        .map(|(week_start, bucket)| bucket.finish(week_start))
        .collect();
    trends.sort_by(|a, b| b.week_start.cmp(&a.week_start));
    trends.truncate(limit.max(1));
    trends
}

fn monday_of(date: NaiveDate) -> NaiveDate {
    date - Duration::days(date.weekday().num_days_from_monday() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        day: &str,
        distance_m: f64,
        moving_time_s: f64,
        max_power: Option<f64>,
    ) -> LibraryEntry {
        LibraryEntry {
            path: format!("{day}.fit"),
            file_name: format!("{day}.fit"),
            sport: "骑行".to_string(),
            start_time: Some(format!("{day}T08:00:00+08:00")),
            device_name: Some("Edge".to_string()),
            distance_m: Some(distance_m),
            moving_time_s: Some(moving_time_s),
            ascent_m: Some(100.0),
            avg_power: Some(180.0),
            max_power,
            normalized_power: Some(190.0),
            tss: Some(50.0),
            calories: Some(500.0),
            route_signature: Some("test-route".to_string()),
            equipment_name: Some("Edge".to_string()),
        }
    }

    #[test]
    fn buckets_activities_by_monday_week_and_keeps_power_peak() {
        let entries = vec![
            entry("2026-12-14", 20_000.0, 3_600.0, Some(640.0)),
            entry("2026-12-16", 30_000.0, 5_400.0, Some(720.0)),
            entry("2026-12-21", 10_000.0, 1_800.0, Some(500.0)),
        ];

        let trends = weekly_trends(&entries, 4);

        assert_eq!(trends.len(), 2);
        assert_eq!(trends[0].week_start.to_string(), "2026-12-21");
        assert_eq!(trends[0].activity_count, 1);
        assert_eq!(trends[1].week_start.to_string(), "2026-12-14");
        assert_eq!(trends[1].activity_count, 2);
        assert_eq!(trends[1].distance_m, Some(50_000.0));
        assert_eq!(trends[1].moving_time_s, Some(9_000.0));
        assert_eq!(trends[1].max_power, Some(720.0));
    }

    #[test]
    fn skips_entries_without_usable_start_time() {
        let entries = vec![
            entry("2026-12-14", 20_000.0, 3_600.0, Some(640.0)),
            LibraryEntry {
                start_time: Some("not-a-date".to_string()),
                ..entry("ignored", 0.0, 0.0, None)
            },
        ];

        let trends = weekly_trends(&entries, 4);

        assert_eq!(trends.len(), 1);
        assert_eq!(trends[0].activity_count, 1);
    }
}
