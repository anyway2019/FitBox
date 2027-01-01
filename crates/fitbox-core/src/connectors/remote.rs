use super::{
    archive, strava, token_is_local_only, CloudProvider, ImportError, ImportItem, ImportPreview,
    MAX_FILE,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::time::Duration;

/// A personal Intervals.icu API key or a provider-issued OAuth access token.
/// No token refresh, account storage, background sync, or redirect following.
pub fn preview_remote(
    provider: CloudProvider,
    id: &str,
    token: &str,
) -> Result<ImportPreview, ImportError> {
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(40)))
            .build(),
    );
    fetch(provider, id, token, |url, auth| {
        let mut response = agent
            .get(url)
            .header("Authorization", auth)
            .header("Accept-Encoding", "identity")
            .call()
            .map_err(|_| ImportError::Network)?;
        check_status(response.status().as_u16())?;
        archive::read_bounded(response.body_mut().as_reader(), MAX_FILE)
    })
}

fn check_status(status: u16) -> Result<(), ImportError> {
    match status {
        200 => Ok(()),
        401 | 403 => Err(ImportError::Unauthorized),
        404 => Err(ImportError::NotFound),
        429 => Err(ImportError::RateLimited),
        _ => Err(ImportError::Network),
    }
}

fn fetch(
    provider: CloudProvider,
    id: &str,
    token: &str,
    mut get: impl FnMut(&str, &str) -> Result<Vec<u8>, ImportError>,
) -> Result<ImportPreview, ImportError> {
    let id = id.trim();
    if id.is_empty()
        || id.len() > 100
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || !token_is_local_only(token)
    {
        return Err(ImportError::InvalidInput);
    }
    let bytes = match provider {
        CloudProvider::IntervalsIcu => {
            let auth = format!("Basic {}", STANDARD.encode(format!("API_KEY:{token}")));
            get(
                &format!("https://intervals.icu/api/v1/activity/{id}/file"),
                &auth,
            )?
        }
        CloudProvider::GarminConnect => {
            let url = format!("https://apis.garmin.com/wellness-api/rest/activityFile?id={id}");
            get(&url, &format!("Bearer {token}"))?
        }
        CloudProvider::Strava => {
            let id = id
                .parse::<u64>()
                .ok()
                .filter(|id| *id != 0)
                .ok_or(ImportError::InvalidInput)?;
            let url = format!("https://www.strava.com/api/v3/activities/{id}");
            let auth = format!("Bearer {token}");
            let info = get(&url, &auth)?;
            let streams = get(&format!("{url}/streams?keys=time,distance,latlng,altitude,velocity_smooth,heartrate,cadence,watts,temp&key_by_type=true"), &auth)?;
            let bytes = strava::snapshot(id, &info, &streams)?;
            let item = ImportItem::checked(provider, bytes, true)?;
            return Ok(ImportPreview {
                items: vec![item],
                skipped: 0,
            });
        }
    };
    archive::preview_bytes(provider, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    const TOKEN: &str = "unit-test-only-access";
    const INFO: &[u8] = br#"{"id":123,"sport_type":"Ride","start_date":"2024-04-05T10:00:00Z","device_watts":false,"private_note":"never save"}"#;
    const STREAMS: &[u8] = br#"{"time":{"data":[3,7,21]},"watts":{"data":[170,null,190]},"distance":{"data":[8,10,82]},"latlng":{"data":[null,[39,115],[39.1,115]]},"heartrate":{"data":[95,99,null]},"secret":"never save"}"#;

    #[test]
    fn rejects_injection_before_contact_and_maps_failures_without_bodies() {
        for (id, secret) in [
            ("../1", TOKEN),
            ("1?token=", TOKEN),
            ("1", "0123456789abcdef\n"),
            ("0", TOKEN),
        ] {
            assert_eq!(
                fetch(CloudProvider::Strava, id, secret, |_, _| panic!()).err(),
                Some(ImportError::InvalidInput)
            );
        }
        for (status, expected) in [
            (401, ImportError::Unauthorized),
            (403, ImportError::Unauthorized),
            (404, ImportError::NotFound),
            (429, ImportError::RateLimited),
            (302, ImportError::Network),
            (502, ImportError::Network),
        ] {
            assert_eq!(check_status(status), Err(expected));
        }
    }

    #[test]
    fn requests_original_activity_with_provider_specific_auth() {
        let fit = crate::synth::sample_file(Default::default());
        for provider in [CloudProvider::IntervalsIcu, CloudProvider::GarminConnect] {
            let result = fetch(provider, "i123", TOKEN, |url, auth| {
                if provider == CloudProvider::IntervalsIcu {
                    assert_eq!(url, "https://intervals.icu/api/v1/activity/i123/file");
                    assert_eq!(
                        auth,
                        format!("Basic {}", STANDARD.encode(format!("API_KEY:{TOKEN}")))
                    );
                } else {
                    assert_eq!(
                        url,
                        "https://apis.garmin.com/wellness-api/rest/activityFile?id=i123"
                    );
                    assert_eq!(auth, format!("Bearer {TOKEN}"));
                }
                Ok(fit.clone())
            })
            .unwrap();
            assert_eq!(result.items[0].bytes, fit);
        }
    }

    #[test]
    fn streams_are_sanitized_reloadable_and_never_impersonate_native_fit() {
        let result = fetch(CloudProvider::Strava, "123", TOKEN, |url, auth| {
            assert_eq!(auth, format!("Bearer {TOKEN}"));
            assert!(url.starts_with("https://www.strava.com/api/v3/activities/123"));
            Ok(if url.ends_with("/123") {
                INFO
            } else {
                assert!(url.contains("key_by_type=true"));
                STREAMS
            }
            .to_vec())
        })
        .unwrap();
        let item = &result.items[0];
        let saved = std::str::from_utf8(&item.bytes).unwrap();
        assert!(!saved.contains(TOKEN) && !saved.contains("never save"));
        let dir = tempfile::tempdir().unwrap();
        let (path, a) = item.save(dir.path()).unwrap();
        assert_eq!(crate::load_activity(&path).unwrap().records.len(), 3);
        assert!(a.laps.is_empty() && a.raw_messages.is_empty() && a.sessions.is_empty());
        assert_eq!(a.records[1].t, 4.);
        assert_eq!(a.records[2].t, 18.);
        assert!(a.records[1].power.is_none() && a.records[2].heart_rate.is_none());
        let channels = crate::ChannelRegistry::build(&a);
        assert_eq!(
            channels.channel("power").unwrap().source,
            crate::ChannelSource::Estimated
        );
        assert_eq!(
            channels.channel("heart_rate").unwrap().source,
            crate::ChannelSource::Strava
        );
        let cut = crate::activity_for_range(&a, 0., 4.).unwrap();
        let json = crate::export_json(&cut).unwrap();
        assert!(json.contains("Strava") && json.contains("Estimated"));
    }

    #[test]
    fn missing_motion_stays_absent_in_library_comparison_and_trends() {
        let streams = br#"{"time":{"data":[0,3,9]},"heartrate":{"data":[87,89,92]}}"#;
        let bytes = strava::snapshot(123, INFO, streams).unwrap();
        let mut activity = strava::parse_snapshot("sample.strava.json".into(), &bytes).unwrap();
        let mut index = crate::LibraryIndex::default();
        let path = std::path::Path::new("sample.strava.json");
        crate::upsert_activity(&mut index, path, &activity);
        let entry = &index.entries[0];
        assert_eq!(
            (entry.distance_m, entry.moving_time_s, entry.ascent_m),
            (None, None, None)
        );
        assert!(activity.has_heart_rate());
        let trend = crate::weekly_trends(&index.entries, 1);
        assert_eq!(trend[0].distance_m, None);
        let missing = crate::export::export_summary(&activity).stats;
        for r in &mut activity.records {
            r.distance = Some(0.);
            r.altitude = Some(12.);
            r.speed = Some(0.);
        }
        crate::upsert_activity(&mut index, path, &activity);
        let entry = &index.entries[0];
        assert_eq!(
            (entry.distance_m, entry.moving_time_s, entry.ascent_m),
            (Some(0.), Some(0.), Some(0.))
        );
        let observed = crate::export::export_summary(&activity).stats;
        for m in crate::compare_metrics(&missing, &observed)
            .into_iter()
            .filter(|m| matches!(m.key, "distance" | "moving_time" | "ascent"))
        {
            assert_eq!((m.a, m.b, m.delta), (None, Some(0.), None));
        }
    }

    #[test]
    fn rejects_inconsistent_streams() {
        for data in [
            r#"{"time":{"data":[9,7]}}"#,
            r#"{"time":{"data":[1,3]},"watts":{"data":[1]}}"#,
            r#"{"time":{"data":[1,99999999999]}}"#,
            r#"{"time":{"data":[1,3]},"latlng":{"data":[[93,0],null]}}"#,
        ] {
            assert!(fetch(CloudProvider::Strava, "123", TOKEN, |url, _| Ok(
                if url.ends_with("123") {
                    INFO
                } else {
                    data.as_bytes()
                }
                .to_vec()
            ))
            .is_err());
        }
    }
}
