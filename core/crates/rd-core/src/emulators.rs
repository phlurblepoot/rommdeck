//! Emulators on this device (design 04 §4.3): detection at start, manual
//! locations ("Browse…"), choosing the player for a game, and setup issues
//! such as a RetroArch save folder RommDeck cannot read.
//!
//! [`EmuEnv`] is shared by the launch pipeline and the save locator, so both
//! resolve a game's player, install and content file the same way.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use rd_db::rusqlite::Connection;
use rd_emu::catalog::{Emulator, SaveProfile};
use rd_emu::detect::{self, DetectedInstall, EmulatorInstall, InstallLocation};
use rd_emu::host::{HostEnv, HostFs};
use rd_emu::locations::{self, Discovered};
use rd_emu::player::{self, PlayerRef};
use rd_emu::save::SaveContext;
use rd_emu::{Catalog, GameFiles, select_player};
use rd_model::{Os, ServerId};
use rd_platform::PackageQuery;

use crate::error::{CoreError, Result};
use crate::library::GameInfo;
use crate::views::EmulatorView;

/// What resolving and launching need to know about emulators here.
pub struct EmuEnv {
    pub os: Os,
    pub catalog: Arc<Catalog>,
    pub host: HostEnv,
    pub fs: Arc<dyn HostFs>,
}

/// The player chosen for a game, with its install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub player: PlayerRef,
    pub install: EmulatorInstall,
}

/// Why no player could be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoPlayer {
    /// The catalog has no players for the platform.
    UnknownPlatform,
    /// None of the platform's players is installed.
    NotInstalled,
}

impl EmuEnv {
    pub fn installs(&self, conn: &Connection) -> Result<Vec<EmulatorInstall>> {
        Ok(detect::load_installs(conn, self.os)?)
    }

    /// The catalog platform id of a RomM platform (slug, else folder name).
    pub fn platform_id(&self, game: &GameInfo) -> Option<String> {
        self.catalog
            .platform(&game.platform_slug)
            .or_else(|| self.catalog.platform(&game.platform_fs_slug))
            .map(|p| p.id.clone())
    }

    /// Design 04 §4.3: the per-game choice, the per-platform default, then
    /// the first installed player in catalog order.
    pub fn choose(
        &self,
        conn: &Connection,
        server: ServerId,
        game: &GameInfo,
    ) -> Result<std::result::Result<Chosen, NoPlayer>> {
        let Some(platform) = self.platform_id(game) else {
            return Ok(Err(NoPlayer::UnknownPlatform));
        };
        let prefs = player::load_preferences(conn, server, &platform, game.id)?;
        let installs = self.installs(conn)?;
        let Some(selected) = select_player(&self.catalog, self.os, &platform, &prefs, &installs)
        else {
            return Ok(Err(NoPlayer::NotInstalled));
        };
        let install = installs
            .into_iter()
            .find(|i| i.id == selected.player.emulator)
            .ok_or(CoreError::Internal(
                "the chosen player has no install".into(),
            ))?;
        Ok(Ok(Chosen {
            player: selected.player,
            install,
        }))
    }

    /// A named player (from a session row) with its install, if it is still installed.
    pub fn named(&self, conn: &Connection, player_id: &str) -> Result<Option<Chosen>> {
        let Ok(player) = player_id.parse::<PlayerRef>() else {
            return Ok(None);
        };
        Ok(self
            .installs(conn)?
            .into_iter()
            .find(|i| i.id == player.emulator)
            .map(|install| Chosen { player, install }))
    }

    pub fn emulator(&self, id: &str) -> Option<&Emulator> {
        self.catalog.emulator(id)
    }

    /// The player's config, cores and save folders on this machine.
    pub fn discover(&self, emulator: &Emulator, install: &InstallLocation) -> Discovered {
        locations::discover(emulator, install, &self.host, self.fs.as_ref())
    }

    /// The file the player opens: the `.m3u` when it wants one and the game has one.
    pub fn content(&self, player: &PlayerRef, files: &GameFiles) -> PathBuf {
        let wants_m3u = self
            .catalog
            .emulator(&player.emulator)
            .is_some_and(|e| e.wants_m3u(player.core.as_deref()));
        match (&files.m3u, wants_m3u) {
            (Some(m3u), true) => m3u.clone(),
            _ => files.rom.clone(),
        }
    }

    // ---------------------------------------------------------- detection

    /// Finds the catalog's emulators on this device.
    pub fn detect(&self, packages: Option<&dyn PackageQuery>) -> Result<Vec<DetectedInstall>> {
        match self.os {
            Os::Android => match packages {
                Some(q) => detect::detect_android(&self.catalog, q).map_err(CoreError::platform),
                None => Ok(Vec::new()),
            },
            _ => Ok(detect::detect_desktop(
                &self.catalog,
                &self.host,
                self.fs.as_ref(),
            )),
        }
    }

    /// Detects and stores the result (rows the user added are kept).
    pub fn rescan(&self, conn: &mut Connection, packages: Option<&dyn PackageQuery>) -> Result<()> {
        let found = self.detect(packages)?;
        detect::store_detected(conn, &found, Utc::now())?;
        Ok(())
    }

