//! Universal channel registry and data-health diagnostics.
//!
//! FitBox treats every measurable signal as a channel with explicit provenance.
//! This module discovers fixed record channels, numeric developer fields, HRV
//! RR data, and derived channels, then reports coverage and continuity without
//! fabricating missing values.

use std::collections::{BTreeMap, HashSet};

use crate::metrics;
use crate::model::{Activity, DeveloperFieldInfo, Record};

/// Where a channel's values came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelSource {
    /// A standard FIT profile field read from the file.
    Native,
    /// The Strava API, including platform-smoothed speed.
    Strava,
    /// A field declared through FIT developer field definitions.
    Developer,
    /// Heart-rate variability RR intervals.
    Hrv,
    /// Reconstructed or calculated from another channel.
    Derived,
    /// A statistical estimate rather than an observed value.
    Estimated,
}

impl ChannelSource {
    pub fn label(self) -> &'static str {
        match self {
            ChannelSource::Native => "native",
            ChannelSource::Strava => "strava",
            ChannelSource::Developer => "developer",
            ChannelSource::Hrv => "hrv",
            ChannelSource::Derived => "derived",
            ChannelSource::Estimated => "estimated",
        }
    }
}

/// One signal in the FIT data catalog.
#[derive(Debug, Clone)]
pub struct ChannelDescriptor {
    /// Stable identifier used by the UI and by future layer toggles.
    pub id: String,
    /// Human-readable field name, or the channel id for built-ins.
    pub name: String,
    pub unit: String,
    pub source: ChannelSource,
    pub sample_count: usize,
    /// Denominator for coverage. Aggregate channels such as HRV use `None`.
    pub expected_samples: Option<usize>,
    /// Fraction of expected samples present. Missing values are never zero-filled.
    pub coverage: Option<f64>,
    pub first_t: Option<f64>,
    pub last_t: Option<f64>,
    pub median_interval: Option<f64>,
    pub max_gap: Option<f64>,
    pub developer_data_index: Option<u8>,
    pub field_definition_number: Option<u8>,
    pub developer_application: Option<String>,
}

impl ChannelDescriptor {
    pub fn has_data(&self) -> bool {
        self.sample_count > 0
    }
}

/// Severity of a data-health finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthSeverity {
    Info,
    Warning,
    Error,
}

/// One localized-by-code finding from the health analyzer.
#[derive(Debug, Clone)]
pub struct HealthIssue {
    pub code: &'static str,
    pub severity: HealthSeverity,
    pub affected_samples: usize,
    pub detail: String,
}

/// Explainable data-completeness and integrity summary.
#[derive(Debug, Clone, Default)]
pub struct DataHealth {
    pub total_records: usize,
    pub gps_samples: usize,
    pub gps_coverage: f64,
    pub native_channels: usize,
    pub developer_channels: usize,
    pub present_channels: usize,
    pub average_coverage: f64,
    pub median_interval: Option<f64>,
    pub longest_gap: Option<f64>,
    pub irregular_gaps: usize,
    pub power_spikes: usize,
    pub gps_jumps: usize,
    /// 0..100 heuristic score with its component heuristics in `issues`.
    pub quality_score: u8,
    pub issues: Vec<HealthIssue>,
}

/// Descriptive HRV statistics. These are not training-load estimates.
#[derive(Debug, Clone, Default)]
pub struct HrvSummary {
    pub message_count: usize,
    pub rr_count: usize,
    pub mean_rr_ms: Option<f64>,
    pub sdnn_ms: Option<f64>,
    pub rmssd_ms: Option<f64>,
    pub avg_hr_bpm: Option<f64>,
}

/// Channels and diagnostics derived once from an activity.
#[derive(Debug, Clone, Default)]
pub struct ChannelRegistry {
    pub channels: Vec<ChannelDescriptor>,
    pub health: DataHealth,
    pub hrv: Option<HrvSummary>,
}

