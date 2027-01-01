//! Lightweight route analysis: climbs and repeated-route grouping.
//!
//! This is the first M0.4 slice for route context. It intentionally avoids
//! network routing and external maps: the local library can group repeated
//! activities by a coarse GPS occupancy signature without uploading files.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

use crate::geo::GeoBounds;
use crate::library::LibraryEntry;
use crate::model::Record;

/// One detected climb over the record timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct Climb {
    pub record_start: usize,
    pub record_end: usize,
    pub start_distance_m: f64,
    pub end_distance_m: f64,
    pub length_m: f64,
    pub gain_m: f64,
    pub avg_grade_percent: f64,
    pub max_grade_percent: f64,
    pub elapsed_time_s: f64,
    pub vam_m_per_h: f64,
}

impl Climb {
    pub fn difficulty_score(&self) -> f64 {
        self.length_m.sqrt() * self.avg_grade_percent.max(0.0)
    }
}

/// One group of library entries that share the same coarse route signature.
#[derive(Debug, Clone, PartialEq)]
pub struct RepeatedRoute {
    pub signature: String,
    pub entry_indices: Vec<usize>,
    pub activity_count: usize,
    pub total_distance_m: Option<f64>,
    pub fastest_moving_time_s: Option<f64>,
}

pub fn detect_climbs(records: &[Record], min_length_m: f64, min_gain_m: f64) -> Vec<Climb> {
    let min_length_m = min_length_m.max(50.0);
    let min_gain_m = min_gain_m.max(5.0);
    let mut climbs: Vec<Climb> = Vec::new();
    let mut start: Option<usize> = None;

    for (index, record) in records.iter().enumerate() {
        let (Some(distance), Some(altitude)) = (record.distance, record.altitude) else {
            continue;
        };
        let Some(start_index) = start else {
            start = Some(index);
            continue;
        };
        let start_record = &records[start_index];
        let (Some(start_distance), Some(start_altitude)) =
            (start_record.distance, start_record.altitude)
        else {
            start = Some(index);
            continue;
        };

        let length = distance - start_distance;
        let gain = altitude - start_altitude;
        if gain >= min_gain_m && length >= min_length_m {
            if let Some(last) = climbs.last_mut() {
                if last.record_start == start_index {
                    extend_climb(last, records, index);
                    continue;
                }
            }
            climbs.push(build_climb(records, start_index, index));
        } else if gain < -5.0 && length >= 150.0 {
            start = Some(index);
        }
    }

    climbs
        .into_iter()
        .filter(|climb| climb.gain_m >= min_gain_m && climb.length_m >= min_length_m)
        .collect()
}

fn build_climb(records: &[Record], start: usize, end: usize) -> Climb {
    let mut climb = Climb {
        record_start: start,
        record_end: end,
        start_distance_m: records[start].distance.unwrap_or(0.0),
        end_distance_m: records[end].distance.unwrap_or(0.0),
        length_m: 0.0,
        gain_m: 0.0,
        avg_grade_percent: 0.0,
        max_grade_percent: 0.0,
        elapsed_time_s: 0.0,
        vam_m_per_h: 0.0,
    };
    extend_climb(&mut climb, records, end);
    climb
}

fn extend_climb(climb: &mut Climb, records: &[Record], end: usize) {
    let start = climb.record_start;
    let (Some(start_distance), Some(start_altitude)) =
        (records[start].distance, records[start].altitude)
    else {
        return;
    };
    let (Some(end_distance), Some(end_altitude)) = (records[end].distance, records[end].altitude)
    else {
        return;
    };
    climb.record_end = end;
    climb.start_distance_m = start_distance;
    climb.end_distance_m = end_distance;
    climb.length_m = (end_distance - start_distance).max(0.0);
    climb.gain_m = (end_altitude - start_altitude).max(0.0);
    climb.avg_grade_percent = if climb.length_m > 0.0 {
        climb.gain_m / climb.length_m * 100.0
    } else {
        0.0
    };
    climb.elapsed_time_s = (records[end].t - records[start].t).max(0.0);
    climb.vam_m_per_h = if climb.elapsed_time_s > 0.0 {
        climb.gain_m / climb.elapsed_time_s * 3600.0
    } else {
        0.0
    };
    climb.max_grade_percent = max_positive_grade(records, start, end);
}

fn max_positive_grade(records: &[Record], start: usize, end: usize) -> f64 {
    let mut max_grade = 0.0;
    for pair in records[start..=end.min(records.len() - 1)].windows(2) {
        let (Some(d0), Some(a0)) = (pair[0].distance, pair[0].altitude) else {
            continue;
        };
        let (Some(d1), Some(a1)) = (pair[1].distance, pair[1].altitude) else {
            continue;
        };
        let length = d1 - d0;
        if length < 1.0 {
            continue;
        }
        let grade = (a1 - a0) / length * 100.0;
        if grade.is_finite() && grade > max_grade {
            max_grade = grade;
        }
    }
    max_grade
}