    /// Records an install chosen by hand: an executable path (desktop),
    /// `flatpak:<app id>` (Linux) or a package name (Android).
    pub fn set_location(
        &self,
        conn: &Connection,
        emulator_id: &str,
        location: &str,
        packages: Option<&dyn PackageQuery>,
    ) -> Result<()> {
        let emulator = self
            .catalog
            .emulator(emulator_id)
            .ok_or_else(|| CoreError::Invalid(format!("unknown emulator {emulator_id}")))?;
        if !emulator.supports(self.os) {
            return Err(CoreError::Invalid(format!(
                "{} does not run on this device",
                emulator.name
            )));
        }
        let location = location.trim();
        if location.is_empty() {
            detect::remove_install(conn, emulator_id)?;
            return Ok(());
        }
        let loc = InstallLocation::from_db(location, self.os);
        match &loc {
            InstallLocation::Executable(p) if !self.fs.is_file(p) => {
                return Err(CoreError::Invalid(format!("{} is not a file", p.display())));
            }
            InstallLocation::AndroidPackage(pkg) => {
                if let Some(q) = packages {
                    let installed = q
                        .installed(std::slice::from_ref(pkg))
                        .map_err(CoreError::platform)?;
                    if installed.is_empty() {
                        return Err(CoreError::Invalid(format!("{pkg} is not installed")));
                    }
                }
            }
            _ => {}
        }
        detect::set_manual_install(conn, emulator_id, &loc, Utc::now())?;
        Ok(())
    }

    // ------------------------------------------------------------- issues

    /// Setup problems of an installed player that stop save sync.
    pub fn issues(&self, emulator: &Emulator, install: &InstallLocation) -> Vec<String> {
        if emulator.save_profile != SaveProfile::RetroArch {
            return Vec::new();
        }
        let d = self.discover(emulator, install);
        let ctx = SaveContext::from_discovered(&d);
        let mut issues = Vec::new();
        let name = &emulator.name;
        if d.config.is_none()
            && let Some(cfg) = d.locations.config_file.as_ref().filter(|p| p.is_file())
        {
            issues.push(format!(
                "{name}'s settings file {} can't be read",
                cfg.display()
            ));
        }
        let save_dir = ctx
            .settings
            .savefile_directory
            .clone()
            .or(ctx.default_saves);
        match save_dir {
            None if !ctx.settings.savefiles_in_content_dir && d.config.is_none() => {
                issues.push(format!(
                    "{name}'s save folder is unknown: RommDeck could not find its settings"
                ));
            }
            None => {}
            Some(dir) => {
                if self.os == Os::Android && is_android_private(&dir) {
                    issues.push(format!(
                        "{name} keeps saves in {}, which other apps can't read. In {name}, set \
                         Settings → Directory → Save Files to a shared folder such as \
                         /storage/emulated/0/RetroArch/saves",
                        dir.display()
                    ));
                } else if let Some(reason) = unreadable(&dir) {
                    issues.push(format!("{name}'s save folder can't be read ({reason})"));
                }
            }
        }
        issues
    }

    /// Every emulator of the catalog that runs here, installed or not.
    pub fn views(&self, installs: &[EmulatorInstall]) -> Vec<EmulatorView> {
        let mut out: Vec<EmulatorView> = self
            .catalog
            .emulators()
            .iter()
            .filter(|e| e.supports(self.os))
            .map(|e| {
                let install = installs.iter().find(|i| i.id == e.id);
                let platforms = self
                    .catalog
                    .platforms()
                    .iter()
                    .filter(|p| p.players.iter().any(|pl| pl.emulator == e.id))
                    .map(|p| p.name.clone())
                    .collect();
                EmulatorView {
                    id: e.id.clone(),
                    name: e.name.clone(),
                    installed: install.is_some(),
                    location: install.map(|i| i.location.to_db()),
                    user_added: install.is_some_and(|i| i.user_added),
                    platforms,
                    issues: install
                        .map(|i| self.issues(e, &i.location))
                        .unwrap_or_default(),
                }
            })
            .collect();
        out.sort_by(|a, b| b.installed.cmp(&a.installed).then(a.name.cmp(&b.name)));
        out
    }
}

/// Android blocks other apps from `Android/data` and app-private storage.
fn is_android_private(dir: &Path) -> bool {
    let s = dir.to_string_lossy();
    s.contains("/Android/data/") || s.ends_with("/Android/data") || s.starts_with("/data/")
}

/// Why a folder that exists cannot be read; `None` when it is readable or
/// does not exist yet (the player creates it on its first save).
pub fn unreadable(dir: &Path) -> Option<String> {
    match std::fs::read_dir(dir) {
        Ok(_) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!("{}: {e}", dir.display())),
    }
}

#[cfg(test)]
mod tests {
    use rd_emu::host::RealFs;
    use rd_model::GameId;

    use super::*;

    pub(crate) const PLATFORM: &str = "id: snes\nname: Super Nintendo\naliases: [sfc]\nplayers:\n  - { player: custom.ra, core: testcore }\n";

