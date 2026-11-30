//! The sync engine (design 03 §3.9–3.13): per-game lock, pre-launch sync with
//! a time budget, session end, crash recovery, background reconcile, conflict
//! detection and resolution, play-session upload.
//!
//! Every flow follows the same steps under the game's lock:
//! 1. **Locate** the save unit. Unreadable means no server action (§3.2 rule 4).
//! 2. **Disk check** against the vault head (§3.6): the result is L.
//! 3. **Ask the server** for S (5.4 negotiate, 5.5 channel listing). Any
//!    failure leaves the server state unknown: queue, do not guess (rule 5).
//! 4. **Decide** with the pure §3.10 function (and, on 5.4, cross-check the
//!    negotiate verdict).
//! 5. **Act** through the one writer, moving the ledger only on confirmed
//!    transfers (rule 7), and persist conflicts (rule 9).
//!
//! The 5.4 strategy lives in `v54`, the 5.5 strategy in `v55`. The engine uses
//! 5.5 when the server reports snapshots and the locator gives a
//! `rom_file_id`.

mod v54;
mod v55;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Utc};
use rd_db::rusqlite::Connection;
use rd_model::{
    ConflictChoice, ConflictContext, GameId, SaveSource, SaveVersionId, ServerId, Slot,
};
use tokio::sync::OwnedMutexGuard;
use tokio::time::Instant;

use crate::clock::{Clock, SystemClock};
use crate::conflict::{self, PendingConflict, ServerSideInfo};
use crate::decision::Row;
use crate::error::{Result, SyncError};
use crate::hash::HashCache;
use crate::ledger;
use crate::locator::{LabelRules, Located, SaveLocator, SaveTarget};
use crate::pending::{self, PendingReason};
use crate::play;
use crate::server::{SaveServer, ServerError, ServerResult};
use crate::unit::{self, UnitBytes};
use crate::vault::{self, LineKey, NewVersion, SaveVersion, Vault};
use crate::writer::{SaveWriter, WriteContext};

/// What to do with unknown bytes found on disk (proposal P5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnknownDiskPolicy {
    /// Adopt them as a new dirty head; the previous head stays in the vault.
    #[default]
    Adopt,
    /// Back them up and put the head back on disk (for people who only play
    /// through RommDeck).
    Protect,
}

/// Which save states sync (§3.14). TODO(M4): state sync is not implemented
/// yet; the server trait already carries the 5.4 state calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatesMode {
    All,
    AutoOnly,
    #[default]
    Off,
}

/// Engine configuration.
#[derive(Debug, Clone)]
pub struct SyncConfig {
    /// The paired server (row id in `server`).
    pub server_id: ServerId,
    /// The device id RomM assigned during pairing.
    pub device_id: String,
    /// Shown in "Keep both" playthrough names.
    pub device_name: String,
    /// `<app data>/vault`.
    pub vault_dir: PathBuf,
    /// Versions kept per line besides dirty, pinned and conflict ones (§3.6).
    pub retention: usize,
    pub unknown_disk: UnknownDiskPolicy,
    pub states: StatesMode,
    /// Canonical emulator labels (§3.4).
    pub labels: LabelRules,
    /// Server-side history kept for autosave uploads (`autocleanup_limit`).
    pub server_history_limit: u32,
    /// `rom_ids` per negotiate call (RomM accepts at most 500).
    pub negotiate_batch: usize,
}

impl SyncConfig {
    pub fn new(
        server_id: ServerId,
        device_id: impl Into<String>,
        device_name: impl Into<String>,
        vault_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            server_id,
            device_id: device_id.into(),
            device_name: device_name.into(),
            vault_dir: vault_dir.into(),
            retention: 10,
            unknown_disk: UnknownDiskPolicy::Adopt,
            states: StatesMode::Off,
            labels: LabelRules::default(),
            server_history_limit: 50,
            negotiate_batch: 500,
        }
    }
}

/// The pre-launch time budget (§3.9): `initial` for the first answer,
/// extended by `initial` after each answer, never past `max` in total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub initial: Duration,
    pub max: Duration,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            initial: Duration::from_secs(5),
            max: Duration::from_secs(20),
        }
    }
}

/// A deadline that extends while the server keeps answering.
pub(crate) struct Deadline {
    start: Instant,
    budget: Option<Budget>,
    until: Option<Instant>,
}

impl Deadline {
    pub(crate) fn new(budget: Budget) -> Self {
        let start = Instant::now();
        Self {
            start,
            budget: Some(budget),
            until: Some(start + budget.initial),
        }
    }

    pub(crate) fn unlimited() -> Self {
        Self {
            start: Instant::now(),
            budget: None,
            until: None,
        }
    }

    fn answered(&mut self) {
        if let Some(b) = self.budget {
            let next = Instant::now() + b.initial;
            self.until = Some(next.min(self.start + b.max));
        }
    }

