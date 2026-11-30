//! The emulator catalog (design 04 §4.2): which players run each platform, and how
//! each emulator is found, launched and where it keeps saves.
//!
//! The catalog is data under `data/catalog/` (`platforms/*.yaml`, `emulators/*.yaml`;
//! the schema is documented in `data/catalog/README.md`). `build.rs` compiles the
//! bundled files to JSON, which is embedded in the binary. An override directory
//! with the same layout can replace bundled entries or add `custom.` players.
//!
//! Loading validates strictly and reports every problem at once: unknown keys,
//! unknown or misplaced placeholders, players naming unknown emulators or cores,
//! duplicate ids or aliases, and inconsistent capabilities.

mod raw;
mod validate;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use rd_model::Os;

use crate::player::PlayerRef;
use crate::template::{Placeholder, Template};

/// The bundled catalog, compiled from `data/catalog/` by `build.rs`.
const BUNDLE_JSON: &str = include_str!(concat!(env!("OUT_DIR"), "/catalog.json"));

/// Prefix reserved for players the user adds (only allowed in an override directory).
pub const CUSTOM_PREFIX: &str = "custom.";

/// Where a catalog file came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Bundled,
    Override,
}

/// One catalog file before validation: its path relative to the catalog root
/// (`platforms/snes.yaml`) and its parsed document.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub doc: serde_json::Value,
    pub origin: Origin,
}

/// A problem found while loading the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The catalog file, relative to the catalog root.
    pub file: String,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file, self.message)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("could not read {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("the emulator catalog is invalid:\n{}", list(.0))]
    Invalid(Vec<Problem>),
}

fn list(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(|p| format!("  - {p}"))
        .collect::<Vec<_>>()
        .join("\n")
}

impl CatalogError {
    /// The validation problems, if that is what went wrong.
    pub fn problems(&self) -> &[Problem] {
        match self {
            Self::Invalid(p) => p,
            Self::Io { .. } => &[],
        }
    }
}

/// A platform, keyed by its RomM platform slug.
#[derive(Debug, Clone, PartialEq)]
pub struct Platform {
    /// The RomM platform slug (`snes`, `psx`, `genesis`).
    pub id: String,
    pub name: String,
    /// Other names that resolve to this platform: ES-DE short names and RomM
    /// `fs_slug` folder aliases (`megadrive`, `ps`).
    pub aliases: Vec<String>,
    /// Games may come as several discs.
    pub multi_disc: bool,
    /// Players in order of preference.
    pub players: Vec<PlayerRef>,
    pub bios: Vec<BiosFile>,
}

/// A BIOS or firmware file a platform's players may need (design 04 §4.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiosFile {
    pub file: String,
    /// Lower-case hex MD5.
    pub md5: String,
    pub required: bool,
    pub description: Option<String>,
}

/// Which label a player's saves are synced under (design 03 §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveLabel {
    /// The libretro core id (RetroArch).
    Core,
    /// The catalog emulator id (standalone emulators).
    Emulator,
}

/// How a player's save files are found (design 03 §3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveProfile {
    /// From `retroarch.cfg` (design 03 §3.5).
    RetroArch,
    /// Not supported yet (standalone emulators come in Milestone 4).
    None,
}

/// A yes/no capability that may depend on the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    Yes,
    No,
    PerCore,
}

/// How a player is put on the chosen display (design 04 §4.5, 06 §6.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplaySelection {
    /// The emulator's own option, through `args` or `session_overrides`.
    ConfigOption,
    /// RommDeck moves the emulator's window after start (desktop).
    WindowMove,
    /// `ActivityOptions.setLaunchDisplayId` (Android).
    LaunchDisplay,
    /// The player cannot be placed.
    None,
}

impl DisplaySelection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ConfigOption => "config-option",
            Self::WindowMove => "window-move",
            Self::LaunchDisplay => "launch-display",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    pub accepts_archives: Flag,
    pub wants_m3u: Flag,
    /// Per OS block.
    pub display_selection: Vec<(Os, DisplaySelection)>,
    /// Draws both screens of a dual-screen system itself (06 §6.6).
    pub draws_both_screens: bool,
    /// Its window can move to another display while a game runs.
    pub movable_while_running: bool,
    /// Can resume a game it has in the background.
    pub resumes: bool,
}

