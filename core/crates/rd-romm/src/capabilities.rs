//! Capability detection from `GET /api/heartbeat` (public, no token needed).

use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::RommClient;
use crate::error::{Result, RommError};

/// The oldest RomM release RommDeck supports (design 02 §2.2).
pub const MINIMUM_VERSION: RommVersion = RommVersion::new(5, 4, 0);

/// A RomM version such as `5.4.1` or `5.5.0-beta.1`. Development builds
/// report `development` (or another non-numeric string); they are treated as
/// newer than any release.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RommVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    /// Pre-release tag without the dash, such as `beta.1`.
    pub pre: Option<String>,
    /// A development build (`SYSTEM.VERSION` was not a release number).
    pub development: bool,
}

impl RommVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
            pre: None,
            development: false,
        }
    }

    /// Parse `5.4.1`, `v5.5.0-beta.1`, `5.5.0-beta.1+abc`. Anything else is a
    /// development build.
    pub fn parse(s: &str) -> Self {
        let s = s.trim().trim_start_matches(['v', 'V']);
        let core_and_pre = s.split('+').next().unwrap_or_default();
        let (core, pre) = match core_and_pre.split_once('-') {
            Some((c, p)) => (c, Some(p.to_owned())),
            None => (core_and_pre, None),
        };
        let nums: Vec<Option<u32>> = core.split('.').map(|p| p.parse().ok()).collect();
        match nums.as_slice() {
            [Some(major), Some(minor), rest @ ..] if rest.iter().all(Option::is_some) => Self {
                major: *major,
                minor: *minor,
                patch: rest.first().copied().flatten().unwrap_or(0),
                pre,
                development: false,
            },
            _ => Self {
                major: u32::MAX,
                minor: 0,
                patch: 0,
                pre: None,
                development: true,
            },
        }
    }

    pub fn is_prerelease(&self) -> bool {
        self.pre.is_some()
    }
}

impl fmt::Display for RommVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.development {
            return f.write_str("development");
        }
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if let Some(pre) = &self.pre {
            write!(f, "-{pre}")?;
        }
        Ok(())
    }
}

fn cmp_pre(a: &Option<String>, b: &Option<String>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater, // a release beats its pre-releases
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) => {
            let mut ai = a.split('.');
            let mut bi = b.split('.');
            loop {
                match (ai.next(), bi.next()) {
                    (None, None) => return Ordering::Equal,
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(x), Some(y)) => {
                        let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
                            (Ok(x), Ok(y)) => x.cmp(&y),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => x.cmp(y),
                        };
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                }
            }
        }
    }
}

impl PartialOrd for RommVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RommVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.development
            .cmp(&other.development)
            .then(self.major.cmp(&other.major))
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| cmp_pre(&self.pre, &other.pre))
    }
}

/// The raw heartbeat sections RommDeck reads. Unknown keys are ignored and
/// every section is optional, so a newer or older server still parses.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Heartbeat {
    #[serde(rename = "SYSTEM")]
    pub system: HeartbeatSystem,
    #[serde(rename = "METADATA_SOURCES")]
    pub metadata_sources: HeartbeatMetadataSources,
    #[serde(rename = "FILESYSTEM")]
    pub filesystem: HeartbeatFilesystem,
    #[serde(rename = "FRONTEND")]
    pub frontend: HeartbeatFrontend,
    #[serde(rename = "OIDC")]
    pub oidc: HeartbeatOidc,
    #[serde(rename = "DEVICE_INSTALL")]
    pub device_install: HeartbeatDeviceInstall,
    /// Present only on 5.5 and later: turns on channels and snapshots.
    #[serde(rename = "SAVE_SYNC")]
    pub save_sync: Option<HeartbeatSaveSync>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HeartbeatSystem {
    #[serde(rename = "VERSION", deserialize_with = "crate::de::nullable")]
    pub version: String,
    #[serde(rename = "SHOW_SETUP_WIZARD", deserialize_with = "crate::de::nullable")]
    pub show_setup_wizard: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HeartbeatMetadataSources {
    #[serde(rename = "RA_API_ENABLED", deserialize_with = "crate::de::nullable")]
    pub ra_api_enabled: bool,
    #[serde(rename = "IGDB_API_ENABLED", deserialize_with = "crate::de::nullable")]
    pub igdb_api_enabled: bool,
    #[serde(rename = "SS_API_ENABLED", deserialize_with = "crate::de::nullable")]
    pub ss_api_enabled: bool,
    #[serde(
        rename = "STEAMGRIDDB_API_ENABLED",
        deserialize_with = "crate::de::nullable"
    )]
    pub steamgriddb_api_enabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HeartbeatFilesystem {
    #[serde(
        rename = "TITLE_ID_EXTRACTION_ENABLED",
        deserialize_with = "crate::de::nullable"
    )]
    pub title_id_extraction_enabled: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HeartbeatFrontend {
    #[serde(
        rename = "DISABLE_USERPASS_LOGIN",
        deserialize_with = "crate::de::nullable"
    )]
    pub disable_userpass_login: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HeartbeatOidc {
    #[serde(rename = "ENABLED", deserialize_with = "crate::de::nullable")]
    pub enabled: bool,
    #[serde(rename = "AUTOLOGIN", deserialize_with = "crate::de::nullable")]
    pub autologin: bool,
    #[serde(rename = "PROVIDER", deserialize_with = "crate::de::nullable")]
    pub provider: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HeartbeatDeviceInstall {
    #[serde(rename = "ENABLED", deserialize_with = "crate::de::nullable")]
    pub enabled: bool,
    #[serde(
        rename = "EXCLUDED_PLATFORM_SLUGS",
        deserialize_with = "crate::de::nullable"
    )]
    pub excluded_platform_slugs: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct HeartbeatSaveSync {
    #[serde(
        rename = "SNAPSHOT_RETENTION",
        deserialize_with = "crate::de::lenient_i64"
    )]
    pub snapshot_retention: Option<i64>,
    #[serde(
        rename = "SNAPSHOT_BRANCH_LIFETIME_DAYS",
        deserialize_with = "crate::de::lenient_i64"
    )]
    pub snapshot_branch_lifetime_days: Option<i64>,
}