    /// Run a server call within the budget. A timeout reads as `Offline`.
    pub(crate) async fn call<T>(
        &mut self,
        fut: impl Future<Output = ServerResult<T>>,
    ) -> ServerResult<T> {
        let Some(until) = self.until else {
            return fut.await;
        };
        match tokio::time::timeout_at(until, fut).await {
            Ok(r) => {
                if !matches!(r, Err(ServerError::Offline(_))) {
                    self.answered();
                }
                r
            }
            Err(_) => Err(ServerError::Offline("the sync time budget ran out".into())),
        }
    }

    async fn lock(&self, m: Arc<tokio::sync::Mutex<()>>) -> Option<OwnedMutexGuard<()>> {
        match self.until {
            None => Some(m.lock_owned().await),
            Some(until) => tokio::time::timeout_at(until, m.lock_owned()).await.ok(),
        }
    }
}

/// What the disk check found (§3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskOutcome {
    /// No save on disk.
    Absent,
    /// The disk holds the head.
    Unchanged,
    /// The disk holds a newer version from the last session; it became head.
    Progress,
    /// Unknown bytes were adopted as a new dirty head.
    Adopted,
    /// Protect mode: unknown bytes were backed up and the head put back.
    Protected,
    /// Session end: the session's save was cached as a new dirty head.
    Cached,
}

/// What moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transfer {
    None,
    Uploaded,
    Downloaded,
    /// Both sides held the same bytes; agreement recorded.
    Agreed,
    /// The server deleted the line; the local save moved into the vault.
    FollowedDeletion,
}

/// Where the game stands after a sync.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncStatus {
    Synced,
    /// Work remains ("sync pending").
    Pending(PendingReason),
    /// An open conflict (its id) waits for the user.
    Conflict(i64),
    /// The player has no save profile: nothing syncs.
    NotSynced,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameReport {
    pub game: GameId,
    pub disk: Option<DiskOutcome>,
    pub transfer: Transfer,
    pub status: SyncStatus,
    /// The §3.10 row that decided, when the server state was known.
    pub row: Option<Row>,
}

impl GameReport {
    fn new(game: GameId, status: SyncStatus) -> Self {
        Self {
            game,
            disk: None,
            transfer: Transfer::None,
            status,
            row: None,
        }
    }
}

/// The user's answer to a conflict (§3.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    KeepMine,
    UseTheirs,
    KeepBoth,
    /// Pre-launch only: launch on the local save, leave the conflict open.
    PlayWithoutSync,
}

impl From<ConflictChoice> for Resolution {
    fn from(c: ConflictChoice) -> Self {
        match c {
            ConflictChoice::KeepMine => Self::KeepMine,
            ConflictChoice::UseTheirs => Self::UseTheirs,
            ConflictChoice::KeepBoth => Self::KeepBoth,
        }
    }
}

/// A conflict to ask about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictPrompt {
    pub conflict: PendingConflict,
    pub local: Option<SaveVersion>,
    /// "Use theirs" before a launch, "Keep mine" at session end (§3.11).
    pub default_choice: Resolution,
    /// Offer "Play without syncing" (pre-launch only).
    pub can_play_without_sync: bool,
}

/// The answer of [`SyncEngine::pre_launch`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreLaunch {
    /// Launch now; the report says what happened.
    Launch(GameReport),
    /// A real conflict: ask, then call [`SyncEngine::resolve_conflict`].
    Conflict(Box<ConflictPrompt>),
}

/// How a session ended (from the session tracker).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEnd {
    pub ended_at: DateTime<Utc>,
    /// Active play time only.
    pub active_ms: i64,
    /// `exited`, `focus_returned`, `usage_stats`, …
    pub reason: String,
    /// Android: the emulator may still have the game loaded, so no download
    /// may be written now (§3.9).
    pub maybe_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CheckMode {
    /// Before launch and in reconcile: unknown bytes follow the policy.
    Normal,
    /// At session end: unknown bytes are the session's progress.
    SessionEnd(i64),
    /// A save written while the game runs: cache it, do not move the head.
    DuringPlay(i64),
}

/// The result of locating and disk-checking one game.
#[derive(Debug, Clone)]
pub(crate) struct Prepared {
    pub game: GameId,
    pub target: SaveTarget,
    pub line: LineKey,
    pub disk: DiskOutcome,
    /// The head after the disk check.
    pub head: Option<SaveVersion>,
    /// L.
    pub local: Option<String>,
}

/// Counts for a 5.4 sync-session completion.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Tally {
    pub completed: u32,
    pub failed: u32,
}

/// The save-sync engine for one paired server.
pub struct SyncEngine {
    cfg: SyncConfig,
    db: Arc<Mutex<Connection>>,
    server: Arc<dyn SaveServer>,
    locator: Arc<dyn SaveLocator>,
    clock: Arc<dyn Clock>,
    vault: Vault,
    writer: SaveWriter,
    locks: Mutex<HashMap<GameId, Arc<tokio::sync::Mutex<()>>>>,
    /// Games being launched or running (no background disk writes).
    active: Mutex<HashSet<GameId>>,
}

