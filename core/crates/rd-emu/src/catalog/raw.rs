//! The catalog files as written (`data/catalog/README.md` documents every field).
//! Unknown keys are errors. Fields that take several shapes (`args` entries,
//! `extras` values, capability flags) are read as JSON values and checked by hand
//! in `validate`, which gives clearer messages than serde's untagged enums.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawPlatform {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub multi_disc: bool,
    pub players: Vec<RawPlayerEntry>,
    #[serde(default)]
    pub bios: Vec<RawBios>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawPlayerEntry {
    pub player: String,
    #[serde(default)]
    pub core: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawBios {
    pub file: String,
    pub md5: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawEmulator {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub homepage: Option<String>,
    pub save_label: String,
    pub save_profile: String,
    #[serde(default)]
    pub save_extension: Option<String>,
    #[serde(default)]
    pub cores: BTreeMap<String, RawCore>,
    #[serde(default)]
    pub android: Option<RawAndroid>,
    #[serde(default)]
    pub windows: Option<RawDesktop>,
    #[serde(default)]
    pub macos: Option<RawDesktop>,
    #[serde(default)]
    pub linux: Option<RawDesktop>,
    #[serde(default)]
    pub session_overrides: Option<RawSessionOverrides>,
    pub capabilities: RawCapabilities,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawCore {
    pub name: String,
    #[serde(default)]
    pub accepts_archives: Option<bool>,
    #[serde(default)]
    pub wants_m3u: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawAndroid {
    pub packages: Vec<String>,
    #[serde(default)]
    pub activity: Option<String>,
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub data: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub extras: BTreeMap<String, Value>,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub config_files: Vec<String>,
    #[serde(default)]
    pub default_dirs: Option<RawDefaultDirs>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawDesktop {
    #[serde(default)]
    pub executables: Vec<String>,
    #[serde(default)]
    pub path_names: Vec<String>,
    #[serde(default)]
    pub flatpak: Option<String>,
    pub args: Vec<Value>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub config_files: Vec<String>,
    #[serde(default)]
    pub cores_dirs: Vec<String>,
    #[serde(default)]
    pub default_dirs: Option<RawDefaultDirs>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawDefaultDirs {
    #[serde(default)]
    pub saves: Option<String>,
    #[serde(default)]
    pub states: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawSessionOverrides {
    pub format: String,
    pub when: String,
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawCapabilities {
    pub accepts_archives: Value,
    pub wants_m3u: Value,
    pub display_selection: BTreeMap<String, String>,
    #[serde(default)]
    pub draws_both_screens: bool,
    #[serde(default)]
    pub movable_while_running: bool,
    #[serde(default = "yes")]
    pub resumes: bool,
}

fn yes() -> bool {
    true
}
