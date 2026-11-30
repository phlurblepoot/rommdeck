//! RetroArch: `retroarch.cfg` parsing and where it keeps a game's saves and states
//! (design 03 §3.5).
//!
//! The rules follow RetroArch's own (`runloop_path_set_redirect` in `runloop.c`):
//!
//! 1. The base folder is `savefile_directory` (`savestate_directory` for states).
//!    When `savefiles_in_content_dir` is on, or the folder is unset, it is the
//!    folder holding the content instead.
//! 2. With `sort_savefiles_by_content_enable`, the content folder's *name* is added.
//! 3. With `sort_savefiles_enable`, the core's *name* is added (`Snes9x`, `mGBA`: the
//!    libretro `corename`, not the core id).
//! 4. The file is `<content stem>.srm`, plus `<content stem>.rtc` for cores with a
//!    real-time clock. States are `<stem>.state`, `<stem>.state<N>` and
//!    `<stem>.state.auto`, each with an optional `.png` thumbnail.
//!
//! "Unset" covers an empty value and RetroArch's `default`. When the config leaves a
//! folder unset, the catalog's `default_dirs` (RetroArch's built-in default for that
//! OS) is used before falling back to the content folder. A flag the config leaves
//! out (or no config at all) takes RetroArch's own default from `config.def.h`:
//! since RetroArch 1.16, saves and states are sorted into a folder per core.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Values of a `retroarch.cfg` (or a core `.info` file, which has the same format).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RetroArchConfig {
    values: HashMap<String, String>,
    paths: PathContext,
}

/// How relative paths in a config are resolved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathContext {
    /// The folder holding the config file.
    pub config_dir: Option<PathBuf>,
    /// RetroArch's application folder, which a leading `:` stands for. On Windows
    /// it is where `retroarch.exe` and (normally) `retroarch.cfg` live. When
    /// `None`, the config folder is used.
    pub app_dir: Option<PathBuf>,
    /// The user's home, which a leading `~` stands for.
    pub home: Option<PathBuf>,
}

/// The settings that decide where saves and states go.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveSettings {
    pub savefile_directory: Option<PathBuf>,
    pub savestate_directory: Option<PathBuf>,
    pub savefiles_in_content_dir: bool,
    pub savestates_in_content_dir: bool,
    /// "Sort saves into folders by core name".
    pub sort_savefiles_enable: bool,
    /// "Sort saves into folders by content directory".
    pub sort_savefiles_by_content_enable: bool,
    pub sort_savestates_enable: bool,
    pub sort_savestates_by_content_enable: bool,
}

impl SaveSettings {
    /// What RetroArch does when its config does not say (`config.def.h`): no
    /// folder set, nothing kept beside the content, and saves and states sorted
    /// by core name (`DEFAULT_SORT_SAVEFILES_ENABLE` and
    /// `DEFAULT_SORT_SAVESTATES_ENABLE` are `true` since RetroArch 1.16).
    pub fn retroarch_defaults() -> Self {
        Self {
            sort_savefiles_enable: true,
            sort_savestates_enable: true,
            ..Self::default()
        }
    }
}

impl RetroArchConfig {
    /// Parses config text with RetroArch's rules: `key = "value"` or `key = value`
    /// (an unquoted value ends at whitespace), `#` comment lines, and later lines
    /// overriding earlier ones (as `--appendconfig` files do). `#include` lines are
    /// treated as comments.
    pub fn parse(text: &str) -> Self {
        let mut values = HashMap::new();
        for line in text.lines() {
            let line = line.trim_start();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some(key_end) = line.find(|c: char| c == '=' || c.is_whitespace()) else {
                continue;
            };
            let key = &line[..key_end];
            let rest = line[key_end..].trim_start();
            let Some(rest) = rest.strip_prefix('=') else {
                continue;
            };
            let rest = rest.trim_start();
            let value = if let Some(quoted) = rest.strip_prefix('"') {
                quoted.split('"').next().unwrap_or_default()
            } else {
                rest.split_whitespace().next().unwrap_or_default()
            };
            if !key.is_empty() {
                values.insert(key.to_owned(), value.to_owned());
            }
        }
        Self {
            values,
            paths: PathContext::default(),
        }
    }

