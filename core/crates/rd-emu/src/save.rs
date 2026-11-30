//! Save labels and a game's save files for a player (design 03 §3.4–3.5).
//!
//! These are plain functions; the sync engine's `SaveLocator` adapts them.

use std::path::{Path, PathBuf};

use rd_model::Lineage;

use crate::catalog::{Catalog, Emulator, SaveLabel, SaveProfile};
use crate::host::HostFs;
use crate::locations::{Discovered, core_name};
use crate::player::PlayerRef;
use crate::retroarch::{self, SaveSettings, SaveUnit, StateLocation};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SaveError {
    #[error("unknown emulator {0}")]
    UnknownEmulator(String),
    #[error("{0} needs a core")]
    NeedsCore(String),
    #[error("{emulator} has no core {core}")]
    UnknownCore { emulator: String, core: String },
    #[error("RommDeck cannot find {0}'s saves yet")]
    NoSaveProfile(String),
}

fn resolve<'a>(catalog: &'a Catalog, player: &PlayerRef) -> Result<&'a Emulator, SaveError> {
    catalog
        .emulator(&player.emulator)
        .ok_or_else(|| SaveError::UnknownEmulator(player.emulator.clone()))
}

fn core_id<'p>(emulator: &Emulator, player: &'p PlayerRef) -> Result<&'p str, SaveError> {
    let core = player
        .core
        .as_deref()
        .ok_or_else(|| SaveError::NeedsCore(emulator.id.clone()))?;
    if emulator.core(core).is_none() {
        return Err(SaveError::UnknownCore {
            emulator: emulator.id.clone(),
            core: core.to_owned(),
        });
    }
    Ok(core)
}

/// The lineage a player's saves sync under: RetroArch's label is the libretro core
/// id (`snes9x`), a standalone emulator's is its catalog id. The extension is the
/// save file's (`srm`), the same on every device and OS.
pub fn save_label(catalog: &Catalog, player: &PlayerRef) -> Result<Lineage, SaveError> {
    let emulator = resolve(catalog, player)?;
    let label = match emulator.save_label {
        SaveLabel::Core => core_id(emulator, player)?.to_owned(),
        SaveLabel::Emulator => emulator.id.clone(),
    };
    Ok(Lineage {
        emulator: label,
        ext: emulator.save_extension.clone(),
    })
}

/// What the save profile needs from the player's install.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveContext {
    pub settings: SaveSettings,
    pub default_saves: Option<PathBuf>,
    pub default_states: Option<PathBuf>,
    /// Folder of core `.info` files, for core names (desktop).
    pub info_dir: Option<PathBuf>,
}

impl SaveContext {
    /// Without a readable config, RetroArch's own defaults apply.
    pub fn from_discovered(d: &Discovered) -> Self {
        Self {
            settings: d
                .config
                .as_ref()
                .map(retroarch::RetroArchConfig::save_settings)
                .unwrap_or_else(SaveSettings::retroarch_defaults),
            default_saves: d.locations.default_saves.clone(),
            default_states: d.locations.default_states.clone(),
            info_dir: d.locations.info_dir.clone(),
        }
    }
}

/// A game's save unit and state files for a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameSaveFiles {
    pub lineage: Lineage,
    pub unit: SaveUnit,
    pub states: StateLocation,
}