impl ChannelRegistry {
    /// Add a user calculation without changing the source file's health score.
    pub fn add_formula(&mut self, formula: &crate::Formula, points: &[(f64, f64)]) {
        let samples: Vec<_> = points.iter().copied().filter(|p| p.1.is_finite()).collect();
        self.channels.push(record_channel(
            &formula.channel_id(),
            formula.id(),
            formula.unit(),
            ChannelSource::Derived,
            &samples,
            points.len(),
        ));
    }

    pub fn build(activity: &Activity) -> ChannelRegistry {
        let records = &activity.records;
        let total = records.len();

        let source = if activity.strava.is_some() {
            ChannelSource::Strava
        } else {
            ChannelSource::Native
        };
        let mut channels = Vec::new();
        channels.push(record_channel(
            "distance",
            "distance",
            "m",
            if activity.distance_derived_from_gps {
                ChannelSource::Derived
            } else {
                source
            },
            &sampled(records, |r| r.distance),
            total,
        ));
        channels.push(record_channel(
            "speed",
            "speed",
            "m/s",
            if activity.speed_derived_from_distance {
                ChannelSource::Derived
            } else {
                source
            },
            &sampled(records, |r| r.speed),
            total,
        ));
        channels.push(record_channel(
            "altitude",
            "altitude",
            "m",
            source,
            &sampled(records, |r| r.altitude),
            total,
        ));
        channels.push(record_channel(
            "heart_rate",
            "heart_rate",
            "bpm",
            source,
            &sampled(records, |r| r.heart_rate),
            total,
        ));
        channels.push(record_channel(
            "power",
            "power",
            "W",
            if activity
                .strava
                .is_some_and(|s| s.device_watts == Some(false))
            {
                ChannelSource::Estimated
            } else {
                source
            },
            &sampled(records, |r| r.power),
            total,
        ));
        channels.push(record_channel(
            "cadence",
            "cadence",
            "rpm",
            source,
            &sampled(records, |r| r.cadence),
            total,
        ));
        channels.push(record_channel(
            "temperature",
            "temperature",
            "°C",
            source,
            &sampled(records, |r| r.temperature),
            total,
        ));

        let grade = metrics::grade_series(records, 30.0);
        let grade_points: Vec<(f64, f64)> = records
            .iter()
            .zip(grade.iter())
            .filter_map(|(record, value)| value.map(|v| (record.t, v)))
            .collect();
        channels.push(record_channel(
            "grade",
            "grade",
            "%",
            ChannelSource::Derived,
            &grade_points,
            total,
        ));

        // Developer declarations are retained even if this activity carries no
        // samples for them, so the field catalog remains discoverable.
        type SampleKey = (Option<u8>, Option<u8>, String);
        let mut developer_samples: BTreeMap<SampleKey, Vec<(f64, f64)>> = BTreeMap::new();
        for record in records {
            for sample in &record.developer_fields {
                if sample.value.is_finite() {
                    developer_samples
                        .entry((
                            sample.developer_data_index,
                            sample.field_definition_number,
                            sample.name.clone(),
                        ))
                        .or_default()
                        .push((record.t, sample.value));
                }
            }
        }

        let mut developer_channels = Vec::new();
        // A display name is not a developer-field identity. Two Connect IQ
        // apps may publish the same field name with different data indexes or
        // field-definition numbers, so retain the complete (index, number,
        // name) identity instead of collapsing on name alone.
        let mut seen_identities: HashSet<(u8, u8, String)> = HashSet::new();
        for info in &activity.developer_field_descriptions {
            let identity = (
                info.developer_data_index,
                info.field_definition_number,
                info.name.clone(),
            );
            if !seen_identities.insert(identity) {
                continue;
            }
            let points = take_developer_samples(&mut developer_samples, info);
            developer_channels.push(developer_channel(info, &points, total));
        }
        // Unknown developer fields can still be numeric in the record stream.
        for ((sample_index, sample_number, name), points) in developer_samples {
            let (unknown_index, unknown_number) = unknown_dev_identity(&name).unwrap_or((0, 0));
            let info = DeveloperFieldInfo {
                developer_data_index: sample_index.unwrap_or(unknown_index),
                field_definition_number: sample_number.unwrap_or(unknown_number),
                name: name.clone(),
                units: String::new(),
                native_field: None,
                scale: None,
                offset: None,
                application: None,
            };
            developer_channels.push(developer_channel(&info, &points, total));
        }
        developer_channels.sort_by(|a, b| {
            a.developer_data_index
                .cmp(&b.developer_data_index)
                .then_with(|| a.field_definition_number.cmp(&b.field_definition_number))
                .then_with(|| a.name.cmp(&b.name))
        });
        channels.extend(developer_channels);

        let hrv = hrv_summary(activity);
        if let Some(summary) = &hrv {
            channels.push(ChannelDescriptor {
                id: "hrv:rr".to_string(),
                name: "rr_interval".to_string(),
                unit: "ms".to_string(),
                source: ChannelSource::Hrv,
                sample_count: summary.rr_count,
                expected_samples: None,
                coverage: None,
                first_t: activity.hrv_samples.iter().find_map(|s| s.t),
                last_t: activity.hrv_samples.iter().rev().find_map(|s| s.t),
                median_interval: None,
                max_gap: None,
                developer_data_index: None,
                field_definition_number: None,
                developer_application: None,
            });
        }

        let health = data_health(activity, &channels);
        ChannelRegistry {
            channels,
            health,
            hrv,
        }
    }

