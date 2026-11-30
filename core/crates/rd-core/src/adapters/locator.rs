//! [`EmuSaveLocator`]: the emulator crate's save rules (`rd-emu`) as the sync
//! engine's one [`SaveLocator`] (design 03 §3.2 rule 2, §3.4–3.5).
//!
//! For a game and player it gives:
//! - the **slot**: `autosave`, or the named playthrough chosen for the game;
//! - the **lineage**: the libretro core id for RetroArch, else the catalog
//!   emulator id, with the save extension (`zip` for a multi-file unit, such
//!   as a `.srm` with its `.rtc`);
//! - the **layout**: where the unit lives (`retroarch.cfg` rules);
//! - the **upload name** `<rom stem>.<ext>`;
//! - the **`rom_file_id`** RomM 5.5 channels are keyed on: the first disc's
//!   file id.
//!
//! A location that exists but cannot be read is [`Located::Unreadable`]
//! (rule 4: no server action). A game that is not installed, or whose player
//! has no save profile yet, is [`Located::Unsupported`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rd_db::rusqlite::{Connection, params};
use rd_emu::host::{HostFs, RealFs};
use rd_emu::locations::config_candidates;
use rd_emu::retroarch::{SaveSettings, SaveUnit, content_stem};
use rd_emu::save::{SaveContext, game_save_files};
use rd_model::{GameId, InstallState, Lineage, ServerId, Slot};
use rd_sync::unit::UnitLayout;
use rd_sync::{Located, SaveLocator, SaveTarget};

use crate::Db;
use crate::emulators::{EmuEnv, unreadable};
use crate::error::{CoreError, Result};
use crate::library::Library;
use crate::settings;

pub struct EmuSaveLocator {
    db: Db,
    server_id: ServerId,
    env: Arc<EmuEnv>,
    library: Arc<Library>,
}

impl EmuSaveLocator {
    pub fn new(db: Db, server_id: ServerId, env: Arc<EmuEnv>, library: Arc<Library>) -> Self {
        Self {
            db,
            server_id,
            env,
            library,
        }
    }

    fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self
            .db
            .lock()
            .map_err(|_| CoreError::Internal("database lock poisoned".into()))?;
        f(&conn)
    }

    fn try_locate(
        &self,
        game: GameId,
        player: Option<&str>,
        trace: &mut LookupTrace,
    ) -> Result<Located> {
        let Some(info) = self.library.game(game)? else {
            return Ok(trace.skip("the game is not in the library"));
        };
        let Some(install) = self.library.install(game)? else {
            return Ok(trace.skip("the game is not installed"));
        };
        let Some(game_files) = install
            .files
            .filter(|_| install.state == InstallState::Installed)
        else {
            return Ok(trace.skip(format!(
                "the game is not installed (state {})",
                install.state.as_str()
            )));
        };
        let chosen = self.with_db(|c| match player {
            Some(id) => self.env.named(c, id),
            None => Ok(self.env.choose(c, self.server_id, &info)?.ok()),
        })?;
        let Some(chosen) = chosen else {
            return Ok(trace.skip("no installed player for the game"));
        };
        trace.player = Some(chosen.player.id());
        let Some(emulator) = self.env.emulator(&chosen.player.emulator) else {
            return Ok(trace.skip("the player is not in the catalog"));
        };
        let discovered = self.env.discover(emulator, &chosen.install.location);
        trace.config_file = discovered.locations.config_file.clone();
        trace.config_read = discovered.config.is_some();
        if !trace.config_read {
            trace.config_candidates = config_candidates(
                emulator,
                self.env.os,
                &chosen.install.location,
                &self.env.host,
            );
        }
        let ctx = SaveContext::from_discovered(&discovered);
        trace.settings = Some(ctx.settings.clone());
        let content = self.env.content(&chosen.player, &game_files);
        trace.content = Some(content.clone());
        let files = match game_save_files(
            &self.env.catalog,
            &chosen.player,
            &content,
            &ctx,
            self.env.fs.as_ref(),
        ) {
            Ok(f) => f,
            Err(e) => {
                tracing::debug!(game = game.0, error = %e, "no save sync for this player");
                return Ok(trace.skip(e.to_string()));
            }
        };
        trace.unit = Some(files.unit.clone());
        let unit = &files.unit;
        if let Some(reason) = unreadable(&unit.dir).or_else(|| unreadable_file(&unit.primary)) {
            return Ok(Located::Unreadable { reason });
        }
        let lineage_label = files.lineage.emulator.clone();
        let multi = unit.companions.iter().any(|c| c.exists())
            || self.with_db(|c| has_zip_line(c, self.server_id, game, &lineage_label))?;
        let (layout, ext) = if multi {
            let names = std::iter::once(&unit.primary)
                .chain(unit.companions.iter())
                .filter_map(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .collect();
            (
                UnitLayout::Files {
                    dir: unit.dir.clone(),
                    names,
                },
                "zip".to_owned(),
            )
        } else {
            (
                UnitLayout::File(unit.primary.clone()),
                files.lineage.ext.clone(),
            )
        };
        let slot = self
            .with_db(|c| settings::save_slot(c, self.server_id, game))?
            .map(Slot)
            .unwrap_or_else(Slot::autosave);
        Ok(Located::Found(SaveTarget {
            slot,
            upload_name: format!("{}.{ext}", content_stem(&content)),
            lineage: Lineage {
                emulator: lineage_label,
                ext,
            },
            layout,
            rom_file_id: install.primary_file_id,
        }))
    }

    /// Locates a game's save like [`SaveLocator::locate`], and says what it
    /// looked at on the way.
    pub fn lookup(&self, game: GameId, player: Option<&str>) -> (Located, LookupTrace) {
        let mut trace = LookupTrace::default();
        let located = match self.try_locate(game, player, &mut trace) {
            Ok(located) => located,
            // Not knowing is not "nothing to sync": take no server action.
            Err(e) => Located::Unreadable {
                reason: e.to_string(),
            },
        };
        (located, trace)
    }

    /// Logs, at info level, where a session's save was looked for: the
    /// config read, the save folder and file, and whether they exist. A
    /// diagnostics export then shows why a session uploaded nothing.
    pub fn log_session_lookup(&self, session: i64, game: GameId, player: &str) {
        let (located, trace) = self.lookup(game, Some(player));
        for line in trace.describe(&located, &RealFs) {
            tracing::info!(session, game = game.0, "session end: {line}");
        }
    }
}

/// What a save lookup looked at, step by step (design 03 §3.5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LookupTrace {
    /// The player used (`retroarch:snes9x`).
    pub player: Option<String>,
    /// The player's config: the first catalog candidate that exists, else the first.
    pub config_file: Option<PathBuf>,
    /// Whether that config was read. When not, RetroArch's defaults applied.
    pub config_read: bool,
    /// Every candidate config, when none could be read.
    pub config_candidates: Vec<PathBuf>,
    /// The save settings used.
    pub settings: Option<SaveSettings>,
    /// The file the player was given.
    pub content: Option<PathBuf>,
    /// Where the save unit should be.
    pub unit: Option<SaveUnit>,
    /// Why the game has no save target, when it has none.
    pub skipped: Option<String>,
}

impl LookupTrace {
    fn skip(&mut self, reason: impl Into<String>) -> Located {
        self.skipped = Some(reason.into());
        Located::Unsupported
    }