/// Where `player` keeps the saves and states of the game it opened as `content`
/// (the launch plan's `content`, which is the `.m3u` for a playlist launch).
pub fn game_save_files(
    catalog: &Catalog,
    player: &PlayerRef,
    content: &Path,
    ctx: &SaveContext,
    fs: &dyn HostFs,
) -> Result<GameSaveFiles, SaveError> {
    let emulator = resolve(catalog, player)?;
    let lineage = save_label(catalog, player)?;
    match emulator.save_profile {
        SaveProfile::RetroArch => {
            let core = core_id(emulator, player)?;
            let name = core_name(emulator, core, ctx.info_dir.as_deref(), fs)
                .unwrap_or_else(|| core.to_owned());
            Ok(GameSaveFiles {
                lineage,
                unit: retroarch::save_unit(
                    &ctx.settings,
                    ctx.default_saves.as_deref(),
                    content,
                    &name,
                ),
                states: retroarch::state_location(
                    &ctx.settings,
                    ctx.default_states.as_deref(),
                    content,
                    &name,
                ),
            })
        }
        SaveProfile::None => Err(SaveError::NoSaveProfile(emulator.id.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::MemFs;

    fn catalog() -> &'static Catalog {
        Catalog::bundled().unwrap()
    }

    fn p(s: &str) -> PlayerRef {
        s.parse().unwrap()
    }

    #[test]
    fn labels_follow_design_03() {
        for (player, emulator, ext) in [
            ("retroarch:snes9x", "snes9x", "srm"),
            ("retroarch:mednafen_psx_hw", "mednafen_psx_hw", "srm"),
            ("retroarch:mupen64plus_next", "mupen64plus_next", "srm"),
            ("melonds", "melonds", "sav"),
            ("mupen64plus_fz", "mupen64plus_fz", "zip"),
        ] {
            assert_eq!(
                save_label(catalog(), &p(player)).unwrap(),
                Lineage {
                    emulator: emulator.into(),
                    ext: ext.into()
                },
                "{player}"
            );
        }
        assert_eq!(
            save_label(catalog(), &p("retroarch")),
            Err(SaveError::NeedsCore("retroarch".into()))
        );
        assert!(matches!(
            save_label(catalog(), &p("retroarch:nope")),
            Err(SaveError::UnknownCore { .. })
        ));
        assert!(matches!(
            save_label(catalog(), &p("nope")),
            Err(SaveError::UnknownEmulator(_))
        ));
    }

    #[test]
    fn retroarch_save_files_use_the_core_name_folder() {
        let ctx = SaveContext {
            settings: SaveSettings {
                savefile_directory: Some("/ra/saves".into()),
                savestate_directory: Some("/ra/states".into()),
                sort_savefiles_enable: true,
                sort_savestates_enable: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let files = game_save_files(
            catalog(),
            &p("retroarch:mgba"),
            Path::new("/roms/gba/Advance Game (USA).gba"),
            &ctx,
            &MemFs::new(),
        )
        .unwrap();
        assert_eq!(files.lineage.emulator, "mgba");
        assert_eq!(
            files.unit.primary,
            PathBuf::from("/ra/saves/mGBA/Advance Game (USA).srm")
        );
        assert_eq!(files.states.dir, PathBuf::from("/ra/states/mGBA"));
    }

    /// No config found: RetroArch's defaults, so the catalog's default save
    /// folder with the core folder below it.
    #[test]
    fn without_a_config_retroarch_defaults_apply() {
        let d = Discovered {
            locations: crate::locations::Locations {
                default_saves: Some("/home/u/.config/retroarch/saves".into()),
                default_states: Some("/home/u/.config/retroarch/states".into()),
                ..Default::default()
            },
            config: None,
        };
        let ctx = SaveContext::from_discovered(&d);
        assert_eq!(ctx.settings, SaveSettings::retroarch_defaults());
        let files = game_save_files(
            catalog(),
            &p("retroarch:snes9x"),
            Path::new("/roms/snes/Sky Garden (USA).zip"),
            &ctx,
            &MemFs::new(),
        )
        .unwrap();
        assert_eq!(
            files.unit.primary,
            PathBuf::from("/home/u/.config/retroarch/saves/Snes9x/Sky Garden (USA).srm")
        );
        assert_eq!(
            files.states.dir,
            PathBuf::from("/home/u/.config/retroarch/states/Snes9x")
        );
    }

    #[test]
    fn standalone_players_have_no_save_profile_yet() {
        let err = game_save_files(
            catalog(),
            &p("melonds"),
            Path::new("/roms/nds/x.nds"),
            &SaveContext::default(),
            &MemFs::new(),
        )
        .unwrap_err();
        assert_eq!(err, SaveError::NoSaveProfile("melonds".into()));
    }
}