    pub fn channel(&self, id: &str) -> Option<&ChannelDescriptor> {
        self.channels.iter().find(|channel| channel.id == id)
    }
}

fn sampled(records: &[Record], value: impl Fn(&Record) -> Option<f64>) -> Vec<(f64, f64)> {
    records
        .iter()
        .filter_map(|record| {
            value(record)
                .filter(|v| v.is_finite())
                .map(|v| (record.t, v))
        })
        .collect()
}

fn record_channel(
    id: &str,
    name: &str,
    unit: &str,
    source: ChannelSource,
    points: &[(f64, f64)],
    total_records: usize,
) -> ChannelDescriptor {
    let times: Vec<f64> = points.iter().map(|p| p.0).collect();
    let (median_interval, max_gap) = sampling_stats(&times);
    let coverage = if total_records > 0 {
        Some(points.len() as f64 / total_records as f64)
    } else {
        Some(0.0)
    };
    ChannelDescriptor {
        id: id.to_string(),
        name: name.to_string(),
        unit: unit.to_string(),
        source,
        sample_count: points.len(),
        expected_samples: Some(total_records),
        coverage,
        first_t: points.first().map(|p| p.0),
        last_t: points.last().map(|p| p.0),
        median_interval,
        max_gap,
        developer_data_index: None,
        field_definition_number: None,
        developer_application: None,
    }
}

fn developer_channel(
    info: &DeveloperFieldInfo,
    points: &[(f64, f64)],
    total_records: usize,
) -> ChannelDescriptor {
    let times: Vec<f64> = points.iter().map(|p| p.0).collect();
    let (median_interval, max_gap) = sampling_stats(&times);
    ChannelDescriptor {
        // Keep the numeric definitions in the id so two developer fields with
        // the same human-readable name never address the same series.
        id: format!(
            "dev:{}:{}:{}",
            info.developer_data_index, info.field_definition_number, info.name
        ),
        name: info.name.clone(),
        unit: info.units.clone(),
        source: ChannelSource::Developer,
        sample_count: points.len(),
        expected_samples: Some(total_records),
        coverage: if total_records > 0 {
            Some(points.len() as f64 / total_records as f64)
        } else {
            Some(0.0)
        },
        first_t: points.first().map(|p| p.0),
        last_t: points.last().map(|p| p.0),
        median_interval,
        max_gap,
        developer_data_index: Some(info.developer_data_index),
        field_definition_number: Some(info.field_definition_number),
        developer_application: info.application.clone(),
    }
}

