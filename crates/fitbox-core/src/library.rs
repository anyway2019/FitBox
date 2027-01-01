//! A small local activity index used by the desktop project panel.
//!
//! FitBox keeps the actual FIT files in place and stores only lightweight
//! metadata in a JSON file. Missing entries are simply skipped when the app
//! starts, so this index cannot turn a deleted source file into fake data.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::metrics::{self, Athlete};
use crate::model::Activity;

/// One persisted activity in the local library.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub path: String,
    pub file_name: String,
    pub sport: String,
    pub start_time: Option<String>,
    pub device_name: Option<String>,
    pub distance_m: Option<f64>,
    pub moving_time_s: Option<f64>,
    #[serde(default)]
    pub ascent_m: Option<f64>,
    #[serde(default)]
    pub avg_power: Option<f64>,
    #[serde(default)]
    pub max_power: Option<f64>,
    #[serde(default)]
    pub normalized_power: Option<f64>,
    #[serde(default)]
    pub tss: Option<f64>,
    #[serde(default)]
    pub calories: Option<f64>,
    #[serde(default)]
    pub route_signature: Option<String>,
    #[serde(default)]
    pub equipment_name: Option<String>,
}

impl LibraryEntry {
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_ascii_lowercase();
        if query.is_empty() {
            return true;
        }
        [
            self.path.as_str(),
            self.file_name.as_str(),
            self.sport.as_str(),
        ]
        .into_iter()
        .chain(self.start_time.as_deref())
        .chain(self.device_name.as_deref())
        .any(|value| value.to_ascii_lowercase().contains(&query))
    }
}

/// Persisted state for the local activity library.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LibraryIndex {
    pub version: u32,
    pub entries: Vec<LibraryEntry>,
}

impl LibraryIndex {
    pub fn search(&self, query: &str) -> Vec<&LibraryEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.matches(query))
            .collect()
    }
}

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("could not read library file {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not parse library file {path}: {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("could not write library file {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub fn default_library_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("FITBOX_LIBRARY_FILE") {
        return Some(PathBuf::from(path));
    }

    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| home.join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|home| home.join(".local").join("share"))
            })
    };

    base.map(|base| base.join("FitBox").join("library.json"))
}

pub fn load_library(path: &Path) -> Result<LibraryIndex, LibraryError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(LibraryIndex::default())
        }
        Err(source) => {
            return Err(LibraryError::Read {
                path: path.to_path_buf(),
                source,
            })
        }
    };
    serde_json::from_slice(&bytes).map_err(|source| LibraryError::Parse {
        path: path.to_path_buf(),
        source,
    })
}