    /// The trace as log lines, checking on `fs` whether the save is there.
    pub fn describe(&self, located: &Located, fs: &dyn HostFs) -> Vec<String> {
        let mut lines = Vec::new();
        let player = self.player.as_deref().unwrap_or("none");
        if let Some(reason) = &self.skipped {
            lines.push(format!(
                "no save sync for this game (player {player}): {reason}"
            ));
            return lines;
        }
        match (&self.config_file, self.config_read) {
            (Some(cfg), true) => lines.push(format!(
                "player {player} config read from {}",
                cfg.display()
            )),
            (_, false) if self.settings.is_some() => lines.push(format!(
                "player {player} config not read (tried {}); RetroArch's defaults assumed",
                list(&self.config_candidates)
            )),
            _ => {}
        }
        if let Some(s) = &self.settings {
            lines.push(format!(
                "save settings: savefile_directory {}, sort by core {}, sort by content folder {}, saves beside content {}",
                s.savefile_directory
                    .as_ref()
                    .map_or("unset (default folder)".to_owned(), |d| d.display().to_string()),
                s.sort_savefiles_enable,
                s.sort_savefiles_by_content_enable,
                s.savefiles_in_content_dir,
            ));
        }
        if let Some(content) = &self.content {
            lines.push(format!("content {}", content.display()));
        }
        if let Some(unit) = &self.unit {
            let primary = fs.is_file(&unit.primary);
            lines.push(format!(
                "save folder {} ({})",
                unit.dir.display(),
                if fs.is_dir(&unit.dir) {
                    "exists"
                } else {
                    "missing"
                }
            ));
            lines.push(format!(
                "save file {} ({})",
                unit.primary.display(),
                if primary { "exists" } else { "missing" }
            ));
            let companions: Vec<PathBuf> = unit
                .companions
                .iter()
                .filter(|c| fs.is_file(c))
                .cloned()
                .collect();
            if !companions.is_empty() {
                lines.push(format!("companion files {}", list(&companions)));
            }
            if !primary && companions.is_empty() {
                lines.push("no save file to upload".to_owned());
            }
        }
        if let Located::Unreadable { reason } = located {
            lines.push(format!(
                "save location unreadable, no server action: {reason}"
            ));
        }
        lines
    }
}

fn list(paths: &[PathBuf]) -> String {
    if paths.is_empty() {
        return "nothing".to_owned();
    }
    paths
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A save file that exists but cannot be opened.
fn unreadable_file(path: &Path) -> Option<String> {
    match std::fs::File::open(path) {
        Ok(_) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(format!("{}: {e}", path.display())),
    }
}

/// Whether this game already syncs a multi-file unit under `label`, so the
/// lineage stays `zip` even while the companion file is missing.
fn has_zip_line(conn: &Connection, server: ServerId, game: GameId, label: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM save_version WHERE server_id = ?1 AND game_id = ?2 AND emulator = ?3 AND ext = 'zip')
             OR EXISTS(SELECT 1 FROM sync_ledger WHERE server_id = ?1 AND game_id = ?2 AND emulator = ?3 AND ext = 'zip')",
        params![server.0, game.0, label],
        |r| r.get(0),
    )?)
}