pub fn route_signature(records: &[Record]) -> Option<String> {
    let points: Vec<(f64, f64)> = records
        .iter()
        .filter_map(|record| record.lat.zip(record.lon))
        .filter(|(lat, lon)| lat.is_finite() && lon.is_finite())
        .collect();
    let bounds = GeoBounds::from_points(&points)?;
    if points.len() < 5 {
        return None;
    }
    let lat_span = (bounds.max_lat - bounds.min_lat).max(0.000001);
    let lon_span = (bounds.max_lon - bounds.min_lon).max(0.000001);
    let mut cells = BTreeSet::new();
    for (lat, lon) in points {
        let x = (((lon - bounds.min_lon) / lon_span) * 5.0)
            .floor()
            .clamp(0.0, 4.0) as u8;
        let y = (((lat - bounds.min_lat) / lat_span) * 5.0)
            .floor()
            .clamp(0.0, 4.0) as u8;
        cells.insert(format!("{x}:{y}"));
    }
    Some(cells.into_iter().collect::<Vec<_>>().join("|"))
}

pub fn repeated_routes(entries: &[LibraryEntry]) -> Vec<RepeatedRoute> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        if let Some(signature) = entry.route_signature.as_deref() {
            groups.entry(signature.to_string()).or_default().push(index);
        }
    }

    let mut routes: Vec<RepeatedRoute> = groups
        .into_iter()
        .filter(|(_, indices)| indices.len() >= 2)
        .map(|(signature, entry_indices)| {
            let mut total_distance_m = None;
            let mut fastest_moving_time_s: Option<f64> = None;
            for index in &entry_indices {
                let entry = &entries[*index];
                crate::library::add_observation(&mut total_distance_m, entry.distance_m);
                if let Some(time) = entry.moving_time_s.filter(|t| t.is_finite() && *t > 0.) {
                    fastest_moving_time_s =
                        Some(fastest_moving_time_s.map_or(time, |v| v.min(time)));
                }
            }
            RepeatedRoute {
                activity_count: entry_indices.len(),
                signature,
                entry_indices,
                total_distance_m,
                fastest_moving_time_s,
            }
        })
        .collect();
    routes.sort_by(|a, b| b.activity_count.cmp(&a.activity_count));
    routes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Record;

    fn record(t: f64, distance: f64, altitude: f64, lat: f64, lon: f64) -> Record {
        Record {
            t,
            distance: Some(distance),
            altitude: Some(altitude),
            lat: Some(lat),
            lon: Some(lon),
            timestamp: chrono::DateTime::from_timestamp(1_700_000_000 + t as i64, 0)
                .expect("timestamp"),
            speed: None,
            heart_rate: None,
            power: None,
            cadence: None,
            temperature: None,
            developer_fields: Vec::new(),
        }
    }

    #[test]
    fn detects_a_climb_with_grade_and_vam() {
        let records = vec![
            record(0.0, 0.0, 100.0, 31.0, 121.0),
            record(100.0, 250.0, 112.0, 31.001, 121.001),
            record(200.0, 500.0, 128.0, 31.002, 121.002),
            record(300.0, 750.0, 145.0, 31.003, 121.003),
            record(400.0, 1_000.0, 160.0, 31.004, 121.004),
        ];

        let climbs = detect_climbs(&records, 500.0, 30.0);

        assert_eq!(climbs.len(), 1);
        assert_eq!(climbs[0].length_m, 1_000.0);
        assert_eq!(climbs[0].gain_m, 60.0);
        assert!((climbs[0].avg_grade_percent - 6.0).abs() < 0.01);
        assert!(climbs[0].vam_m_per_h > 500.0);
    }

    #[test]
    fn route_signature_is_stable_and_groups_repeats() {
        let records = vec![
            record(0.0, 0.0, 100.0, 31.0, 121.0),
            record(100.0, 500.0, 110.0, 31.001, 121.001),
            record(200.0, 1_000.0, 120.0, 31.002, 121.002),
            record(300.0, 1_500.0, 130.0, 31.003, 121.003),
            record(400.0, 2_000.0, 140.0, 31.004, 121.004),
        ];
        let signature = route_signature(&records).expect("signature");
        let entries = vec![
            entry("a.fit", signature.clone(), 2_000.0, 400.0),
            entry("b.fit", signature.clone(), 2_010.0, 380.0),
            entry("c.fit", "other".to_string(), 1_000.0, 200.0),
        ];

        let repeated = repeated_routes(&entries);

        assert_eq!(repeated.len(), 1);
        assert_eq!(repeated[0].activity_count, 2);
        assert_eq!(repeated[0].fastest_moving_time_s, Some(380.0));
    }

    fn entry(
        path: &str,
        route_signature: String,
        distance_m: f64,
        moving_time_s: f64,
    ) -> LibraryEntry {
        LibraryEntry {
            path: path.to_string(),
            file_name: path.to_string(),
            sport: "骑行".to_string(),
            start_time: Some("2026-12-19T08:00:00+08:00".to_string()),
            device_name: Some("Edge".to_string()),
            distance_m: Some(distance_m),
            moving_time_s: Some(moving_time_s),
            ascent_m: Some(100.0),
            avg_power: Some(180.0),
            max_power: Some(700.0),
            normalized_power: Some(190.0),
            tss: Some(50.0),
            calories: Some(500.0),
            route_signature: Some(route_signature),
            equipment_name: Some("Edge".to_string()),
        }
    }
}
