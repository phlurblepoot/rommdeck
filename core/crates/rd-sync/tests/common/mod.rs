//! Simulated devices sharing one in-memory RomM.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rd_db::rusqlite::Connection;
use rd_model::{GameId, Lineage, ServerId, Slot};
use rd_sync::clock::{Clock, TickingClock};
use rd_sync::fake::FakeSaveServer;
use rd_sync::hash;
use rd_sync::ledger::{self, KIND_SAVE, LedgerEntry};
use rd_sync::locator::StaticLocator;
use rd_sync::unit::UnitLayout;
use rd_sync::vault::{self, LineKey, SaveVersion};
use rd_sync::writer::SaveWriter;
use rd_sync::{
    Budget, GameReport, Located, PreLaunch, SaveTarget, SessionEnd, SyncConfig, SyncEngine,
    UnknownDiskPolicy,
};

pub const GAME: GameId = GameId(42);
pub const SERVER: ServerId = ServerId(1);

pub struct World {
    pub clock: Arc<TickingClock>,
    pub server: Arc<FakeSaveServer>,
}

impl World {
    pub fn v54() -> Self {
        let clock = Arc::new(TickingClock::seconds());
        let server = Arc::new(FakeSaveServer::new(clock.clone()));
        Self { clock, server }
    }

    pub fn v55() -> Self {
        let clock = Arc::new(TickingClock::seconds());
        let server = Arc::new(FakeSaveServer::new_v55(clock.clone()));
        Self { clock, server }
    }

    pub fn device(&self, id: &str, name: &str) -> Device {
        Device::new(self, id, name, Options::default())
    }

    pub fn device_with(&self, id: &str, name: &str, opts: Options) -> Device {
        Device::new(self, id, name, opts)
    }
}

#[derive(Default)]
pub struct Options {
    pub protect: bool,
    pub writer: Option<SaveWriter>,
    /// Multi-file unit (`Game.srm` + `Game.rtc`) instead of one `.srm`.
    pub multi_file: bool,
    /// 5.5: the ROM file id channels are keyed on.
    pub rom_file_id: Option<i64>,
}

pub struct Device {
    pub id: String,
    pub name: String,
    pub dir: tempfile::TempDir,
    pub db: Arc<Mutex<Connection>>,
    pub locator: Arc<StaticLocator>,
    pub engine: SyncEngine,
    pub target: SaveTarget,
    clock: Arc<TickingClock>,
    server: Arc<FakeSaveServer>,
}

impl Device {
    fn new(world: &World, id: &str, name: &str, opts: Options) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let (layout, lineage_ext) = if opts.multi_file {
            (
                UnitLayout::Files {
                    dir: saves.clone(),
                    names: vec!["Game.srm".into(), "Game.rtc".into()],
                },
                "zip",
            )
        } else {
            (UnitLayout::File(saves.join("Game.srm")), "srm")
        };
        let target = SaveTarget {
            slot: Slot::autosave(),
            lineage: Lineage {
                emulator: "snes9x".into(),
                ext: lineage_ext.into(),
            },
            layout,
            upload_name: format!("Game.{lineage_ext}"),
            rom_file_id: opts.rom_file_id,
        };
        let locator = Arc::new(StaticLocator::new());
        locator.set(GAME, Located::Found(target.clone()));
        world.server.add_device(id, name);
        let db = Arc::new(Mutex::new(rd_db::open_in_memory().unwrap()));
        let engine = build_engine(
            world,
            id,
            name,
            dir.path(),
            db.clone(),
            locator.clone(),
            &opts,
        );
        Self {
            id: id.into(),
            name: name.into(),
            dir,
            db,
            locator,
            engine,
            target,
            clock: world.clock.clone(),
            server: world.server.clone(),
        }
    }

    /// Simulate a restart: a new engine on the same database and folders.
    pub fn restart(&mut self, world: &World) {
        self.engine = build_engine(
            world,
            &self.id,
            &self.name,
            self.dir.path(),
            self.db.clone(),
            self.locator.clone(),
            &Options::default(),
        );
    }

    pub fn save_path(&self) -> PathBuf {
        match &self.target.layout {
            UnitLayout::File(p) => p.clone(),
            UnitLayout::Files { dir, .. } => dir.join("Game.srm"),
            UnitLayout::Folder(p) => p.clone(),
        }
    }

    pub fn write_save(&self, bytes: &[u8]) {
        let p = self.save_path();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    pub fn write_rtc(&self, bytes: &[u8]) {
        let p = self.save_path().with_file_name("Game.rtc");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    pub fn read_save(&self) -> Option<Vec<u8>> {
        std::fs::read(self.save_path()).ok()
    }

    pub fn line(&self) -> LineKey {
        LineKey::new(SERVER, GAME, "autosave", self.target.lineage.clone())
    }

    pub fn ledger(&self) -> Option<LedgerEntry> {
        ledger::get(&self.db.lock().unwrap(), &self.line(), KIND_SAVE).unwrap()
    }

    pub fn head(&self) -> Option<SaveVersion> {
        vault::head(&self.db.lock().unwrap(), &self.line()).unwrap()
    }

    /// Every version this device's vault holds for the game, any line.
    pub fn vault_versions(&self) -> Vec<SaveVersion> {
        vault::game_history(&self.db.lock().unwrap(), SERVER, GAME).unwrap()
    }

    /// Whether the vault holds these bytes and they load back intact.
    pub fn vault_has(&self, bytes: &[u8]) -> bool {
        let h = hash::content_hash(bytes);
        self.vault_versions().iter().any(|v| {
            v.content_hash == h
                && self
                    .engine
                    .vault()
                    .load(v)
                    .map(|u| u.bytes == bytes)
                    .unwrap_or(false)
        })
    }

    pub async fn launch(&self) -> PreLaunch {
        self.engine.pre_launch(GAME, None, Budget::default()).await
    }

    /// Launch, expecting no conflict.
    pub async fn launch_ok(&self) -> GameReport {
        match self.launch().await {
            PreLaunch::Launch(r) => r,
            PreLaunch::Conflict(c) => panic!("unexpected conflict: {c:?}"),
        }
    }

    /// One play session that leaves `bytes` as the save.
    pub async fn play(&self, bytes: &[u8]) -> GameReport {
        let session = self
            .engine
            .begin_session(GAME, "retroarch:snes9x", None)
            .unwrap();
        self.clock.advance(chrono::Duration::minutes(30));
        self.write_save(bytes);
        self.engine
            .end_session(
                session,
                SessionEnd {
                    ended_at: self.clock.now(),
                    active_ms: 30 * 60 * 1000,
                    reason: "exited".into(),
                    maybe_open: false,
                },
            )
            .await
            .unwrap()
    }
}

fn build_engine(
    world: &World,
    id: &str,
    name: &str,
    dir: &Path,
    db: Arc<Mutex<Connection>>,
    locator: Arc<StaticLocator>,
    opts: &Options,
) -> SyncEngine {
    let mut cfg = SyncConfig::new(SERVER, id, name, dir.join("vault"));
    if opts.protect {
        cfg.unknown_disk = UnknownDiskPolicy::Protect;
    }
    let mut engine =
        SyncEngine::new(cfg, db, world.server.clone(), locator).with_clock(world.clock.clone());
    if let Some(w) = &opts.writer {
        engine = engine.with_writer(w.clone());
    }
    engine
}