impl SaveLocator for EmuSaveLocator {
    fn locate(&self, game: GameId, player: Option<&str>) -> Located {
        self.lookup(game, player).0
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use rd_emu::Catalog;
    use rd_emu::host::{HostEnv, RealFs};
    use rd_model::Os;

    use super::*;
    use crate::library::tests::offline_library;

    const PLATFORM: &str = "id: snes\nname: Super Nintendo\nplayers:\n  - { player: custom.ra, core: testcore }\n  - { player: custom.plain }\n";

    const RA: &str = r#"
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
capabilities:
  accepts_archives: per-core
  wants_m3u: per-core
  display_selection: { linux: none }
"#;

    const PLAIN: &str = r#"
id: custom.plain
name: No profile
save_label: emulator
save_profile: none
save_extension: sav
linux:
  path_names: [plain]
  args: ["{rom.path}"]
capabilities:
  accepts_archives: false
  wants_m3u: false
  display_selection: { linux: none }
"#;

    struct Fixture {
        dir: tempfile::TempDir,
        db: Db,
        locator: EmuSaveLocator,
    }

    impl Fixture {
        fn path(&self, rel: &str) -> PathBuf {
            self.dir.path().join(rel)
        }

        fn locate(&self) -> Located {
            self.locator.locate(GameId(11), None)
        }
    }

    /// One installed SNES game and a RetroArch-like player whose config puts
    /// saves in `<tmp>/saves`, unsorted.
    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for d in ["emu", "saves", "lib/snes"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("emu/test-ra"), "").unwrap();
        std::fs::write(root.join("emu/plain"), "").unwrap();
        std::fs::write(
            root.join("emu/retroarch.cfg"),
            format!(
                "savefile_directory = \"{}\"\nsort_savefiles_enable = \"false\"\n",
                root.join("saves").display()
            ),
        )
        .unwrap();
        std::fs::write(root.join("lib/snes/Sky Garden (USA).sfc"), "rom").unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        conn.execute_batch(&format!(
            "INSERT INTO server (id, name, base_urls, client_device_identifier) VALUES (1, 'x', '[]', 'u');
             INSERT INTO platform (server_id, id, slug, fs_slug, name) VALUES (1, 4, 'snes', 'snes', 'SNES');
             INSERT INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext)
                 VALUES (1, 11, 4, 'Sky Garden', 'sky garden', 'Sky Garden (USA).sfc', 'Sky Garden (USA)');
             INSERT INTO library_root (id, path, created_at) VALUES (1, '{}', 'now');
             INSERT INTO install (server_id, game_id, root_id, rel_path, state, files) VALUES
                 (1, 11, 1, 'snes/Sky Garden (USA).sfc', 'installed',
                  '[{{\"file_id\": 110, \"rel_path\": \"snes/Sky Garden (USA).sfc\", \"size\": 3, \"verified\": true}}]');",
            root.join("lib").display()
        ))
        .unwrap();
        let catalog = Catalog::from_yaml(&[
            ("platforms/snes.yaml", PLATFORM),
            ("emulators/custom.ra.yaml", RA),
            ("emulators/custom.plain.yaml", PLAIN),
        ])
        .unwrap();
        let env = Arc::new(EmuEnv {
            os: Os::Linux,
            catalog: Arc::new(catalog),
            host: HostEnv::new(Os::Linux),
            fs: Arc::new(RealFs),
        });
        for (id, exe) in [("custom.ra", "emu/test-ra"), ("custom.plain", "emu/plain")] {
            env.set_location(&conn, id, root.join(exe).to_str().unwrap(), None)
                .unwrap();
        }
        let db: Db = Arc::new(Mutex::new(conn));
        let library = Arc::new(offline_library(db.clone(), root));
        let locator = EmuSaveLocator::new(db.clone(), ServerId(1), env, library);
        Fixture { dir, db, locator }
    }

    #[test]
    fn finds_a_single_file_save() {
        let f = fixture();
        let Located::Found(t) = f.locate() else {
            panic!("expected Found, got {:?}", f.locate())
        };
        assert_eq!(t.slot, Slot::autosave());
        assert_eq!(
            t.lineage,
            Lineage {
                emulator: "testcore".into(),
                ext: "srm".into()
            }
        );
        assert_eq!(
            t.layout,
            UnitLayout::File(f.path("saves/Sky Garden (USA).srm"))
        );
        assert_eq!(t.upload_name, "Sky Garden (USA).srm");
        assert_eq!(t.rom_file_id, Some(110));
        // The named player gives the same answer.
        assert_eq!(
            f.locator.locate(GameId(11), Some("custom.ra:testcore")),
            Located::Found(t)
        );
    }

    #[test]
    fn an_rtc_companion_makes_a_zip_unit_that_stays_zip() {
        let f = fixture();
        std::fs::write(f.path("saves/Sky Garden (USA).rtc"), "clock").unwrap();
        let Located::Found(t) = f.locate() else {
            panic!("expected Found")
        };
        assert_eq!(t.lineage.ext, "zip");
        assert_eq!(t.upload_name, "Sky Garden (USA).zip");
        assert_eq!(
            t.layout,
            UnitLayout::Files {
                dir: f.path("saves"),
                names: vec!["Sky Garden (USA).srm".into(), "Sky Garden (USA).rtc".into()]
            }
        );
        // The companion disappears, but the line already syncs as a zip.
        std::fs::remove_file(f.path("saves/Sky Garden (USA).rtc")).unwrap();
        f.db.lock()
            .unwrap()
            .execute(
                "INSERT INTO sync_ledger (server_id, game_id, slot, emulator, ext, server_kind)
                 VALUES (1, 11, 'autosave', 'testcore', 'zip', 'slot')",
                [],
            )
            .unwrap();
        let Located::Found(t) = f.locate() else {
            panic!("expected Found")
        };
        assert_eq!(t.lineage.ext, "zip");
    }

    #[test]
    fn a_named_playthrough_changes_the_slot() {
        let f = fixture();
        settings::set_save_slot(
            &f.db.lock().unwrap(),
            ServerId(1),
            GameId(11),
            Some("run-2"),
        )
        .unwrap();
        let Located::Found(t) = f.locate() else {
            panic!("expected Found")
        };
        assert_eq!(t.slot, Slot("run-2".into()));
    }

    #[test]
    fn an_unreadable_save_folder_blocks_server_actions() {
        let f = fixture();
        // A path below a regular file can never be read (even as root).
        std::fs::write(f.path("blocker"), "").unwrap();
        std::fs::write(
            f.path("emu/retroarch.cfg"),
            format!(
                "savefile_directory = \"{}\"\n",
                f.path("blocker/saves").display()
            ),
        )
        .unwrap();
        assert!(matches!(f.locate(), Located::Unreadable { .. }));
    }

    #[test]
    fn unsupported_without_install_profile_or_player() {
        let f = fixture();
        // A player without a save profile.
        assert_eq!(
            f.locator.locate(GameId(11), Some("custom.plain")),
            Located::Unsupported
        );
        // An unknown game.
        assert_eq!(f.locator.locate(GameId(12), None), Located::Unsupported);
        // Not installed any more.
        f.db.lock()
            .unwrap()
            .execute("UPDATE install SET state = 'missing'", [])
            .unwrap();
        assert_eq!(f.locate(), Located::Unsupported);
    }

    /// What the session-end log says for each case (design 03 §3.5).
    #[test]
    fn lookup_traces_say_what_was_checked() {
        let f = fixture();
        let cfg = f.path("emu/retroarch.cfg");
        let saves = f.path("saves");
        let srm = f.path("saves/Sky Garden (USA).srm");
        let content = f.path("lib/snes/Sky Garden (USA).sfc");
        let common = |file: &str| {
            vec![
                format!(
                    "player custom.ra:testcore config read from {}",
                    cfg.display()
                ),
                format!(
                    "save settings: savefile_directory {}, sort by core false, sort by content folder false, saves beside content false",
                    saves.display()
                ),
                format!("content {}", content.display()),
                format!("save folder {} (exists)", saves.display()),
                format!("save file {} ({file})", srm.display()),
            ]
        };
        // No save written: the file is missing and the log says so.
        let (located, trace) = f.locator.lookup(GameId(11), Some("custom.ra:testcore"));
        assert!(matches!(located, Located::Found(_)));
        let mut want = common("missing");
        want.push("no save file to upload".into());
        assert_eq!(trace.describe(&located, &RealFs), want);
        // A save on disk.
        std::fs::write(&srm, "sram").unwrap();
        let (located, trace) = f.locator.lookup(GameId(11), None);
        assert_eq!(trace.describe(&located, &RealFs), common("exists"));
        // A player without a save profile says why.
        let (located, trace) = f.locator.lookup(GameId(11), Some("custom.plain"));
        assert_eq!(located, Located::Unsupported);
        assert_eq!(
            trace.describe(&located, &RealFs),
            [
                "no save sync for this game (player custom.plain): RommDeck cannot find custom.plain's saves yet"
            ]
        );
    }

    /// Without a config, RetroArch's defaults apply (sorted by core, since
    /// 1.16) and the log lists the config files tried.
    #[test]
    fn without_a_config_the_trace_lists_the_candidates() {
        let f = fixture();
        std::fs::remove_file(f.path("emu/retroarch.cfg")).unwrap();
        let (located, trace) = f.locator.lookup(GameId(11), None);
        let Located::Found(t) = &located else {
            panic!("expected Found, got {located:?}")
        };
        // The test emulator has no default save folder: beside the content,
        // in the core's folder.
        assert_eq!(
            t.layout,
            UnitLayout::File(f.path("lib/snes/TestCore/Sky Garden (USA).srm"))
        );
        assert!(!trace.config_read);
        assert_eq!(trace.config_candidates, [f.path("emu/retroarch.cfg")]);
        let lines = trace.describe(&located, &RealFs);
        assert_eq!(
            lines[0],
            format!(
                "player custom.ra:testcore config not read (tried {}); RetroArch's defaults assumed",
                f.path("emu/retroarch.cfg").display()
            )
        );
        assert_eq!(lines.last().unwrap(), "no save file to upload");
    }

    #[test]
    fn no_installed_player_is_unsupported() {
        let f = fixture();
        f.db.lock()
            .unwrap()
            .execute("DELETE FROM emulator_install", [])
            .unwrap();
        assert_eq!(f.locate(), Located::Unsupported);
    }
}