/// A libretro core of a multi-core player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Core {
    /// The libretro core id (`snes9x`), also the core's file name stem.
    pub id: String,
    /// The libretro core name (`Snes9x`): RetroArch's per-core save folder.
    pub name: String,
    pub accepts_archives: Option<bool>,
    pub wants_m3u: Option<bool>,
}

/// An Android intent extra value.
#[derive(Debug, Clone, PartialEq)]
pub enum ExtraValue {
    String(Template),
    Bool(bool),
    Int(i32),
    Long(i64),
    StringArray(Vec<Template>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Extra {
    pub key: String,
    pub value: ExtraValue,
    /// Only sent when this placeholder has a value.
    pub condition: Option<Placeholder>,
}

/// Default save and state folders, used when the player's own config does not set one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DefaultDirs {
    pub saves: Option<Template>,
    pub states: Option<Template>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AndroidSpec {
    /// Package names, most preferred first.
    pub packages: Vec<String>,
    pub activity: Option<Template>,
    pub action: Option<Template>,
    pub data: Option<Template>,
    pub mime_type: Option<String>,
    pub extras: Vec<Extra>,
    pub flags: Vec<String>,
    pub config_files: Vec<Template>,
    pub default_dirs: DefaultDirs,
}

/// A desktop argument: always passed, or a group passed only when a placeholder has a value.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Plain(Template),
    Group {
        condition: Placeholder,
        args: Vec<Template>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesktopSpec {
    /// Candidate executable paths, most preferred first.
    pub executables: Vec<Template>,
    /// Executable names looked up on `PATH`.
    pub path_names: Vec<String>,
    /// Flatpak application id (Linux).
    pub flatpak: Option<String>,
    pub args: Vec<Arg>,
    pub cwd: Option<Template>,
    pub env: Vec<(String, Template)>,
    pub config_files: Vec<Template>,
    pub cores_dirs: Vec<Template>,
    pub default_dirs: DefaultDirs,
}

/// File format of the per-session override file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverrideFormat {
    /// `key = "value"` lines, for RetroArch's `--appendconfig`.
    RetroArchCfg,
}

/// When the per-session override file is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverrideWhen {
    /// Only when the launch targets a specific desktop display.
    Display,
    Always,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionOverrides {
    pub format: OverrideFormat,
    pub when: OverrideWhen,
    pub values: Vec<(String, Template)>,
}

/// Launch data for one OS.
#[derive(Debug, Clone, Copy)]
pub enum OsSpec<'a> {
    Android(&'a AndroidSpec),
    Desktop(&'a DesktopSpec),
}

/// An emulator: one launch spec per OS, capabilities and a save profile.
#[derive(Debug, Clone, PartialEq)]
pub struct Emulator {
    pub id: String,
    pub name: String,
    /// Official page, shown when no player is installed. RommDeck never downloads emulators.
    pub homepage: Option<String>,
    pub save_label: SaveLabel,
    pub save_profile: SaveProfile,
    /// Extension of the save file (`srm`), or `zip` for multi-file units.
    pub save_extension: String,
    /// Cores of a multi-core player, by id. Empty for single-core emulators.
    pub cores: BTreeMap<String, Core>,
    pub android: Option<AndroidSpec>,
    pub windows: Option<DesktopSpec>,
    pub macos: Option<DesktopSpec>,
    pub linux: Option<DesktopSpec>,
    pub session_overrides: Option<SessionOverrides>,
    pub capabilities: Capabilities,
    pub origin: Origin,
}

impl Emulator {
    pub fn os_spec(&self, os: Os) -> Option<OsSpec<'_>> {
        match os {
            Os::Android => self.android.as_ref().map(OsSpec::Android),
            Os::Windows => self.windows.as_ref().map(OsSpec::Desktop),
            Os::Macos => self.macos.as_ref().map(OsSpec::Desktop),
            Os::Linux => self.linux.as_ref().map(OsSpec::Desktop),
            Os::Ios => None,
        }
    }

    pub fn desktop(&self, os: Os) -> Option<&DesktopSpec> {
        match self.os_spec(os)? {
            OsSpec::Desktop(d) => Some(d),
            OsSpec::Android(_) => None,
        }
    }

    pub fn supports(&self, os: Os) -> bool {
        self.os_spec(os).is_some()
    }

    pub fn has_cores(&self) -> bool {
        !self.cores.is_empty()
    }

    pub fn core(&self, id: &str) -> Option<&Core> {
        self.cores.get(id)
    }

    /// Whether the player opens `.zip`/`.7z` files itself (otherwise RommDeck extracts them).
    pub fn accepts_archives(&self, core: Option<&str>) -> bool {
        self.flag(self.capabilities.accepts_archives, core, |c| {
            c.accepts_archives
        })
    }

    /// Whether multi-disc games are launched through their `.m3u` playlist.
    pub fn wants_m3u(&self, core: Option<&str>) -> bool {
        self.flag(self.capabilities.wants_m3u, core, |c| c.wants_m3u)
    }

    fn flag(&self, flag: Flag, core: Option<&str>, get: impl Fn(&Core) -> Option<bool>) -> bool {
        match flag {
            Flag::Yes => true,
            Flag::No => false,
            Flag::PerCore => core
                .and_then(|c| self.cores.get(c))
                .and_then(get)
                .unwrap_or(false),
        }
    }

    pub fn display_selection(&self, os: Os) -> DisplaySelection {
        self.capabilities
            .display_selection
            .iter()
            .find(|(o, _)| *o == os)
            .map_or(DisplaySelection::None, |(_, d)| *d)
    }
}

/// The validated catalog.
#[derive(Debug, Clone)]
pub struct Catalog {
    platforms: Vec<Platform>,
    emulators: Vec<Emulator>,
    /// Platform ids and aliases (lower case) → index into `platforms`.
    slugs: HashMap<String, usize>,
    emulator_index: HashMap<String, usize>,
}

impl Catalog {
    /// The catalog bundled in the binary. Parsed and validated once per process.
    pub fn bundled() -> Result<&'static Catalog, CatalogError> {
        static BUNDLED: OnceLock<Result<Catalog, Vec<Problem>>> = OnceLock::new();
        BUNDLED
            .get_or_init(|| Self::build(bundled_files()).map_err(|e| e.problems().to_vec()))
            .as_ref()
            .map_err(|p| CatalogError::Invalid(p.clone()))
    }

    /// The bundled catalog with the files of `override_dir` applied on top: an
    /// entry with the same id replaces the bundled one, new ids are added (user
    /// players use the `custom.` prefix). The directory has the bundled layout,
    /// `platforms/*.yaml` and `emulators/*.yaml`; missing sub-folders are fine.
    pub fn load(override_dir: Option<&Path>) -> Result<Catalog, CatalogError> {
        let mut files = bundled_files();
        if let Some(dir) = override_dir {
            files.extend(read_dir_files(dir, Origin::Override)?);
        }
        Self::build(files)
    }

    /// A catalog from YAML texts, keyed by their path relative to the catalog root
    /// (`platforms/snes.yaml`). The files are treated as an override directory, so
    /// `custom.` ids are allowed. For tests and tools.
    pub fn from_yaml(files: &[(&str, &str)]) -> Result<Catalog, CatalogError> {
        let mut parsed = Vec::new();
        let mut problems = Vec::new();
        for (path, text) in files {
            match serde_yaml_ng::from_str(text) {
                Ok(doc) => parsed.push(SourceFile {
                    path: (*path).to_owned(),
                    doc,
                    origin: Origin::Override,
                }),
                Err(e) => problems.push(Problem {
                    file: (*path).to_owned(),
                    message: format!("not valid YAML: {e}"),
                }),
            }
        }
        if !problems.is_empty() {
            return Err(CatalogError::Invalid(problems));
        }
        Self::build(parsed)
    }

    /// Validates and indexes already-parsed files. Later files replace earlier ones with the same id.
    pub fn build(files: Vec<SourceFile>) -> Result<Catalog, CatalogError> {
        validate::build(files).map_err(CatalogError::Invalid)
    }

    pub fn platforms(&self) -> &[Platform] {
        &self.platforms
    }

    pub fn emulators(&self) -> &[Emulator] {
        &self.emulators
    }

    /// The platform with this RomM slug, or with this alias. Case-insensitive.
    pub fn platform(&self, slug: &str) -> Option<&Platform> {
        self.slugs
            .get(&slug.to_ascii_lowercase())
            .map(|&i| &self.platforms[i])
    }

    pub fn emulator(&self, id: &str) -> Option<&Emulator> {
        self.emulator_index.get(id).map(|&i| &self.emulators[i])
    }

    /// The platform's players that run on `os`, in catalog order.
    pub fn players_for(&self, platform: &str, os: Os) -> Vec<&PlayerRef> {
        let Some(platform) = self.platform(platform) else {
            return Vec::new();
        };
        platform
            .players
            .iter()
            .filter(|p| self.emulator(&p.emulator).is_some_and(|e| e.supports(os)))
            .collect()
    }

    /// Whether `player` names a known emulator that runs on `os`, with a valid core.
    pub fn check_player(&self, player: &PlayerRef, os: Os) -> Result<&Emulator, String> {
        let emulator = self
            .emulator(&player.emulator)
            .ok_or_else(|| format!("unknown emulator {}", player.emulator))?;
        if !emulator.supports(os) {
            return Err(format!("{} does not run on {os:?}", emulator.id));
        }
        match (&player.core, emulator.has_cores()) {
            (Some(core), true) if emulator.core(core).is_some() => Ok(emulator),
            (Some(core), true) => Err(format!("{} has no core {core}", emulator.id)),
            (None, true) => Err(format!("{} needs a core", emulator.id)),
            (Some(_), false) => Err(format!("{} has no cores", emulator.id)),
            (None, false) => Ok(emulator),
        }
    }
}

fn bundled_files() -> Vec<SourceFile> {
    #[derive(serde::Deserialize)]
    struct Entry {
        path: String,
        doc: serde_json::Value,
    }
    let entries: Vec<Entry> =
        serde_json::from_str(BUNDLE_JSON).expect("build.rs writes a valid catalog bundle");
    entries
        .into_iter()
        .map(|e| SourceFile {
            path: e.path,
            doc: e.doc,
            origin: Origin::Bundled,
        })
        .collect()
}

/// Reads `platforms/*.yaml` and `emulators/*.yaml` (and `.yml`) under `dir`.
pub fn read_dir_files(dir: &Path, origin: Origin) -> Result<Vec<SourceFile>, CatalogError> {
    let mut files = Vec::new();
    let mut problems = Vec::new();
    for kind in ["platforms", "emulators"] {
        let sub = dir.join(kind);
        let entries = match std::fs::read_dir(&sub) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(source) => return Err(CatalogError::Io { path: sub, source }),
        };
        let mut paths = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| CatalogError::Io {
                path: sub.clone(),
                source,
            })?;
            let path = entry.path();
            let is_yaml = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e == "yaml" || e == "yml");
            if is_yaml && path.is_file() {
                paths.push(path);
            }
        }
        paths.sort();
        for path in paths {
            let rel = format!(
                "{kind}/{}",
                path.file_name().unwrap_or_default().to_string_lossy()
            );
            let text = std::fs::read_to_string(&path).map_err(|source| CatalogError::Io {
                path: path.clone(),
                source,
            })?;
            match serde_yaml_ng::from_str(&text) {
                Ok(doc) => files.push(SourceFile {
                    path: rel,
                    doc,
                    origin,
                }),
                Err(e) => problems.push(Problem {
                    file: rel,
                    message: format!("not valid YAML: {e}"),
                }),
            }
        }
    }
    if problems.is_empty() {
        Ok(files)
    } else {
        Err(CatalogError::Invalid(problems))
    }
}