    /// Reads and parses a config file; relative paths resolve against its folder.
    pub fn load(path: &Path, home: Option<&Path>) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::parse(&text).with_paths(PathContext {
            config_dir: path.parent().map(Path::to_owned),
            app_dir: None,
            home: home.map(Path::to_owned),
        }))
    }

    pub fn with_paths(mut self, paths: PathContext) -> Self {
        self.paths = paths;
        self
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// A boolean setting. RetroArch writes `"true"`/`"false"`; `1`/`0` are accepted too.
    pub fn bool(&self, key: &str) -> Option<bool> {
        match self.get(key)?.to_ascii_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        }
    }

    /// A folder setting, with `:` and `~` expanded. `None` when unset or `default`.
    pub fn dir(&self, key: &str) -> Option<PathBuf> {
        let value = self.get(key)?;
        if value.is_empty() || value == "default" {
            return None;
        }
        self.expand(value)
    }

    fn expand(&self, value: &str) -> Option<PathBuf> {
        let (base, rest) = if let Some(rest) = value.strip_prefix(':') {
            let base = self
                .paths
                .app_dir
                .as_ref()
                .or(self.paths.config_dir.as_ref())?;
            (Some(base), rest)
        } else if let Some(rest) = value.strip_prefix('~') {
            (Some(self.paths.home.as_ref()?), rest)
        } else {
            (None, value)
        };
        match base {
            None => {
                let path = PathBuf::from(value);
                // A relative path is relative to the config's folder.
                match &self.paths.config_dir {
                    Some(dir) if path.is_relative() && !looks_absolute(value) => {
                        Some(dir.join(path))
                    }
                    _ => Some(path),
                }
            }
            Some(base) => {
                let mut out = base.clone();
                // RetroArch writes `:\saves` on Windows and `:/saves` elsewhere.
                for part in rest.split(['/', '\\']).filter(|p| !p.is_empty()) {
                    out.push(part);
                }
                Some(out)
            }
        }
    }

    /// The save settings, with RetroArch's defaults for flags the config leaves out.
    pub fn save_settings(&self) -> SaveSettings {
        let d = SaveSettings::retroarch_defaults();
        let flag = |k, default| self.bool(k).unwrap_or(default);
        SaveSettings {
            savefile_directory: self.dir("savefile_directory"),
            savestate_directory: self.dir("savestate_directory"),
            savefiles_in_content_dir: flag("savefiles_in_content_dir", d.savefiles_in_content_dir),
            savestates_in_content_dir: flag(
                "savestates_in_content_dir",
                d.savestates_in_content_dir,
            ),
            sort_savefiles_enable: flag("sort_savefiles_enable", d.sort_savefiles_enable),
            sort_savefiles_by_content_enable: flag(
                "sort_savefiles_by_content_enable",
                d.sort_savefiles_by_content_enable,
            ),
            sort_savestates_enable: flag("sort_savestates_enable", d.sort_savestates_enable),
            sort_savestates_by_content_enable: flag(
                "sort_savestates_by_content_enable",
                d.sort_savestates_by_content_enable,
            ),
        }
    }

    /// The cores folder (`libretro_directory`).
    pub fn cores_dir(&self) -> Option<PathBuf> {
        self.dir("libretro_directory")
    }

    /// The core info folder (`libretro_info_path`).
    pub fn info_dir(&self) -> Option<PathBuf> {
        self.dir("libretro_info_path")
    }

    /// The BIOS folder (`system_directory`).
    pub fn system_dir(&self) -> Option<PathBuf> {
        self.dir("system_directory")
    }
}

/// A Windows drive path (`C:/x`, `C:\x`) is absolute even when read on another OS.
fn looks_absolute(value: &str) -> bool {
    let b = value.as_bytes();
    value.starts_with('/')
        || value.starts_with('\\')
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'/' | b'\\'))
}

/// Saves or states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Save,
    State,
}