fn take_developer_samples(
    samples: &mut BTreeMap<(Option<u8>, Option<u8>, String), Vec<(f64, f64)>>,
    info: &DeveloperFieldInfo,
) -> Vec<(f64, f64)> {
    let exact = (
        Some(info.developer_data_index),
        Some(info.field_definition_number),
        info.name.clone(),
    );
    if let Some(points) = samples.remove(&exact) {
        return points;
    }
    // Legacy compatibility: some old parsed records carried no developer
    // identity at all. Only merge those unnamed-identity samples; never merge a
    // different declared field that merely shares the same display name.
    let by_name: Vec<_> = samples
        .keys()
        .filter(|(index, number, name)| {
            name == &info.name
                && index.is_none_or(|value| value == info.developer_data_index)
                && number.is_none()
        })
        .cloned()
        .collect();
    let mut merged = Vec::new();
    for key in by_name {
        if let Some(mut points) = samples.remove(&key) {
            merged.append(&mut points);
        }
    }
    merged
}

fn unknown_dev_identity(name: &str) -> Option<(u8, u8)> {
    let rest = name.strip_prefix("unknown_dev_field_")?;
    let mut parts = rest.split('_');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

fn sampling_stats(times: &[f64]) -> (Option<f64>, Option<f64>) {
    if times.len() < 2 {
        return (None, None);
    }
    let mut gaps: Vec<f64> = times
        .windows(2)
        .filter_map(|pair| {
            let gap = pair[1] - pair[0];
            (gap.is_finite() && gap > 0.0).then_some(gap)
        })
        .collect();
    if gaps.is_empty() {
        return (None, None);
    }
    let max_gap = gaps.iter().copied().fold(0.0, f64::max);
    gaps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = gaps.len() / 2;
    let median = if gaps.len() % 2 == 0 {
        (gaps[mid - 1] + gaps[mid]) / 2.0
    } else {
        gaps[mid]
    };
    (Some(median), Some(max_gap))
}

fn hrv_summary(activity: &Activity) -> Option<HrvSummary> {
    let message_count = activity
        .hrv_samples
        .iter()
        .filter(|sample| !sample.rr_intervals.is_empty())
        .count();
    let intervals_ms: Vec<f64> = activity
        .hrv_samples
        .iter()
        .flat_map(|sample| sample.rr_intervals.iter())
        .filter(|seconds| seconds.is_finite() && **seconds >= 0.2 && **seconds <= 10.0)
        .map(|seconds| seconds * 1000.0)
        .collect();
    if intervals_ms.is_empty() {
        return None;
    }
    let mean = intervals_ms.iter().sum::<f64>() / intervals_ms.len() as f64;
    let variance =
        intervals_ms.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / intervals_ms.len() as f64;
    let rmssd = if intervals_ms.len() >= 2 {
        let sum_sq = intervals_ms
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).powi(2))
            .sum::<f64>();
        Some((sum_sq / (intervals_ms.len() - 1) as f64).sqrt())
    } else {
        None
    };
    Some(HrvSummary {
        message_count,
        rr_count: intervals_ms.len(),
        mean_rr_ms: Some(mean),
        sdnn_ms: Some(variance.sqrt()),
        rmssd_ms: rmssd,
        avg_hr_bpm: (mean > 0.0).then_some(60_000.0 / mean),
    })
}