impl std::fmt::Debug for SyncEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyncEngine")
            .field("server_id", &self.cfg.server_id)
            .field("device_id", &self.cfg.device_id)
            .finish_non_exhaustive()
    }
}

fn server_pending(e: &ServerError) -> PendingReason {
    match e {
        ServerError::Offline(_) => PendingReason::Offline,
        ServerError::Unauthorized => PendingReason::Unauthorized,
        other => PendingReason::ServerUnknown(other.to_string()),
    }
}

/// The 5.5 channel label of a slot: the autosave line is `default`.
pub fn channel_label(slot: &str) -> &str {
    if slot == Slot::AUTOSAVE {
        "default"
    } else {
        slot
    }
}

impl SyncEngine {
    pub fn new(
        cfg: SyncConfig,
        db: Arc<Mutex<Connection>>,
        server: Arc<dyn SaveServer>,
        locator: Arc<dyn SaveLocator>,
    ) -> Self {
        let vault = Vault::new(cfg.vault_dir.clone());
        Self {
            cfg,
            db,
            server,
            locator,
            clock: Arc::new(SystemClock),
            vault,
            writer: SaveWriter::default(),
            locks: Mutex::new(HashMap::new()),
            active: Mutex::new(HashSet::new()),
        }
    }

    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    pub fn with_writer(mut self, writer: SaveWriter) -> Self {
        self.writer = writer;
        self
    }

    pub fn config(&self) -> &SyncConfig {
        &self.cfg
    }

    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    // ------------------------------------------------------------- plumbing

