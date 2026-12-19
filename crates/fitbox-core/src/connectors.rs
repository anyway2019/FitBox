//! Optional cloud import connectors.
//!
//! This slice defines providers and local validation boundaries only. It does
//! not perform OAuth, does not store tokens in the library, and never sends a
//! request unless an application explicitly calls the future connector code.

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
    let token = token.trim();
    !token.is_empty() && token.len() >= 16 && !token.contains('\n') && !token.contains('\r')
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