/// The folder RetroArch writes a game's saves or states to.
///
/// - `content`: the file RetroArch was given (the `.m3u` for a playlist launch).
/// - `default_dir`: the catalog's default folder for this OS, used when the config leaves it unset.
/// - `core_name`: the libretro core name (`Snes9x`).
pub fn content_dir_for(
    settings: &SaveSettings,
    kind: Kind,
    default_dir: Option<&Path>,
    content: &Path,
    core_name: &str,
) -> PathBuf {
    let (dir, in_content, by_core, by_content) = match kind {
        Kind::Save => (
            settings.savefile_directory.as_deref(),
            settings.savefiles_in_content_dir,
            settings.sort_savefiles_enable,
            settings.sort_savefiles_by_content_enable,
        ),
        Kind::State => (
            settings.savestate_directory.as_deref(),
            settings.savestates_in_content_dir,
            settings.sort_savestates_enable,
            settings.sort_savestates_by_content_enable,
        ),
    };
    let content_dir = content.parent().unwrap_or(Path::new(""));
    let mut out = match dir.or(default_dir) {
        Some(dir) if !in_content => dir.to_owned(),
        _ => content_dir.to_owned(),
    };
    if by_content && let Some(name) = content_dir.file_name() {
        out.push(name);
    }
    if by_core && !core_name.is_empty() {
        out.push(core_name);
    }
    out
}

/// The content's name without its last extension, as RetroArch names saves.
pub fn content_stem(content: &Path) -> String {
    content
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// A game's save files: the main file and companions that belong to the same unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveUnit {
    pub dir: PathBuf,
    /// `<dir>/<stem>.srm`.
    pub primary: PathBuf,
    /// Files that belong with it when present (`<stem>.rtc`).
    pub companions: Vec<PathBuf>,
}

/// Where a game's save states are and how they are named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateLocation {
    pub dir: PathBuf,
    pub stem: String,
}

/// What a file in the state folder is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StateFile {
    /// `.state` (slot 0) or `.state<N>`.
    Slot(u32),
    /// `.state.auto`.
    Auto,
    /// The `.png` thumbnail of a slot.
    SlotThumbnail(u32),
    AutoThumbnail,
}

impl StateLocation {
    /// What `file_name` is for this game, or `None` when it belongs to another game.
    /// Matching is exact: `Game.state` is not `Game [Hack].state`'s.
    pub fn classify(&self, file_name: &str) -> Option<StateFile> {
        let rest = file_name.strip_prefix(&self.stem)?.strip_prefix(".state")?;
        let (rest, thumbnail) = match rest.strip_suffix(".png") {
            Some(r) => (r, true),
            None => (rest, false),
        };
        let kind = match rest {
            "" => StateFile::Slot(0),
            ".auto" => StateFile::Auto,
            digits if digits.chars().all(|c| c.is_ascii_digit()) => {
                StateFile::Slot(digits.parse().ok()?)
            }
            _ => return None,
        };
        Some(match (kind, thumbnail) {
            (StateFile::Slot(n), true) => StateFile::SlotThumbnail(n),
            (StateFile::Auto, true) => StateFile::AutoThumbnail,
            (k, _) => k,
        })
    }

    /// The game's state files that exist, sorted by kind.
    pub fn list(&self) -> std::io::Result<Vec<(StateFile, PathBuf)>> {
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry?;
            if let Some(kind) = self.classify(&entry.file_name().to_string_lossy()) {
                out.push((kind, entry.path()));
            }
        }
        out.sort();
        Ok(out)
    }
}

/// A game's save unit under RetroArch's rules.
pub fn save_unit(
    settings: &SaveSettings,
    default_dir: Option<&Path>,
    content: &Path,
    core_name: &str,
) -> SaveUnit {
    let dir = content_dir_for(settings, Kind::Save, default_dir, content, core_name);
    let stem = content_stem(content);
    SaveUnit {
        primary: dir.join(format!("{stem}.srm")),
        companions: vec![dir.join(format!("{stem}.rtc"))],
        dir,
    }
}

/// A game's save-state location under RetroArch's rules.
pub fn state_location(
    settings: &SaveSettings,
    default_dir: Option<&Path>,
    content: &Path,
    core_name: &str,
) -> StateLocation {
    StateLocation {
        dir: content_dir_for(settings, Kind::State, default_dir, content, core_name),
        stem: content_stem(content),
    }
}