    pub(crate) fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self
            .db
            .lock()
            .map_err(|_| SyncError::Invalid("database lock poisoned".into()))?;
        f(&conn)
    }

    pub(crate) fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    pub(crate) fn write_ctx(&self) -> WriteContext {
        WriteContext {
            device_id: self.cfg.device_id.clone(),
            now: self.now(),
        }
    }

    fn game_mutex(&self, game: GameId) -> Arc<tokio::sync::Mutex<()>> {
        self.locks
            .lock()
            .expect("locks map")
            .entry(game)
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }

    /// The game's lock (§3.2 rule 1). Launch, sync, restore and conflict
    /// resolution all take it; hold it while touching the game's saves.
    pub async fn lock_game(&self, game: GameId) -> OwnedMutexGuard<()> {
        self.game_mutex(game).lock_owned().await
    }

    fn set_active(&self, game: GameId, on: bool) {
        let mut a = self.active.lock().expect("active set");
        if on {
            a.insert(game);
        } else {
            a.remove(&game);
        }
    }

    /// Being launched, running, or left open by a crash (not yet recovered).
    fn is_busy_running(&self, game: GameId) -> Result<bool> {
        if self.active.lock().expect("active set").contains(&game) {
            return Ok(true);
        }
        self.has_open_session(game)
    }

    fn has_open_session(&self, game: GameId) -> Result<bool> {
        self.with_db(|c| {
            Ok(play::open_sessions(c, self.cfg.server_id)?
                .iter()
                .any(|s| s.game_id == game))
        })
    }

    pub(crate) fn locate(&self, game: GameId, player: Option<&str>) -> Located {
        match self.locator.locate(game, player) {
            Located::Found(mut t) => {
                t.lineage = self.cfg.labels.canonical_lineage(&t.lineage);
                Located::Found(t)
            }
            other => other,
        }
    }

    pub(crate) fn line_for(&self, game: GameId, target: &SaveTarget) -> LineKey {
        LineKey::new(
            self.cfg.server_id,
            game,
            target.slot.0.clone(),
            target.lineage.clone(),
        )
    }

    pub(crate) fn uses_snapshots(&self, target: &SaveTarget) -> bool {
        target.rom_file_id.is_some() && self.server.capabilities().snapshots
    }

    fn played_here(&self, c: &Connection, line: &LineKey) -> Result<bool> {
        if play::has_played(c, line.server_id, line.game_id)? {
            return Ok(true);
        }
        Ok(vault::game_history(c, line.server_id, line.game_id)?
            .iter()
            .any(|v| v.source == SaveSource::Session))
    }

    // ----------------------------------------------------------- disk check

    /// Locate-independent half of a flow: the disk check against the vault
    /// head. The caller holds the game's lock.
    pub(crate) fn prepare(
        &self,
        game: GameId,
        target: &SaveTarget,
        mode: CheckMode,
    ) -> Result<Prepared> {
        let line = self.line_for(game, target);
        let (disk, head) = self.with_db(|c| self.disk_check(c, &line, target, mode))?;
        // No save on disk means no local save, whatever the vault holds: L is
        // absent (and an absent save is never pushed as a deletion).
        let local = match disk {
            DiskOutcome::Absent => None,
            _ => head.as_ref().map(|h| h.content_hash.clone()),
        };
        Ok(Prepared {
            game,
            target: target.clone(),
            line,
            disk,
            local,
            head,
        })
    }

    fn disk_check(
        &self,
        c: &Connection,
        line: &LineKey,
        target: &SaveTarget,
        mode: CheckMode,
    ) -> Result<(DiskOutcome, Option<SaveVersion>)> {
        let head = vault::head(c, line)?;
        let cache = HashCache::new(c);
        let Some(disk_hash) = unit::disk_hash(&target.layout, Some(&cache))? else {
            return Ok((DiskOutcome::Absent, head));
        };
        if head.as_ref().is_some_and(|h| h.content_hash == disk_hash) {
            return Ok((DiskOutcome::Unchanged, head));
        }
        if let CheckMode::Normal | CheckMode::SessionEnd(_) = mode
            && let Some(h) = &head
            && let Some(v) = vault::newer_session_version(c, line, &disk_hash, h.id)?
        {
            let v = vault::set_head(c, v.id)?;
            return Ok((DiskOutcome::Progress, Some(v)));
        }
        let Some(unit) = unit::collect(&target.layout)? else {
            return Ok((DiskOutcome::Absent, head));
        };
        // The file may have been rewritten since it was hashed; trust the bytes read.
        if head
            .as_ref()
            .is_some_and(|h| h.content_hash == unit.content_hash)
        {
            return Ok((DiskOutcome::Unchanged, head));
        }
        let now = self.now();
        let session_parent = |sid: i64| -> Result<Option<SaveVersionId>> {
            Ok(vault::history(c, line)?
                .into_iter()
                .find(|v| v.session_id == Some(sid))
                .map(|v| v.id)
                .or(head.as_ref().map(|h| h.id)))
        };
        let new = |source, session_id, parent, is_head, note: Option<&str>| NewVersion {
            source,
            created_at: now,
            origin_device: Some(self.cfg.device_id.clone()),
            session_id,
            dirty: true,
            parent_id: parent,
            server_ref: None,
            note: note.map(str::to_owned),
            head: is_head,
        };
        match mode {
            CheckMode::SessionEnd(sid) => {
                let parent = session_parent(sid)?;
                let v = self.vault.insert(
                    c,
                    line,
                    &unit,
                    &new(SaveSource::Session, Some(sid), parent, true, None),
                )?;
                Ok((DiskOutcome::Cached, Some(v)))
            }
            CheckMode::DuringPlay(sid) => {
                // Already cached from this session: nothing new.
                if vault::history(c, line)?
                    .iter()
                    .any(|v| v.session_id == Some(sid) && v.content_hash == unit.content_hash)
                {
                    return Ok((DiskOutcome::Unchanged, head));
                }
                let parent = session_parent(sid)?;
                self.vault.insert(
                    c,
                    line,
                    &unit,
                    &new(SaveSource::Session, Some(sid), parent, false, None),
                )?;
                Ok((DiskOutcome::Cached, head))
            }
            CheckMode::Normal => match (&head, self.cfg.unknown_disk) {
                (Some(h), UnknownDiskPolicy::Protect) => {
                    let bytes = self.vault.load(h)?;
                    self.writer.write(
                        c,
                        &self.vault,
                        line,
                        &target.layout,
                        &bytes,
                        &self.write_ctx(),
                    )?;
                    Ok((DiskOutcome::Protected, head))
                }
                _ => {
                    let parent = head.as_ref().map(|h| h.id);
                    let v = self.vault.insert(
                        c,
                        line,
                        &unit,
                        &new(
                            SaveSource::Adopted,
                            None,
                            parent,
                            true,
                            Some("changed outside RommDeck"),
                        ),
                    )?;
                    Ok((DiskOutcome::Adopted, Some(v)))
                }
            },
        }
    }

    // ------------------------------------------------------------- outcomes

    /// Record the outcome in `sync_pending` and prune the line.
    pub(crate) fn finish(&self, mut report: GameReport, line: Option<&LineKey>) -> GameReport {
        let now = self.now();
        let game = report.game;
        let res = self.with_db(|c| {
            match &report.status {
                SyncStatus::Synced | SyncStatus::NotSynced => {
                    let open = conflict::open(c, self.cfg.server_id, Some(game))?;
                    if let Some(first) = open.first() {
                        if report.status == SyncStatus::Synced {
                            report.status = SyncStatus::Conflict(first.id);
                        }
                        pending::mark(c, self.cfg.server_id, game, &PendingReason::Conflict, now)?;
                    } else {
                        pending::clear(c, self.cfg.server_id, game)?;
                    }
                }
                SyncStatus::Pending(r) => pending::mark(c, self.cfg.server_id, game, r, now)?,
                SyncStatus::Conflict(_) => {
                    pending::mark(c, self.cfg.server_id, game, &PendingReason::Conflict, now)?
                }
            }
            if let Some(line) = line {
                self.vault.prune(c, line, self.cfg.retention)?;
            }
            Ok(())
        });
        if let Err(e) = res {
            tracing::warn!(error = %e, game = game.0, "could not record the sync outcome");
        }
        report
    }

    pub(crate) fn pending_report(&self, p: &Prepared, reason: PendingReason) -> GameReport {
        self.finish(
            GameReport {
                game: p.game,
                disk: Some(p.disk),
                transfer: Transfer::None,
                status: SyncStatus::Pending(reason),
                row: None,
            },
            Some(&p.line),
        )
    }

    /// Persist a conflict and report it.
    pub(crate) fn conflict_report(
        &self,
        p: &Prepared,
        ctx: ConflictContext,
        server: &ServerSideInfo,
        row: Option<Row>,
    ) -> Result<GameReport> {
        let now = self.now();
        let id = self.with_db(|c| {
            conflict::store(c, &p.line, ctx, p.head.as_ref().map(|h| h.id), server, now)
        })?;
        tracing::info!(game = p.game.0, conflict = id, "save conflict stored");
        Ok(self.finish(
            GameReport {
                game: p.game,
                disk: Some(p.disk),
                transfer: Transfer::None,
                status: SyncStatus::Conflict(id),
                row,
            },
            Some(&p.line),
        ))
    }

    /// Close a line's open conflict that resolved itself (both sides agree).
    pub(crate) fn close_obsolete_conflict(&self, line: &LineKey) -> Result<()> {
        let now = self.now();
        self.with_db(|c| {
            if let Some(open) = conflict::open_for_line(c, line)? {
                conflict::resolve(c, open.id, "obsolete", now)?;
            }
            Ok(())
        })
    }

    /// Store downloaded bytes: write them (backup first, verify, roll back)
    /// and record a clean head version.
    pub(crate) fn write_download(
        &self,
        p: &Prepared,
        unit: &UnitBytes,
        server_ref: &str,
    ) -> Result<SaveVersion> {
        let ctx = self.write_ctx();
        self.with_db(|c| {
            // The blob first, so the bytes are safe even if the write fails.
            self.vault.put_blob(unit)?;
            self.writer
                .write(c, &self.vault, &p.line, &p.target.layout, unit, &ctx)?;
            self.vault.insert(
                c,
                &p.line,
                unit,
                &NewVersion {
                    source: SaveSource::Download,
                    created_at: ctx.now,
                    origin_device: None,
                    session_id: None,
                    dirty: false,
                    parent_id: None,
                    server_ref: Some(server_ref.to_owned()),
                    note: None,
                    head: true,
                },
            )
        })
    }

    /// Follow a server-side deletion: move the local save into the vault.
    pub(crate) fn follow_deletion(&self, p: &Prepared) -> Result<()> {
        let ctx = self.write_ctx();
        self.with_db(|c| {
            self.writer
                .remove(c, &self.vault, &p.line, &p.target.layout, &ctx)?;
            vault::clear_head(c, &p.line)?;
            ledger::forget(c, &p.line, ledger::KIND_SAVE)?;
            Ok(())
        })
    }

    /// The local error of a flow, as a report (pre-launch never fails).
    fn local_error_report(&self, game: GameId, e: &SyncError) -> GameReport {
        let reason = match e {
            SyncError::Unreadable(r) => PendingReason::Unreadable(r.clone()),
            SyncError::WriteFailed { reason, .. } => PendingReason::WriteFailed(reason.clone()),
            SyncError::Server(s) => server_pending(s),
            other => PendingReason::Local(other.to_string()),
        };
        self.finish(GameReport::new(game, SyncStatus::Pending(reason)), None)
    }

    /// One game, lock held: disk check, then the 5.4 or 5.5 strategy.
    async fn sync_locked(
        &self,
        game: GameId,
        target: &SaveTarget,
        mode: CheckMode,
        ctx: ConflictContext,
        deadline: &mut Deadline,
        writes_allowed: bool,
    ) -> Result<GameReport> {
        let p = self.prepare(game, target, mode)?;
        if self.uses_snapshots(target) {
            v55::sync(self, &p, ctx, deadline, writes_allowed).await
        } else {
            v54::sync_one(self, &p, ctx, deadline, writes_allowed).await
        }
    }

    // ------------------------------------------------------------ public API

    /// Pre-launch sync (§3.9, §3.12). Never blocks longer than `budget`: when
    /// the server is offline or slow, the game launches on the local save and
    /// is marked "sync pending". Every launch path must call this (rule 8).
    ///
    /// The game is marked as launching (no background disk writes) until
    /// [`Self::end_session`] or [`Self::launch_aborted`].
    pub async fn pre_launch(
        &self,
        game: GameId,
        player: Option<&str>,
        budget: Budget,
    ) -> PreLaunch {
        let mut deadline = Deadline::new(budget);
        let Some(_guard) = deadline.lock(self.game_mutex(game)).await else {
            self.set_active(game, true);
            return PreLaunch::Launch(self.finish(
                GameReport::new(game, SyncStatus::Pending(PendingReason::Busy)),
                None,
            ));
        };
        let outcome = match self.locate(game, player) {
            Located::Unsupported => {
                Ok(self.finish(GameReport::new(game, SyncStatus::NotSynced), None))
            }
            Located::Unreadable { reason } => Ok(self.finish(
                GameReport::new(game, SyncStatus::Pending(PendingReason::Unreadable(reason))),
                None,
            )),
            Located::Found(target) => {
                self.sync_locked(
                    game,
                    &target,
                    CheckMode::Normal,
                    ConflictContext::PreLaunch,
                    &mut deadline,
                    true,
                )
                .await
            }
        };
        self.set_active(game, true);
        let report = match outcome {
            Ok(r) => r,
            Err(e) => self.local_error_report(game, &e),
        };
        if let SyncStatus::Conflict(id) = report.status
            && let Ok(prompt) = self.prompt(id, ConflictContext::PreLaunch)
        {
            return PreLaunch::Conflict(Box::new(prompt));
        }
        PreLaunch::Launch(report)
    }

    /// The prompt for a stored conflict.
    pub fn prompt(&self, conflict_id: i64, ctx: ConflictContext) -> Result<ConflictPrompt> {
        self.with_db(|c| {
            let conflict = conflict::get(c, conflict_id)?;
            let local = match conflict.local_version_id {
                Some(id) => vault::get(c, id)?,
                None => None,
            };
            Ok(ConflictPrompt {
                conflict,
                local,
                default_choice: match ctx {
                    ConflictContext::SessionEnd => Resolution::KeepMine,
                    _ => Resolution::UseTheirs,
                },
                can_play_without_sync: ctx == ConflictContext::PreLaunch,
            })
        })
    }

    /// The launch did not happen after [`Self::pre_launch`].
    pub fn launch_aborted(&self, game: GameId) {
        self.set_active(game, false);
    }

    /// Start recording a play session (the emulator was started).
    pub fn begin_session(
        &self,
        game: GameId,
        player_id: &str,
        process_ref: Option<&str>,
    ) -> Result<i64> {
        self.set_active(game, true);
        let now = self.now();
        self.with_db(|c| play::begin(c, self.cfg.server_id, game, player_id, process_ref, now))
    }

    /// The session is still alive (for crash recovery).
    pub fn heartbeat(&self, session_id: i64) -> Result<()> {
        let now = self.now();
        self.with_db(|c| play::heartbeat(c, session_id, now))
    }

    /// The file watcher saw a save write during play: cache it in the vault as
    /// a dirty version. Nothing is uploaded mid-session (§3.9).
    pub async fn cache_during_play(&self, session_id: i64) -> Result<DiskOutcome> {
        let row = self.with_db(|c| play::get(c, session_id))?;
        let _guard = self.lock_game(row.game_id).await;
        match self.locate(row.game_id, Some(&row.player_id)) {
            Located::Found(target) => Ok(self
                .prepare(row.game_id, &target, CheckMode::DuringPlay(session_id))?
                .disk),
            Located::Unreadable { reason } => Err(SyncError::Unreadable(reason)),
            Located::Unsupported => Ok(DiskOutcome::Absent),
        }
    }

    /// Session end (§3.9): close the session, cache the save, then push it and
    /// upload play time. The save is durable in the vault before any network
    /// call; it stays dirty until an upload succeeds.
    pub async fn end_session(&self, session_id: i64, end: SessionEnd) -> Result<GameReport> {
        let row = self.with_db(|c| {
            play::end(c, session_id, end.ended_at, end.active_ms, &end.reason)?;
            play::get(c, session_id)
        })?;
        self.set_active(row.game_id, false);
        let report = {
            let _guard = self.lock_game(row.game_id).await;
            self.session_save_work(&row, !end.maybe_open).await
        };
        if let Err(e) = self.upload_play_sessions().await {
            tracing::debug!(error = %e, "play sessions stay queued");
        }
        Ok(report)
    }

    /// Cache, then push. Lock held by the caller.
    async fn session_save_work(
        &self,
        row: &play::PlaySessionRow,
        writes_allowed: bool,
    ) -> GameReport {
        let game = row.game_id;
        let target = match self.locate(game, Some(&row.player_id)) {
            Located::Found(t) => t,
            Located::Unreadable { reason } => {
                // Save work stays undone; recovery retries it.
                return self.finish(
                    GameReport::new(game, SyncStatus::Pending(PendingReason::Unreadable(reason))),
                    None,
                );
            }
            Located::Unsupported => {
                let _ = self.with_db(|c| play::mark_save_work_done(c, row.id));
                return self.finish(GameReport::new(game, SyncStatus::NotSynced), None);
            }
        };
        // 1. Cache (durable).
        let p = match self.prepare(game, &target, CheckMode::SessionEnd(row.id)) {
            Ok(p) => p,
            Err(e) => return self.local_error_report(game, &e),
        };
        // The save is in the vault as a dirty head: the upload is queued.
        if let Err(e) = self.with_db(|c| play::mark_save_work_done(c, row.id)) {
            return self.local_error_report(game, &e);
        }
        // 2. Push.
        let mut deadline = Deadline::unlimited();
        let res = if self.uses_snapshots(&target) {
            v55::sync(
                self,
                &p,
                ConflictContext::SessionEnd,
                &mut deadline,
                writes_allowed,
            )
            .await
        } else {
            v54::sync_one(
                self,
                &p,
                ConflictContext::SessionEnd,
                &mut deadline,
                writes_allowed,
            )
            .await
        };
        res.unwrap_or_else(|e| self.local_error_report(game, &e))
    }

    /// Crash recovery, at app start: close sessions a crash left open, then
    /// cache and push the save of every session whose save work is undone.
    pub async fn recover(&self) -> Result<Vec<GameReport>> {
        let rows = self.with_db(|c| {
            play::close_crashed(c, self.cfg.server_id)?;
            play::awaiting_save_work(c, self.cfg.server_id)
        })?;
        // The newest session per game does the work for all of that game's.
        let mut latest: HashMap<GameId, play::PlaySessionRow> = HashMap::new();
        for r in rows.iter() {
            latest.insert(r.game_id, r.clone());
        }
        let mut games: Vec<_> = latest.into_values().collect();
        games.sort_by_key(|r| r.id);
        let mut out = Vec::new();
        for row in games {
            let _guard = self.lock_game(row.game_id).await;
            let report = self.session_save_work(&row, true).await;
            if !matches!(
                report.status,
                SyncStatus::Pending(PendingReason::Unreadable(_))
            ) {
                self.with_db(|c| {
                    for r in rows.iter().filter(|r| r.game_id == row.game_id) {
                        play::mark_save_work_done(c, r.id)?;
                    }
                    Ok(())
                })?;
            }
            out.push(report);
        }
        if let Err(e) = self.upload_play_sessions().await {
            tracing::debug!(error = %e, "play sessions stay queued");
        }
        Ok(out)
    }

    /// Background reconcile of `games` (§3.9: app start, reconnect, periodic,
    /// manual). Conflicts are stored, never resolved. Games that are running
    /// are skipped. On 5.4, negotiates up to `negotiate_batch` games per call.
    pub async fn reconcile(&self, games: &[GameId]) -> Vec<GameReport> {
        v54::reconcile(self, games).await
    }

    /// Games with work: pending rows, dirty heads, open conflicts.
    pub fn games_needing_sync(&self) -> Result<Vec<GameId>> {
        self.with_db(|c| {
            let mut games: Vec<GameId> = pending::list(c, self.cfg.server_id)?
                .into_iter()
                .map(|p| p.game_id)
                .collect();
            games.extend(vault::games_with_dirty_head(c, self.cfg.server_id)?);
            games.extend(
                conflict::open(c, self.cfg.server_id, None)?
                    .into_iter()
                    .map(|x| x.line.game_id),
            );
            games.sort();
            games.dedup();
            Ok(games)
        })
    }

    pub fn pending(&self) -> Result<Vec<pending::PendingGame>> {
        self.with_db(|c| pending::list(c, self.cfg.server_id))
    }

    pub fn pending_conflicts(&self, game: Option<GameId>) -> Result<Vec<PendingConflict>> {
        self.with_db(|c| conflict::open(c, self.cfg.server_id, game))
    }

    /// Resolve a conflict (§3.11–3.13). "Play without syncing" leaves it open.
    pub async fn resolve_conflict(
        &self,
        conflict_id: i64,
        choice: Resolution,
    ) -> Result<GameReport> {
        let c = self.with_db(|c| conflict::get(c, conflict_id))?;
        if c.resolved_at.is_some() {
            return Err(SyncError::Invalid(format!(
                "conflict {conflict_id} is already resolved"
            )));
        }
        let game = c.line.game_id;
        if choice == Resolution::PlayWithoutSync {
            return Ok(self.finish(
                GameReport::new(game, SyncStatus::Conflict(conflict_id)),
                None,
            ));
        }
        let _guard = self.lock_game(game).await;
        let target = match self.locate(game, None) {
            Located::Found(t) => t,
            Located::Unreadable { reason } => return Err(SyncError::Unreadable(reason)),
            Located::Unsupported => {
                return Err(SyncError::Invalid(
                    "this game's saves cannot be synced".into(),
                ));
            }
        };
        if self.line_for(game, &target) != c.line {
            return Err(SyncError::Invalid(
                "the game now uses a different save line than the conflict".into(),
            ));
        }
        let writes_allowed = !self.has_open_session(game)?;
        let mut deadline = Deadline::unlimited();
        if self.uses_snapshots(&target) {
            v55::resolve(self, &c, &target, choice, &mut deadline, writes_allowed).await
        } else {
            v54::resolve(self, &c, &target, choice, &mut deadline, writes_allowed).await
        }
    }

    /// Upload every pending play session, in batches of 100. Returns how many
    /// the server took (created or already present).
    pub async fn upload_play_sessions(&self) -> Result<usize> {
        let mut done = 0;
        loop {
            let rows = self.with_db(|c| play::outbox(c, self.cfg.server_id, None, play::BATCH))?;
            if rows.is_empty() {
                return Ok(done);
            }
            let entries: Vec<_> = rows.iter().filter_map(play::entry).collect();
            let ingest = self
                .server
                .post_play_sessions(self.cfg.device_id.clone(), entries)
                .await?;
            let n = self.mark_ingested(&rows, &ingest)?;
            done += n;
            if n == 0 {
                // Nothing accepted: stop rather than loop on the same rows.
                return Ok(done);
            }
        }
    }

    pub(crate) fn mark_ingested(
        &self,
        rows: &[play::PlaySessionRow],
        ingest: &crate::server::PlaySessionIngest,
    ) -> Result<usize> {
        use crate::server::IngestStatus;
        let ids: Vec<i64> = ingest
            .results
            .iter()
            .filter(|r| matches!(r.status, IngestStatus::Created | IngestStatus::Skipped))
            .filter_map(|r| rows.get(r.index).map(|row| row.id))
            .collect();
        let now = self.now();
        self.with_db(|c| play::mark_uploaded(c, &ids, now))?;
        Ok(ids.len())
    }

    /// Save history of a game, newest first.
    pub fn history(&self, game: GameId) -> Result<Vec<SaveVersion>> {
        self.with_db(|c| vault::game_history(c, self.cfg.server_id, game))
    }

    /// Pin a version: kept forever. TODO(5.5): also pin its snapshot on the
    /// server (`PATCH /api/snapshots/{id} {is_pinned}`).
    pub fn pin(&self, version: SaveVersionId, pinned: bool) -> Result<()> {
        self.with_db(|c| vault::set_pinned(c, version, pinned))
    }

    /// Export a version to a file (§3.6): the unit's bytes as stored, so a
    /// multi-file unit exports as its zip. Returns the bytes written.
    pub fn export_version(&self, version: SaveVersionId, dest: &std::path::Path) -> Result<u64> {
        let v = self
            .with_db(|c| vault::get(c, version))?
            .ok_or_else(|| SyncError::NotFound(format!("save version {version}")))?;
        let unit = self.vault.load(&v)?;
        std::fs::write(dest, &unit.bytes)?;
        Ok(unit.size())
    }

    /// Restore a version from history (§3.6): written as a new head and
    /// uploaded as a new version, so other devices follow.
    pub async fn restore_version(&self, version: SaveVersionId) -> Result<GameReport> {
        let v = self
            .with_db(|c| vault::get(c, version))?
            .ok_or_else(|| SyncError::NotFound(format!("save version {version}")))?;
        let game = v.line.game_id;
        let _guard = self.lock_game(game).await;
        if self.has_open_session(game)? {
            return Err(SyncError::Invalid(
                "quit the game before restoring a save".into(),
            ));
        }
        let target = match self.locate(game, None) {
            Located::Found(t) => t,
            Located::Unreadable { reason } => return Err(SyncError::Unreadable(reason)),
            Located::Unsupported => {
                return Err(SyncError::Invalid(
                    "this game's saves cannot be synced".into(),
                ));
            }
        };
        let line = self.line_for(game, &target);
        if line != v.line {
            return Err(SyncError::Invalid(
                "the version belongs to another save line".into(),
            ));
        }
        // Make sure whatever is on disk now is in the vault first.
        self.prepare(game, &target, CheckMode::Normal)?;
        let unit = self.vault.load(&v)?;
        let ctx = self.write_ctx();
        self.with_db(|c| {
            let head = vault::head(c, &line)?;
            self.writer
                .write(c, &self.vault, &line, &target.layout, &unit, &ctx)?;
            self.vault.insert(
                c,
                &line,
                &unit,
                &NewVersion {
                    source: SaveSource::Restore,
                    created_at: ctx.now,
                    origin_device: Some(self.cfg.device_id.clone()),
                    session_id: None,
                    dirty: true,
                    parent_id: head.map(|h| h.id),
                    server_ref: None,
                    note: Some(format!("restored from version {}", v.id)),
                    head: true,
                },
            )
        })?;
        let mut deadline = Deadline::unlimited();
        self.sync_locked(
            game,
            &target,
            CheckMode::Normal,
            ConflictContext::Background,
            &mut deadline,
            true,
        )
        .await
    }

    pub(crate) fn server(&self) -> &dyn SaveServer {
        self.server.as_ref()
    }
}

/// The slot (5.4) or channel label (5.5) of a "Keep both" playthrough.
pub(crate) fn keep_both_name(device: &str, at: DateTime<Utc>) -> String {
    format!("From {device}, {}", at.format("%Y-%m-%d %H:%M"))
}
