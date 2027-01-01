//! Optional cloud import connectors.
//!
//! Only `preview_remote` makes requests. No account configuration or token is
//! part of a preview or the activity library.

mod archive;
mod remote;
mod strava;

use crate::{Activity, Sport};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub use archive::preview_archive;
pub use remote::preview_remote;
pub(crate) use strava::parse_snapshot;

const MAX_FILE: usize = 32 * 1024 * 1024;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ImportError {
    #[error("Invalid activity ID or access token")]
    InvalidInput,
    #[error("Check the access token and read permissions")]
    Unauthorized,
    #[error("Activity not found or unavailable")]
    NotFound,
    #[error("Request limit reached. Try again later")]
    RateLimited,
    #[error("The platform did not return an activity")]
    Network,
    #[error("No supported activity with valid samples")]
    NoActivity,
    #[error("Invalid or inconsistent activity data")]
    InvalidData,
    #[error("Activity or archive exceeds import limits")]
    TooLarge,
    #[error("Cannot read the archive or save the activity")]
    Storage,
}

pub struct ImportPreview {
    pub items: Vec<ImportItem>,
    /// FIT entries which failed validation or duplicate another entry.
    pub skipped: usize,
}

pub struct ImportItem {
    bytes: Vec<u8>,
    name: String,
    pub sport: Sport,
    pub start: Option<chrono::DateTime<chrono::Utc>>,
    pub records: usize,
    pub sessions: usize,
    pub gps: bool,
}

impl ImportItem {
    fn checked(
        provider: CloudProvider,
        bytes: Vec<u8>,
        streams: bool,
    ) -> Result<Self, ImportError> {
        let extension = if streams { "strava.json" } else { "fit" };
        let name = format!(
            "{}-{:x}.{extension}",
            provider.code(),
            Sha256::digest(&bytes)
        );
        let activity = if streams {
            parse_snapshot(name.clone(), &bytes)?
        } else {
            crate::parse_activity(name.clone(), &bytes).map_err(|_| ImportError::InvalidData)?
        };
        if activity.parse_warning.is_some() || activity.records.is_empty() {
            return Err(ImportError::NoActivity);
        }
        Ok(Self {
            name,
            bytes,
            sport: activity.sport,
            start: activity.start_time,
            records: activity.records.len(),
            sessions: activity.sessions.len(),
            gps: activity.has_gps(),
        })
    }

    pub fn is_stream(&self) -> bool {
        self.name.ends_with(".strava.json")
    }

    /// Only called after confirmation. Archive member paths and remote names
    /// never participate in the destination. Re-importing is idempotent.
    pub fn save(&self, directory: &Path) -> Result<(PathBuf, Activity), ImportError> {
        std::fs::create_dir_all(directory).map_err(|_| ImportError::Storage)?;
        let path = directory.join(&self.name);
        if let Err(e) = crate::write_new_file(&path, &self.bytes) {
            if e.kind() != std::io::ErrorKind::AlreadyExists
                || std::fs::symlink_metadata(&path)
                    .map_or(true, |m| !m.is_file() || m.len() != self.bytes.len() as u64)
                || std::fs::read(&path).map_err(|_| ImportError::Storage)? != self.bytes
            {
                return Err(ImportError::Storage);
            }
        }
        let activity = crate::load_activity(&path).map_err(|_| ImportError::Storage)?;
        Ok((path, activity))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudProvider {
    Strava,
    GarminConnect,
    IntervalsIcu,
}

impl CloudProvider {
    pub fn code(self) -> &'static str {
        match self {
            CloudProvider::Strava => "strava",
            CloudProvider::GarminConnect => "garmin_connect",
            CloudProvider::IntervalsIcu => "intervals_icu",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CloudProvider::Strava => "Strava",
            CloudProvider::GarminConnect => "Garmin Connect",
            CloudProvider::IntervalsIcu => "Intervals.icu",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connector {
    pub provider: CloudProvider,
    pub enabled: bool,
    pub import_activities: bool,
    pub upload_activities: bool,
}

impl Connector {
    pub fn disabled(provider: CloudProvider) -> Connector {
        Connector {
            provider,
            enabled: false,
            import_activities: false,
            upload_activities: false,
        }
    }
}

pub fn available_connectors() -> Vec<Connector> {
    vec![
        Connector::disabled(CloudProvider::Strava),
        Connector::disabled(CloudProvider::GarminConnect),
        Connector::disabled(CloudProvider::IntervalsIcu),
    ]
}

pub fn token_is_local_only(token: &str) -> bool {
    (16..=4096).contains(&token.len()) && token.bytes().all(|b| b.is_ascii_graphic())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connectors_start_disabled_and_upload_off() {
        let connectors = available_connectors();

        assert_eq!(connectors.len(), 3);
        assert!(connectors.iter().all(|connector| !connector.enabled));
        assert!(connectors
            .iter()
            .all(|connector| !connector.upload_activities));
    }

    #[test]
    fn token_validation_rejects_newlines() {
        assert!(token_is_local_only("abcdefghijklmnop"));
        assert!(!token_is_local_only("short"));
        assert!(!token_is_local_only("abcdefghijklmnop\nsecret"));
    }
}