fn data_health(activity: &Activity, channels: &[ChannelDescriptor]) -> DataHealth {
    let records = &activity.records;
    let total_records = records.len();
    let times: Vec<f64> = records.iter().map(|record| record.t).collect();
    let (median_interval, longest_gap) = sampling_stats(&times);
    let irregular_threshold = median_interval
        .map(|median| (median * 5.0).max(10.0))
        .unwrap_or(10.0);
    let irregular_gaps = times
        .windows(2)
        .filter(|pair| pair[1] - pair[0] > irregular_threshold)
        .count();

    let gps_samples = records
        .iter()
        .filter(|record| record.has_position())
        .count();
    let gps_coverage = if total_records > 0 {
        gps_samples as f64 / total_records as f64
    } else {
        0.0
    };
    let power_spikes = records
        .iter()
        .filter_map(|record| record.power)
        .filter(|power| !power.is_finite() || *power > 2500.0 || *power < -50.0)
        .count();

    let mut gps_jumps = 0usize;
    for pair in records.windows(2) {
        let dt = pair[1].t - pair[0].t;
        if dt <= 0.0 || dt > 10.0 {
            continue;
        }
        if let (Some(lat1), Some(lon1), Some(lat2), Some(lon2)) =
            (pair[0].lat, pair[0].lon, pair[1].lat, pair[1].lon)
        {
            let distance = crate::geo::haversine(lat1, lon1, lat2, lon2);
            if distance > 50.0 + 100.0 * dt {
                gps_jumps += 1;
            }
        }
    }

    let native_channels = channels
        .iter()
        .filter(|c| c.source == ChannelSource::Native && c.has_data())
        .count();
    let developer_channels = channels
        .iter()
        .filter(|c| c.source == ChannelSource::Developer && c.has_data())
        .count();
    let present_channels = channels.iter().filter(|c| c.has_data()).count();
    let coverages: Vec<f64> = channels
        .iter()
        .filter(|c| c.has_data())
        .filter_map(|c| c.coverage)
        .collect();
    let average_coverage = if coverages.is_empty() {
        0.0
    } else {
        coverages.iter().sum::<f64>() / coverages.len() as f64
    };

    let mut issues = Vec::new();
    if total_records == 0 {
        issues.push(HealthIssue {
            code: "no_records",
            severity: HealthSeverity::Error,
            affected_samples: 0,
            detail: "No record messages were found".to_string(),
        });
    } else {
        if average_coverage < 0.70 {
            issues.push(HealthIssue {
                code: "low_coverage",
                severity: HealthSeverity::Warning,
                affected_samples: 0,
                detail: format!(
                    "Present record channels cover {:.0}% of samples",
                    average_coverage * 100.0
                ),
            });
        }
        if irregular_gaps > 0 {
            issues.push(HealthIssue {
                code: "sampling_gaps",
                severity: HealthSeverity::Info,
                affected_samples: irregular_gaps,
                detail: format!(
                    "{irregular_gaps} sampling gaps exceeded {:.1}s",
                    irregular_threshold
                ),
            });
        }
        if power_spikes > 0 {
            issues.push(HealthIssue {
                code: "power_spikes",
                severity: HealthSeverity::Warning,
                affected_samples: power_spikes,
                detail: format!("{power_spikes} power samples were outside 0–2500 W"),
            });
        }
        if gps_jumps > 0 {
            issues.push(HealthIssue {
                code: "gps_jumps",
                severity: HealthSeverity::Warning,
                affected_samples: gps_jumps,
                detail: format!("{gps_jumps} consecutive GPS pairs implied impossible speed"),
            });
        }
    }

    let continuity_score = if total_records < 2 {
        100.0
    } else if irregular_gaps == 0 {
        100.0
    } else {
        (100.0 - (irregular_gaps.min(10) as f64 * 6.0)).max(40.0)
    };
    let anomaly_score = (100.0 - (power_spikes * 2 + gps_jumps * 5).min(60) as f64).max(40.0);
    let quality_score = if total_records == 0 {
        0
    } else {
        (average_coverage * 65.0 + continuity_score * 0.25 + anomaly_score * 0.10)
            .round()
            .clamp(0.0, 100.0) as u8
    };

    DataHealth {
        total_records,
        gps_samples,
        gps_coverage,
        native_channels,
        developer_channels,
        present_channels,
        average_coverage,
        median_interval,
        longest_gap,
        irregular_gaps,
        power_spikes,
        gps_jumps,
        quality_score,
        issues,
    }
}