/// The core name from a core's `.info` file (`<info dir>/<core>_libretro.info`), if present.
pub fn info_core_name(info_text: &str) -> Option<String> {
    RetroArchConfig::parse(info_text)
        .get("corename")
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
}

/// The `.info` file name of a core.
pub fn info_file_name(core_id: &str) -> String {
    format!("{core_id}_libretro.info")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CFG: &str = r#"
# RetroArch config
savefile_directory = "~/.config/retroarch/saves"
savestate_directory = ":/states"
   libretro_directory="/usr/lib/libretro"
system_directory = default
video_fullscreen = true   # trailing words are ignored
savefiles_in_content_dir = "false"
sort_savefiles_enable = "true"
empty_value = ""
#include "other.cfg"
sort_savefiles_enable = "false"
"#;

    fn cfg() -> RetroArchConfig {
        RetroArchConfig::parse(CFG).with_paths(PathContext {
            config_dir: Some("/home/u/.config/retroarch".into()),
            app_dir: None,
            home: Some("/home/u".into()),
        })
    }

    #[test]
    fn parses_values() {
        let c = cfg();
        assert_eq!(c.get("libretro_directory"), Some("/usr/lib/libretro"));
        assert_eq!(c.get("video_fullscreen"), Some("true"));
        assert_eq!(c.bool("video_fullscreen"), Some(true));
        assert_eq!(c.get("empty_value"), Some(""));
        // A later line wins.
        assert_eq!(c.bool("sort_savefiles_enable"), Some(false));
        assert_eq!(c.get("#include"), None);
    }

    #[test]
    fn expands_folders() {
        let c = cfg();
        assert_eq!(
            c.dir("savefile_directory"),
            Some("/home/u/.config/retroarch/saves".into())
        );
        assert_eq!(
            c.dir("savestate_directory"),
            Some("/home/u/.config/retroarch/states".into())
        );
        assert_eq!(c.system_dir(), None, "`default` means unset");
        assert_eq!(c.dir("empty_value"), None);
        assert_eq!(c.cores_dir(), Some("/usr/lib/libretro".into()));
    }

    #[test]
    fn colon_paths_use_the_application_folder() {
        let c =
            RetroArchConfig::parse(r#"savefile_directory = ":\saves""#).with_paths(PathContext {
                config_dir: Some("/cfg".into()),
                app_dir: Some("/opt/RetroArch".into()),
                home: None,
            });
        assert_eq!(
            c.dir("savefile_directory"),
            Some("/opt/RetroArch/saves".into())
        );
        let without_app = RetroArchConfig::parse(r#"savefile_directory = ":\saves\sub""#)
            .with_paths(PathContext {
                config_dir: Some("/cfg".into()),
                ..Default::default()
            });
        assert_eq!(
            without_app.dir("savefile_directory"),
            Some("/cfg/saves/sub".into())
        );
    }

    #[test]
    fn windows_drive_paths_stay_absolute() {
        let c =
            RetroArchConfig::parse(r#"savefile_directory = "D:\Saves""#).with_paths(PathContext {
                config_dir: Some("/cfg".into()),
                ..Default::default()
            });
        assert_eq!(
            c.dir("savefile_directory"),
            Some(PathBuf::from(r"D:\Saves"))
        );
    }

    #[test]
    fn reads_the_save_settings() {
        let text = r#"
savefile_directory = "/saves"
savestate_directory = "/states"
savefiles_in_content_dir = "false"
savestates_in_content_dir = "true"
sort_savefiles_enable = "true"
sort_savefiles_by_content_enable = "false"
sort_savestates_enable = "false"
sort_savestates_by_content_enable = "true"
"#;
        assert_eq!(
            RetroArchConfig::parse(text).save_settings(),
            SaveSettings {
                savefile_directory: Some("/saves".into()),
                savestate_directory: Some("/states".into()),
                savefiles_in_content_dir: false,
                savestates_in_content_dir: true,
                sort_savefiles_enable: true,
                sort_savefiles_by_content_enable: false,
                sort_savestates_enable: false,
                sort_savestates_by_content_enable: true,
            }
        );
        assert_eq!(
            RetroArchConfig::parse("").save_settings(),
            SaveSettings::retroarch_defaults()
        );
    }

    /// A flag the config leaves out takes RetroArch's default (`config.def.h`):
    /// sort by core is on since 1.16, everything else is off.
    #[test]
    fn missing_flags_take_retroarch_defaults() {
        let rows: [(&str, bool, bool, bool, bool); 5] = [
            // (config, sort saves by core, sort states by core, by content, in content dir)
            ("", true, true, false, false),
            (
                "sort_savefiles_enable = \"false\"",
                false,
                true,
                false,
                false,
            ),
            (
                "sort_savestates_enable = \"false\"",
                true,
                false,
                false,
                false,
            ),
            (
                "sort_savefiles_by_content_enable = \"true\"",
                true,
                true,
                true,
                false,
            ),
            (
                "savefiles_in_content_dir = \"true\"",
                true,
                true,
                false,
                true,
            ),
        ];
        for (text, by_core, states_by_core, by_content, in_content) in rows {
            let s = RetroArchConfig::parse(text).save_settings();
            assert_eq!(
                (
                    s.sort_savefiles_enable,
                    s.sort_savestates_enable,
                    s.sort_savefiles_by_content_enable,
                    s.savefiles_in_content_dir
                ),
                (by_core, states_by_core, by_content, in_content),
                "{text:?}"
            );
        }
    }

    /// RetroArch's own Windows layout (`frontend_win32_env_get`, a fresh
    /// `retroarch.cfg`): a zipped SNES game loaded with Snes9x saves to
    /// `<RetroArch>\saves\Snes9x\<zip stem>.srm`.
    #[test]
    fn windows_default_layout_files_a_zip_under_the_core_folder() {
        let text = "savefile_directory = \":\\saves\"\r\nsort_savefiles_enable = \"true\"\r\n";
        let c = RetroArchConfig::parse(text).with_paths(PathContext {
            config_dir: Some("C:/RetroArch-Win64".into()),
            app_dir: Some("C:/RetroArch-Win64".into()),
            home: None,
        });
        let unit = save_unit(
            &c.save_settings(),
            None,
            Path::new("C:/Games/snes/Sky Garden (USA) (Rev 1).zip"),
            "Snes9x",
        );
        let want = PathBuf::from("C:/RetroArch-Win64")
            .join("saves")
            .join("Snes9x")
            .join("Sky Garden (USA) (Rev 1).srm");
        assert_eq!(unit.primary, want);
    }

    const CONTENT: &str = "/roms/Super Nintendo/Chrono Trigger (USA).sfc";

    /// Every combination of (in content dir, by content, by core), for saves and for states.
    #[test]
    fn save_and_state_folders_for_every_sort_combination() {
        let rows = [
            // (in_content, by_content, by_core, expected folder)
            (false, false, false, "/ra/X"),
            (false, false, true, "/ra/X/Snes9x"),
            (false, true, false, "/ra/X/Super Nintendo"),
            (false, true, true, "/ra/X/Super Nintendo/Snes9x"),
            (true, false, false, "/roms/Super Nintendo"),
            (true, false, true, "/roms/Super Nintendo/Snes9x"),
            (true, true, false, "/roms/Super Nintendo/Super Nintendo"),
            (
                true,
                true,
                true,
                "/roms/Super Nintendo/Super Nintendo/Snes9x",
            ),
        ];
        for kind in [Kind::Save, Kind::State] {
            for (in_content, by_content, by_core, want) in rows {
                let mut s = SaveSettings::default();
                match kind {
                    Kind::Save => {
                        s.savefile_directory = Some("/ra/saves".into());
                        s.savefiles_in_content_dir = in_content;
                        s.sort_savefiles_by_content_enable = by_content;
                        s.sort_savefiles_enable = by_core;
                        // The other kind's flags must not matter.
                        s.sort_savestates_enable = !by_core;
                        s.savestates_in_content_dir = !in_content;
                    }
                    Kind::State => {
                        s.savestate_directory = Some("/ra/states".into());
                        s.savestates_in_content_dir = in_content;
                        s.sort_savestates_by_content_enable = by_content;
                        s.sort_savestates_enable = by_core;
                        s.sort_savefiles_enable = !by_core;
                        s.savefiles_in_content_dir = !in_content;
                    }
                }
                let base = match kind {
                    Kind::Save => "/ra/saves",
                    Kind::State => "/ra/states",
                };
                let want = PathBuf::from(want.replace("/ra/X", base));
                let got = content_dir_for(&s, kind, None, Path::new(CONTENT), "Snes9x");
                assert_eq!(
                    got, want,
                    "{kind:?} in_content={in_content} by_content={by_content} by_core={by_core}"
                );
            }
        }
    }

    #[test]
    fn unset_folders_use_the_catalog_default_then_the_content_folder() {
        let s = SaveSettings {
            sort_savefiles_enable: true,
            ..Default::default()
        };
        assert_eq!(
            content_dir_for(
                &s,
                Kind::Save,
                Some(Path::new("/home/u/.config/retroarch/saves")),
                Path::new(CONTENT),
                "Snes9x"
            ),
            PathBuf::from("/home/u/.config/retroarch/saves/Snes9x")
        );
        assert_eq!(
            content_dir_for(&s, Kind::Save, None, Path::new(CONTENT), "Snes9x"),
            PathBuf::from("/roms/Super Nintendo/Snes9x")
        );
    }

    #[test]
    fn save_unit_and_states_are_named_after_the_content() {
        let s = SaveSettings {
            savefile_directory: Some("/saves".into()),
            savestate_directory: Some("/states".into()),
            sort_savefiles_enable: true,
            sort_savestates_enable: true,
            ..Default::default()
        };
        let unit = save_unit(
            &s,
            None,
            Path::new("/roms/psx/Game (Disc 1).m3u"),
            "SwanStation",
        );
        assert_eq!(
            unit.primary,
            PathBuf::from("/saves/SwanStation/Game (Disc 1).srm")
        );
        assert_eq!(
            unit.companions,
            vec![PathBuf::from("/saves/SwanStation/Game (Disc 1).rtc")]
        );
        let states = state_location(
            &s,
            None,
            Path::new("/roms/psx/Game (Disc 1).m3u"),
            "SwanStation",
        );
        assert_eq!(states.dir, PathBuf::from("/states/SwanStation"));
        assert_eq!(states.stem, "Game (Disc 1)");
    }

    #[test]
    fn classifies_state_files_exactly() {
        let loc = StateLocation {
            dir: "/states".into(),
            stem: "Game".into(),
        };
        for (name, want) in [
            ("Game.state", Some(StateFile::Slot(0))),
            ("Game.state1", Some(StateFile::Slot(1))),
            ("Game.state12", Some(StateFile::Slot(12))),
            ("Game.state.auto", Some(StateFile::Auto)),
            ("Game.state.png", Some(StateFile::SlotThumbnail(0))),
            ("Game.state3.png", Some(StateFile::SlotThumbnail(3))),
            ("Game.state.auto.png", Some(StateFile::AutoThumbnail)),
            ("Game [Hack].state", None),
            ("Game.srm", None),
            ("Game.statex", None),
            ("Game2.state", None),
        ] {
            assert_eq!(loc.classify(name), want, "{name}");
        }
    }

    #[test]
    fn lists_state_files_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        for f in [
            "Game.state",
            "Game.state2",
            "Game.state.auto",
            "Other.state",
            "Game.srm",
        ] {
            std::fs::write(dir.path().join(f), b"x").unwrap();
        }
        let loc = StateLocation {
            dir: dir.path().into(),
            stem: "Game".into(),
        };
        let kinds: Vec<StateFile> = loc.list().unwrap().into_iter().map(|(k, _)| k).collect();
        assert_eq!(
            kinds,
            [StateFile::Slot(0), StateFile::Slot(2), StateFile::Auto]
        );
        let missing = StateLocation {
            dir: dir.path().join("nope"),
            stem: "Game".into(),
        };
        assert!(missing.list().unwrap().is_empty());
    }

    #[test]
    fn reads_core_names_from_info_files() {
        let info =
            "display_name = \"Nintendo - SNES / SFC (Snes9x - Current)\"\ncorename = \"Snes9x\"\n";
        assert_eq!(info_core_name(info), Some("Snes9x".into()));
        assert_eq!(info_core_name("corename = \"\""), None);
        assert_eq!(info_file_name("snes9x"), "snes9x_libretro.info");
    }
}