/// What RommDeck knows about a server after its heartbeat (design 02 §2.2).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    /// `SYSTEM.VERSION` as the server sent it.
    pub version_string: String,
    /// The parsed version.
    pub version: RommVersion,
    /// `SAVE_SYNC` is present (5.5+): use channels and snapshots.
    pub save_sync_v2: bool,
    /// Snapshots kept per channel (5.5+).
    pub snapshot_retention: Option<i64>,
    /// Days a branch snapshot is kept (5.5+).
    pub snapshot_branch_lifetime_days: Option<i64>,
    /// The server has sigil: title-id extraction and save conversion.
    pub title_id_extraction: bool,
    /// "Send to device" installs are enabled.
    pub device_install: bool,
    /// RetroAchievements data is available.
    pub ra_enabled: bool,
    /// OIDC sign-in is configured.
    pub oidc_enabled: bool,
    /// The web UI logs in through OIDC automatically.
    pub oidc_autologin: bool,
    /// The OIDC provider's display name, if any.
    pub oidc_provider: Option<String>,
    /// The web UI hides username/password login. A hint only: the server
    /// does not enforce it on the API.
    pub password_login_disabled: bool,
    /// The whole heartbeat, for the `server.capabilities` column.
    pub raw: Value,
}

impl ServerInfo {
    /// Build from a heartbeat JSON body.
    pub fn from_json(raw: Value) -> Result<Self> {
        let hb: Heartbeat = serde_json::from_value(raw.clone()).map_err(|_| RommError::NotRomm)?;
        if hb.system.version.is_empty() {
            return Err(RommError::NotRomm);
        }
        let save_sync = hb.save_sync.as_ref();
        Ok(Self {
            version: RommVersion::parse(&hb.system.version),
            version_string: hb.system.version.clone(),
            save_sync_v2: raw.get("SAVE_SYNC").is_some_and(Value::is_object),
            snapshot_retention: save_sync.and_then(|s| s.snapshot_retention),
            snapshot_branch_lifetime_days: save_sync.and_then(|s| s.snapshot_branch_lifetime_days),
            title_id_extraction: hb.filesystem.title_id_extraction_enabled,
            device_install: hb.device_install.enabled,
            ra_enabled: hb.metadata_sources.ra_api_enabled,
            oidc_enabled: hb.oidc.enabled,
            oidc_autologin: hb.oidc.autologin,
            oidc_provider: Some(hb.oidc.provider).filter(|p| !p.is_empty()),
            password_login_disabled: hb.frontend.disable_userpass_login,
            raw,
        })
    }

    /// True when the server is RomM 5.4.0 or newer (or a development build).
    pub fn is_supported(&self) -> bool {
        self.version >= MINIMUM_VERSION
    }

    /// `Err(UnsupportedVersion)` for servers older than 5.4.0.
    pub fn ensure_supported(&self) -> Result<()> {
        if self.is_supported() {
            Ok(())
        } else {
            Err(RommError::UnsupportedVersion {
                found: self.version_string.clone(),
                minimum: MINIMUM_VERSION.to_string(),
            })
        }
    }