pub fn save_library(index: &LibraryIndex, path: &Path) -> Result<(), LibraryError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| LibraryError::Write {
            path: path.to_path_buf(),
            source,
        })?;
    }
    let json = serde_json::to_vec_pretty(index).map_err(|source| LibraryError::Parse {
        path: path.to_path_buf(),
        source,
    })?;
    fs::write(path, json).map_err(|source| LibraryError::Write {
        path: path.to_path_buf(),
        source,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct EquipmentUsage {
    pub name: String,
    pub activity_count: usize,
    pub distance_m: Option<f64>,
    pub moving_time_s: Option<f64>,
    pub ascent_m: Option<f64>,
}

/// A group with no observations should stay blank. A recorded zero counts.
pub(crate) fn add_observation(sum: &mut Option<f64>, value: Option<f64>) {
    if let Some(value) = value.filter(|n| n.is_finite() && *n >= 0.) {
        *sum = Some(sum.map_or(value, |s| s + value));
    }
}

pub fn equipment_usage(entries: &[LibraryEntry]) -> Vec<EquipmentUsage> {
    let mut groups: Vec<EquipmentUsage> = Vec::new();
    for entry in entries {
        let Some(name) = entry
            .equipment_name
            .clone()
            .filter(|name| !name.trim().is_empty())
        else {
            continue;
        };
        if let Some(usage) = groups.iter_mut().find(|usage| usage.name == name) {
            usage.activity_count += 1;
            add_observation(&mut usage.distance_m, entry.distance_m);
            add_observation(&mut usage.moving_time_s, entry.moving_time_s);
            add_observation(&mut usage.ascent_m, entry.ascent_m);
        } else {
            groups.push(EquipmentUsage {
                name,
                activity_count: 1,
                distance_m: entry.distance_m,
                moving_time_s: entry.moving_time_s,
                ascent_m: entry.ascent_m,
            });
        }
    }
    groups.sort_by(|a, b| {
        b.distance_m
            .partial_cmp(&a.distance_m)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    groups
}

pub fn upsert_activity(index: &mut LibraryIndex, path: &Path, activity: &Activity) {
    let athlete = Athlete::from_activity(activity);
    let summary = metrics::summarize(activity, &athlete);
    let entry = LibraryEntry {
        path: path.to_string_lossy().to_string(),
        file_name: activity.file_name.clone(),
        sport: activity.sport.label().to_string(),
        start_time: activity.start_time.map(|time| time.to_rfc3339()),
        device_name: activity.device_name.clone(),
        distance_m: summary.has_distance.then_some(summary.distance),
        moving_time_s: summary.has_motion.then_some(summary.moving_time),
        ascent_m: summary.has_ascent.then_some(summary.ascent),
        avg_power: summary.avg_power,
        max_power: summary.max_power,
        normalized_power: summary.normalized_power,
        tss: summary.tss,
        calories: summary.calories,
        route_signature: crate::routes::route_signature(&activity.records),
        equipment_name: activity.device_name.clone(),
    };
    let key = path_key(path);
    index
        .entries
        .retain(|existing| path_key(Path::new(&existing.path)) != key);
    index.entries.insert(0, entry);
    index.version = index.version.max(1);
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_library_path(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock is after unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("fitbox-library-{name}-{nonce}.json"))
    }

    #[test]
    fn search_matches_file_sport_device_and_start_time() {
        let entry = LibraryEntry {
            path: "C:/rides/evening.fit".to_string(),
            file_name: "evening.fit".to_string(),
            sport: "骑行".to_string(),
            start_time: Some("2026-12-19T10:20:00+00:00".to_string()),
            device_name: Some("Edge 840".to_string()),
            distance_m: Some(42_000.0),
            moving_time_s: Some(4_320.0),
            ascent_m: Some(420.0),
            avg_power: Some(210.0),
            max_power: Some(760.0),
            normalized_power: Some(235.0),
            tss: Some(72.0),
            calories: Some(890.0),
            route_signature: Some("route-a".to_string()),
            equipment_name: Some("Edge 840".to_string()),
        };

        assert!(entry.matches("edge"));
        assert!(entry.matches("骑行"));
        assert!(entry.matches("2026-12-19"));
        assert!(!entry.matches("swim"));
    }

    #[test]
    fn upsert_dedupes_by_normalised_path() {
        let mut index = LibraryIndex::default();
        let activity = Activity::default();
        upsert_activity(&mut index, Path::new("C:/rides/ride.fit"), &activity);
        upsert_activity(
            &mut index,
            Path::new("c:\\rides\\ride.fit"),
            &Activity {
                file_name: "ride.fit".to_string(),
                ..Activity::default()
            },
        );

        assert_eq!(index.entries.len(), 1);
        assert_eq!(index.entries[0].path, "c:\\rides\\ride.fit");
    }

    #[test]
    fn json_round_trip_persists_index() {
        let path = temp_library_path("roundtrip");
        let index = LibraryIndex {
            version: 1,
            entries: vec![LibraryEntry {
                path: "D:/fits/smoke.fit".to_string(),
                file_name: "smoke.fit".to_string(),
                sport: "骑行".to_string(),
                start_time: Some("2026-12-19T08:00:00+00:00".to_string()),
                device_name: Some("Forerunner".to_string()),
                distance_m: Some(12_345.6),
                moving_time_s: Some(2_100.0),
                ascent_m: Some(234.0),
                avg_power: Some(190.0),
                max_power: Some(640.0),
                normalized_power: Some(205.0),
                tss: Some(54.0),
                calories: Some(720.0),
                route_signature: Some("route-b".to_string()),
                equipment_name: Some("Forerunner".to_string()),
            }],
        };

        save_library(&index, &path).expect("save library");
        let loaded = load_library(&path).expect("load library");
        assert_eq!(loaded, index);
        let _ = fs::remove_file(path);
    }
}