    pub(crate) fn emulator_yaml() -> String {
        r#"
id: custom.ra
name: Test RetroArch
save_label: core
save_profile: retroarch
cores:
  testcore: { name: TestCore, accepts_archives: true, wants_m3u: false }
linux:
  path_names: [test-ra]
  args: ["{rom.path}"]
  config_files: ["{install.dir}/retroarch.cfg"]
android:
  packages: [dev.rommdeck.test]
  activity: dev.rommdeck.test.Main
  extras: { ROM: "{rom.path}" }
  config_files: ["{storage.primary}/RetroArch/retroarch.cfg"]
capabilities:
  accepts_archives: per-core
  wants_m3u: per-core
  display_selection: { linux: none, android: none }
"#
        .to_owned()
    }

    fn env(os: Os) -> EmuEnv {
        let catalog = Catalog::from_yaml(&[
            ("platforms/snes.yaml", PLATFORM),
            ("emulators/custom.ra.yaml", &emulator_yaml()),
        ])
        .unwrap();
        EmuEnv {
            os,
            catalog: Arc::new(catalog),
            host: HostEnv::new(os),
            fs: Arc::new(RealFs),
        }
    }

    fn game() -> GameInfo {
        GameInfo {
            id: GameId(5),
            name: "Sky Garden".into(),
            fs_name: "Sky Garden (USA).sfc".into(),
            fs_name_no_ext: "Sky Garden (USA)".into(),
            platform_id: 4,
            platform_slug: "super-nintendo".into(),
            platform_fs_slug: "sfc".into(),
            platform_name: "SNES".into(),
        }
    }

    #[test]
    fn chooses_the_installed_player_and_honours_manual_locations() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("test-ra");
        std::fs::write(&exe, "#!/bin/sh\n").unwrap();
        let env = env(Os::Linux);
        let conn = rd_db::open_in_memory().unwrap();
        // The slug is unknown, the folder name is an alias.
        assert_eq!(env.platform_id(&game()).as_deref(), Some("snes"));
        assert_eq!(
            env.choose(&conn, ServerId(1), &game()).unwrap(),
            Err(NoPlayer::NotInstalled)
        );
        assert!(
            env.set_location(&conn, "custom.ra", "/nope/test-ra", None)
                .is_err()
        );
        assert!(env.set_location(&conn, "retroarch", "/x", None).is_err());
        env.set_location(&conn, "custom.ra", exe.to_str().unwrap(), None)
            .unwrap();
        let chosen = env.choose(&conn, ServerId(1), &game()).unwrap().unwrap();
        assert_eq!(chosen.player.id(), "custom.ra:testcore");
        assert!(chosen.install.user_added);
        assert_eq!(
            env.named(&conn, "custom.ra:testcore").unwrap().unwrap(),
            chosen
        );
        let mut unknown = game();
        unknown.platform_slug = "n64".into();
        unknown.platform_fs_slug = "n64".into();
        assert_eq!(
            env.choose(&conn, ServerId(1), &unknown).unwrap(),
            Err(NoPlayer::UnknownPlatform)
        );
        // Clearing the location forgets the install.
        env.set_location(&conn, "custom.ra", " ", None).unwrap();
        assert!(env.installs(&conn).unwrap().is_empty());
    }

    #[test]
    fn reports_save_folder_issues() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("test-ra");
        std::fs::write(&exe, "").unwrap();
        let env = env(Os::Linux);
        let emu = env.emulator("custom.ra").unwrap().clone();
        let install = InstallLocation::Executable(exe);
        // No settings file and no default folder.
        let issues = env.issues(&emu, &install);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(issues[0].contains("save folder is unknown"));
        // A settings file whose save folder is a file's child: unreadable.
        let blocker = dir.path().join("not-a-dir");
        std::fs::write(&blocker, "").unwrap();
        std::fs::write(
            dir.path().join("retroarch.cfg"),
            format!(
                "savefile_directory = \"{}\"\n",
                blocker.join("saves").display()
            ),
        )
        .unwrap();
        let issues = env.issues(&emu, &install);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(issues[0].contains("can't be read"), "{issues:?}");
        // A readable folder: no issue.
        std::fs::write(
            dir.path().join("retroarch.cfg"),
            format!("savefile_directory = \"{}\"\n", dir.path().display()),
        )
        .unwrap();
        assert!(env.issues(&emu, &install).is_empty());

        let views = env.views(&[EmulatorInstall {
            id: "custom.ra".into(),
            location: install.clone(),
            version: None,
            detected_at: "now".into(),
            user_added: true,
        }]);
        assert_eq!(views.len(), 1);
        assert!(views[0].installed && views[0].user_added);
        assert_eq!(views[0].platforms, vec!["Super Nintendo".to_owned()]);
    }

    #[test]
    fn android_private_folders_are_flagged() {
        assert!(is_android_private(Path::new(
            "/storage/emulated/0/Android/data/com.retroarch/files/saves"
        )));
        assert!(is_android_private(Path::new("/data/user/0/com.retroarch")));
        assert!(!is_android_private(Path::new(
            "/storage/emulated/0/RetroArch/saves"
        )));
    }
}