    /// `GET /api/roms` honours `rom_ids=` and `with_provider_metadata=`
    /// (5.5.0-beta.1 and later). 5.4.x silently ignores both and answers
    /// with a page of the whole library instead.
    pub fn supports_rom_ids_filter(&self) -> bool {
        let beta1 = RommVersion {
            pre: Some("beta.1".into()),
            ..RommVersion::new(5, 5, 0)
        };
        self.version >= beta1
    }
}

impl RommClient {
    /// `GET /api/heartbeat`: detect the version and capabilities. Needs no
    /// token. The result is cached on the client (see
    /// [`RommClient::cached_server_info`]). An answer that is not RomM's
    /// heartbeat (an HTML page, a router) gives [`RommError::NotRomm`].
    ///
    /// This does not reject old servers; call [`ServerInfo::ensure_supported`].
    pub async fn heartbeat(&self) -> Result<ServerInfo> {
        let rb = self
            .get(self.api(&["heartbeat"]))
            .timeout(self.config().heartbeat_timeout);
        let raw: Value = match self.call_json::<Value>(rb, "heartbeat").await {
            Ok(v) => v,
            Err(RommError::Decode { .. }) => return Err(RommError::NotRomm),
            Err(RommError::NotFound { .. }) => return Err(RommError::NotRomm),
            Err(e) => return Err(e),
        };
        let info = ServerInfo::from_json(raw)?;
        self.set_server_info(info.clone());
        Ok(info)
    }

    /// The cached server info, fetching the heartbeat if there is none yet.
    pub async fn server_info(&self) -> Result<ServerInfo> {
        match self.cached_server_info() {
            Some(info) => Ok(info),
            None => self.heartbeat().await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_orders_versions() {
        let v541 = RommVersion::parse("5.4.1");
        let v550b1 = RommVersion::parse("5.5.0-beta.1");
        let v550a3 = RommVersion::parse("5.5.0-alpha.3");
        let v550 = RommVersion::parse("v5.5.0");
        let v540b = RommVersion::parse("5.4.0-beta.1");
        let v539 = RommVersion::parse("5.3.9");
        let dev = RommVersion::parse("development");
        assert_eq!(v550b1.pre.as_deref(), Some("beta.1"));
        assert!(v541 >= MINIMUM_VERSION);
        assert!(v540b < MINIMUM_VERSION);
        assert!(v539 < MINIMUM_VERSION);
        assert!(v550a3 < v550b1 && v550b1 < v550 && v541 < v550a3);
        assert!(dev > v550 && dev.development);
        assert_eq!(v550b1.to_string(), "5.5.0-beta.1");
        assert_eq!(RommVersion::parse("5.4").patch, 0);
        assert!(RommVersion::parse("5.10.0") > RommVersion::parse("5.9.9"));
        assert!(RommVersion::parse("5.5.0-beta.10") > RommVersion::parse("5.5.0-beta.9"));
    }

    #[test]
    fn reads_capabilities() {
        let raw: Value = serde_json::json!({
            "SYSTEM": {"VERSION": "5.5.0-beta.1"},
            "METADATA_SOURCES": {"RA_API_ENABLED": true},
            "FILESYSTEM": {"TITLE_ID_EXTRACTION_ENABLED": true},
            "FRONTEND": {"DISABLE_USERPASS_LOGIN": null},
            "OIDC": {"ENABLED": true, "PROVIDER": "Authelia"},
            "DEVICE_INSTALL": {"ENABLED": true},
            "SAVE_SYNC": {"SNAPSHOT_RETENTION": 10, "SNAPSHOT_BRANCH_LIFETIME_DAYS": 30},
            "NEW_SECTION": {"X": 1}
        });
        let info = ServerInfo::from_json(raw).unwrap();
        assert!(
            info.save_sync_v2 && info.ra_enabled && info.oidc_enabled && info.title_id_extraction
        );
        assert!(!info.password_login_disabled);
        assert_eq!(info.oidc_provider.as_deref(), Some("Authelia"));
        assert_eq!(info.snapshot_retention, Some(10));
        assert!(info.supports_rom_ids_filter());
        info.ensure_supported().unwrap();

        let old =
            ServerInfo::from_json(serde_json::json!({"SYSTEM": {"VERSION": "5.3.1"}})).unwrap();
        assert!(!old.save_sync_v2 && !old.supports_rom_ids_filter());
        assert!(matches!(
            old.ensure_supported(),
            Err(RommError::UnsupportedVersion { .. })
        ));

        assert!(matches!(
            ServerInfo::from_json(serde_json::json!({"hello": "world"})),
            Err(RommError::NotRomm)
        ));
    }
}
