//! Play sessions over the `play_session` table (design 04 §4.7).
//!
//! The life of a session:
//! 1. [`SessionTracker::begin`] writes the row *before* the emulator starts.
//! 2. [`SessionTracker::attach`] records the process (desktop pid) once it has
//!    started; Android sessions know their package from the start.
//! 3. [`SessionTracker::heartbeat`] refreshes `last_seen_at` while it runs.
//! 4. [`SessionTracker::on_signal`] ends it when a [`SessionSignal`] matches.
//! 5. After the post-session save work, [`SessionTracker::complete_save_work`]
//!    marks it done, and discards it when it was shorter than 30 seconds and
//!    wrote no save.
//!
//! At start-up, [`SessionTracker::recover`] ends sessions RommDeck lost track of
//! (it was killed during play), timing them from the last heartbeat, and returns
//! every ended session whose save work is still pending.
//!
//! **"Maybe open" (Android).** When an Android session ends, the emulator may only
//! be paused with the game still loaded. Its package is marked "maybe open" with
//! that game until another game launches with the same package or the device
//! reboots. Marks are kept in `emulator_maybe_open` with the boot they belong to,
//! so they survive RommDeck being killed.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};
use rd_db::rusqlite::{self, Connection, OptionalExtension, params};
use rd_model::{GameId, ServerId};
use rd_platform::{LaunchHandle, SessionSignal};

/// The time, injectable for tests.
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

/// The system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// How often the caller should call [`SessionTracker::heartbeat`] while a game runs.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct TrackerConfig {
    /// Sessions shorter than this with no save write are discarded.
    pub min_session: Duration,
    /// [`SessionSignal::LauncherResumed`] this soon after a launch is ignored: the
    /// launch is still settling (some devices resume the launcher during the switch).
    pub resume_grace: Duration,
    /// The current boot, for "maybe open" marks. `None` when unknown: marks then
    /// only clear when another game launches with the same package.
    pub boot_id: Option<String>,
}

impl Default for TrackerConfig {
    fn default() -> Self {
        Self {
            min_session: Duration::from_secs(30),
            resume_grace: Duration::from_secs(2),
            boot_id: None,
        }
    }
}

/// Reads Linux's (and Android's) per-boot id. `None` where it is not available.
pub fn current_boot_id() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// What a session runs as. Stored in `play_session.process_ref` as the pid
/// (desktop) or the package name (Android).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ProcessRef {
    Pid(u32),
    Package(String),
}

impl ProcessRef {
    pub fn to_db(&self) -> String {
        match self {
            Self::Pid(pid) => pid.to_string(),
            Self::Package(p) => p.clone(),
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s.parse() {
            Ok(pid) => Self::Pid(pid),
            Err(_) => Self::Package(s.to_owned()),
        }
    }

    pub fn from_handle(handle: &LaunchHandle) -> Self {
        match handle {
            LaunchHandle::Process { pid } => Self::Pid(*pid),
            LaunchHandle::AndroidPackage { package } => Self::Package(package.clone()),
        }
    }
}

/// Row id of a play session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(pub i64);

/// A session about to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    pub server_id: ServerId,
    pub game_id: GameId,
    /// `retroarch:snes9x`.
    pub player_id: String,
    /// The display registry key (design 06).
    pub display_key: Option<String>,
    /// Known before launch on Android (the package); `None` on desktop until [`SessionTracker::attach`].
    pub process: Option<ProcessRef>,
    /// The Android display the game opens on; `None` is the default display (0).
    pub android_display_id: Option<i32>,
}

/// Why a session ended. Stored in `play_session.end_reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    /// The process (tree) exited.
    Exited,
    /// RommDeck's activity came back on the game's display (Android).
    FocusReturned,
    /// Usage stats show the emulator left the foreground (Android).
    UsageStats,
    /// Found open at start-up.
    Recovered,
    /// Too short, and no save was written.
    Discarded,
}

impl EndReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exited => "exited",
            Self::FocusReturned => "focus_returned",
            Self::UsageStats => "usage_stats",
            Self::Recovered => "recovered",
            Self::Discarded => "discarded",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "exited" => Self::Exited,
            "focus_returned" => Self::FocusReturned,
            "usage_stats" => Self::UsageStats,
            "recovered" => Self::Recovered,
            "discarded" => Self::Discarded,
            _ => return None,
        })
    }
}

/// A session that has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndedSession {
    pub id: SessionId,
    pub server_id: ServerId,
    pub game_id: GameId,
    pub player_id: String,
    pub process: Option<ProcessRef>,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub duration: Duration,
    pub reason: EndReason,
}

/// A session still running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenSession {
    pub id: SessionId,
    pub server_id: ServerId,
    pub game_id: GameId,
    pub player_id: String,
    pub display_key: Option<String>,
    pub process: Option<ProcessRef>,
    pub started_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
}

/// What [`SessionTracker::complete_save_work`] decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionFate {
    Kept,
    Discarded,
}

/// A game an Android emulator may still have open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaybeOpen {
    pub package: String,
    pub server_id: ServerId,
    pub game_id: GameId,
    pub session_id: Option<SessionId>,
    pub marked_at: DateTime<Utc>,
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Db(#[from] rusqlite::Error),
    #[error("no play session {0}")]
    NotFound(i64),
    #[error("bad timestamp in play_session: {0}")]
    Timestamp(String),
}

pub type Result<T> = std::result::Result<T, SessionError>;

fn ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn parse_ts(s: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|_| SessionError::Timestamp(s.to_owned()))
}

fn span(from: DateTime<Utc>, to: DateTime<Utc>) -> Duration {
    (to - from).to_std().unwrap_or_default()
}

/// In-memory facts about running sessions that the table does not hold.
#[derive(Debug, Clone, Copy)]
struct Running {
    android_display_id: i32,
    attached_at: DateTime<Utc>,
}

/// Records play sessions. Cheap to share: clone the `Arc` it lives in.
pub struct SessionTracker {
    clock: Arc<dyn Clock>,
    config: TrackerConfig,
    running: Mutex<HashMap<SessionId, Running>>,
    /// Pids that exited before [`SessionTracker::attach`] recorded them (a launch
    /// that failed at once races the attach). Bounded; oldest dropped first.
    early_exits: Mutex<Vec<u32>>,
}

/// How many unmatched exits [`SessionTracker`] remembers.
const EARLY_EXITS_KEPT: usize = 32;

impl SessionTracker {
    pub fn new(clock: Arc<dyn Clock>, config: TrackerConfig) -> Self {
        Self {
            clock,
            config,
            running: Mutex::new(HashMap::new()),
            early_exits: Mutex::new(Vec::new()),
        }
    }

    pub fn with_system_clock(config: TrackerConfig) -> Self {
        Self::new(Arc::new(SystemClock), config)
    }

    fn running(&self) -> std::sync::MutexGuard<'_, HashMap<SessionId, Running>> {
        self.running.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Writes the session row. Call before starting the emulator.
    pub fn begin(&self, conn: &Connection, s: &NewSession) -> Result<SessionId> {
        let now = self.clock.now();
        conn.execute(
            "INSERT INTO play_session (server_id, game_id, player_id, display_key, process_ref, started_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                s.server_id.0,
                s.game_id.0,
                s.player_id,
                s.display_key,
                s.process.as_ref().map(ProcessRef::to_db),
                ts(now)
            ],
        )?;
        let id = SessionId(conn.last_insert_rowid());
        self.running().insert(
            id,
            Running {
                android_display_id: s.android_display_id.unwrap_or(0),
                attached_at: now,
            },
        );
        if let Some(ProcessRef::Package(package)) = &s.process {
            // Launching a game replaces whatever the emulator had open.
            self.clear_maybe_open(conn, package)?;
        }
        Ok(id)
    }

    /// Records what the session runs as, once the launcher has started it.
    /// Returns the ended session when its process had already exited (its
    /// [`SessionSignal::ProcessExited`] arrived before this call).
    pub fn attach(
        &self,
        conn: &Connection,
        id: SessionId,
        handle: &LaunchHandle,
    ) -> Result<Option<EndedSession>> {
        let process = ProcessRef::from_handle(handle);
        let changed = conn.execute(
            "UPDATE play_session SET process_ref = ?2 WHERE id = ?1 AND ended_at IS NULL",
            params![id.0, process.to_db()],
        )?;
        if changed == 0 {
            return Err(SessionError::NotFound(id.0));
        }
        if let Some(r) = self.running().get_mut(&id) {
            r.attached_at = self.clock.now();
        }
        match &process {
            ProcessRef::Package(package) => self.clear_maybe_open(conn, package)?,
            ProcessRef::Pid(pid) => {
                let exited = {
                    let mut early = self.early_exits.lock().unwrap_or_else(|p| p.into_inner());
                    let found = early.iter().position(|p| p == pid);
                    found.map(|i| early.remove(i)).is_some()
                };
                if exited {
                    return self.end(conn, id, EndReason::Exited);
                }
            }
        }
        Ok(None)
    }

    /// The launch failed: forget the session.
    pub fn abort(&self, conn: &Connection, id: SessionId) -> Result<()> {
        conn.execute(
            "DELETE FROM play_session WHERE id = ?1 AND ended_at IS NULL",
            [id.0],
        )?;
        self.running().remove(&id);
        Ok(())
    }

    /// Refreshes `last_seen_at` of a running session.
    pub fn heartbeat(&self, conn: &Connection, id: SessionId) -> Result<()> {
        conn.execute(
            "UPDATE play_session SET last_seen_at = ?2 WHERE id = ?1 AND ended_at IS NULL",
            params![id.0, ts(self.clock.now())],
        )?;
        Ok(())
    }

    /// Refreshes every running session. Returns how many there are.
    pub fn heartbeat_all(&self, conn: &Connection) -> Result<usize> {
        Ok(conn.execute(
            "UPDATE play_session SET last_seen_at = ?1 WHERE ended_at IS NULL",
            [ts(self.clock.now())],
        )?)
    }

    pub fn open_sessions(&self, conn: &Connection) -> Result<Vec<OpenSession>> {
        let mut stmt = conn.prepare(
            "SELECT id, server_id, game_id, player_id, display_key, process_ref, started_at, last_seen_at
             FROM play_session WHERE ended_at IS NULL ORDER BY id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(
                |(id, server, game, player, display, process, started, seen)| {
                    Ok(OpenSession {
                        id: SessionId(id),
                        server_id: ServerId(server),
                        game_id: GameId(game),
                        player_id: player,
                        display_key: display,
                        process: process.as_deref().map(ProcessRef::from_db),
                        started_at: parse_ts(&started)?,
                        last_seen_at: parse_ts(&seen)?,
                    })
                },
            )
            .collect()
    }

    /// Ends the running sessions `signal` points at.
    pub fn on_signal(
        &self,
        conn: &Connection,
        signal: &SessionSignal,
    ) -> Result<Vec<EndedSession>> {
        let now = self.clock.now();
        let open = self.open_sessions(conn)?;
        let mut ended = Vec::new();
        for s in open {
            let reason = match (signal, &s.process) {
                (SessionSignal::ProcessExited { pid, .. }, Some(ProcessRef::Pid(p)))
                    if p == pid =>
                {
                    Some(EndReason::Exited)
                }
                (
                    SessionSignal::PackageLeftForeground { package },
                    Some(ProcessRef::Package(p)),
                ) if p == package => Some(EndReason::UsageStats),
                (SessionSignal::LauncherResumed { display_id }, Some(ProcessRef::Package(_))) => {
                    let running = self.running().get(&s.id).copied();
                    let game_display = running.map_or(0, |r| r.android_display_id);
                    let settling = running
                        .is_some_and(|r| span(r.attached_at, now) < self.config.resume_grace);
                    (game_display == *display_id && !settling).then_some(EndReason::FocusReturned)
                }
                _ => None,
            };
            if let Some(reason) = reason
                && let Some(e) = self.end(conn, s.id, reason)?
            {
                ended.push(e);
            }
        }
        if let SessionSignal::ProcessExited { pid, .. } = signal
            && ended.is_empty()
        {
            let mut early = self.early_exits.lock().unwrap_or_else(|p| p.into_inner());
            if early.len() >= EARLY_EXITS_KEPT {
                early.remove(0);
            }
            early.push(*pid);
        }
        Ok(ended)
    }

    /// Ends a session now. `None` when it had already ended.
    pub fn end(
        &self,
        conn: &Connection,
        id: SessionId,
        reason: EndReason,
    ) -> Result<Option<EndedSession>> {
        let now = self.clock.now();
        self.close(conn, id, now, reason)
    }

    fn close(
        &self,
        conn: &Connection,
        id: SessionId,
        ended_at: DateTime<Utc>,
        reason: EndReason,
    ) -> Result<Option<EndedSession>> {
        let row: Option<(i64, i64, String, Option<String>, String)> = conn
            .query_row(
                "SELECT server_id, game_id, player_id, process_ref, started_at FROM play_session
                 WHERE id = ?1 AND ended_at IS NULL",
                [id.0],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((server, game, player, process, started)) = row else {
            return Ok(None);
        };
        let started_at = parse_ts(&started)?;
        let ended_at = ended_at.max(started_at);
        let duration = span(started_at, ended_at);
        conn.execute(
            "UPDATE play_session SET ended_at = ?2, last_seen_at = ?2, duration_ms = ?3, end_reason = ?4
             WHERE id = ?1 AND ended_at IS NULL",
            params![id.0, ts(ended_at), duration.as_millis() as i64, reason.as_str()],
        )?;
        self.running().remove(&id);
        let process = process.as_deref().map(ProcessRef::from_db);
        let ended = EndedSession {
            id,
            server_id: ServerId(server),
            game_id: GameId(game),
            player_id: player,
            process,
            started_at,
            ended_at,
            duration,
            reason,
        };
        if let Some(ProcessRef::Package(package)) = &ended.process {
            self.mark_maybe_open(conn, package, &ended)?;
        }
        tracing::info!(
            session = id.0,
            reason = reason.as_str(),
            ms = duration.as_millis() as u64,
            "play session ended"
        );
        Ok(Some(ended))
    }

    /// Records that the post-session save work ran. A session shorter than the
    /// minimum that wrote no save is discarded (`end_reason = discarded`), so its
    /// play time is never uploaded.
    pub fn complete_save_work(
        &self,
        conn: &Connection,
        id: SessionId,
        save_written: bool,
    ) -> Result<SessionFate> {
        let duration_ms: Option<Option<i64>> = conn
            .query_row(
                "SELECT duration_ms FROM play_session WHERE id = ?1 AND ended_at IS NOT NULL",
                [id.0],
                |r| r.get(0),
            )
            .optional()?;
        let Some(duration_ms) = duration_ms else {
            return Err(SessionError::NotFound(id.0));
        };
        let short = duration_ms.unwrap_or(0) < self.config.min_session.as_millis() as i64;
        let fate = if short && !save_written {
            SessionFate::Discarded
        } else {
            SessionFate::Kept
        };
        conn.execute(
            "UPDATE play_session SET save_work_done = 1,
                 end_reason = CASE WHEN ?2 THEN 'discarded' ELSE end_reason END
             WHERE id = ?1",
            params![id.0, fate == SessionFate::Discarded],
        )?;
        Ok(fate)
    }

    /// At start-up: ends every session left open, timed from its last heartbeat
    /// (`end_reason = recovered`), and returns every ended session whose save work
    /// has not run, oldest first.
    pub fn recover(&self, conn: &Connection) -> Result<Vec<EndedSession>> {
        for s in self.open_sessions(conn)? {
            self.close(conn, s.id, s.last_seen_at, EndReason::Recovered)?;
        }
        self.pending_save_work(conn)
    }

    /// Ended sessions whose save work has not run, oldest first.
    pub fn pending_save_work(&self, conn: &Connection) -> Result<Vec<EndedSession>> {
        let mut stmt = conn.prepare(
            "SELECT id, server_id, game_id, player_id, process_ref, started_at, ended_at, duration_ms, end_reason
             FROM play_session WHERE ended_at IS NOT NULL AND save_work_done = 0 ORDER BY id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                    r.get::<_, Option<String>>(8)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(
                |(id, server, game, player, process, started, ended, ms, reason)| {
                    Ok(EndedSession {
                        id: SessionId(id),
                        server_id: ServerId(server),
                        game_id: GameId(game),
                        player_id: player,
                        process: process.as_deref().map(ProcessRef::from_db),
                        started_at: parse_ts(&started)?,
                        ended_at: parse_ts(&ended)?,
                        duration: Duration::from_millis(ms.unwrap_or(0).max(0) as u64),
                        reason: reason
                            .as_deref()
                            .and_then(EndReason::parse)
                            .unwrap_or(EndReason::Recovered),
                    })
                },
            )
            .collect()
    }

    // ---------- "Maybe open" (Android) ----------

    fn mark_maybe_open(&self, conn: &Connection, package: &str, s: &EndedSession) -> Result<()> {
        conn.execute(
            "INSERT INTO emulator_maybe_open (package, server_id, game_id, session_id, marked_at, boot_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (package) DO UPDATE SET server_id = excluded.server_id, game_id = excluded.game_id,
                 session_id = excluded.session_id, marked_at = excluded.marked_at, boot_id = excluded.boot_id",
            params![
                package,
                s.server_id.0,
                s.game_id.0,
                s.id.0,
                ts(self.clock.now()),
                self.config.boot_id
            ],
        )?;
        Ok(())
    }

    fn clear_maybe_open(&self, conn: &Connection, package: &str) -> Result<()> {
        conn.execute(
            "DELETE FROM emulator_maybe_open WHERE package = ?1",
            [package],
        )?;
        Ok(())
    }

    /// Drops marks from an earlier boot. Call at start-up. Returns how many went.
    pub fn forget_marks_from_other_boots(&self, conn: &Connection) -> Result<usize> {
        let Some(boot) = &self.config.boot_id else {
            return Ok(0);
        };
        Ok(conn.execute(
            "DELETE FROM emulator_maybe_open WHERE boot_id IS NOT NULL AND boot_id <> ?1",
            [boot],
        )?)
    }

    /// Every game an emulator may still have open.
    pub fn maybe_open(&self, conn: &Connection) -> Result<Vec<MaybeOpen>> {
        let mut stmt = conn.prepare(
            "SELECT package, server_id, game_id, session_id, marked_at FROM emulator_maybe_open ORDER BY package",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(package, server, game, session, marked)| {
                Ok(MaybeOpen {
                    package,
                    server_id: ServerId(server),
                    game_id: GameId(game),
                    session_id: session.map(SessionId),
                    marked_at: parse_ts(&marked)?,
                })
            })
            .collect()
    }

    /// Whether some emulator may still have this game open. Background sync must
    /// not write its saves while this is true (design 03 §3.9).
    pub fn is_maybe_open(&self, conn: &Connection, server: ServerId, game: GameId) -> Result<bool> {
        Ok(conn
            .query_row(
                "SELECT 1 FROM emulator_maybe_open WHERE server_id = ?1 AND game_id = ?2 LIMIT 1",
                params![server.0, game.0],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// Whether the game is open right now or may still be (running session or mark).
    pub fn is_in_use(&self, conn: &Connection, server: ServerId, game: GameId) -> Result<bool> {
        let running: bool = conn
            .query_row(
                "SELECT 1 FROM play_session WHERE server_id = ?1 AND game_id = ?2 AND ended_at IS NULL LIMIT 1",
                params![server.0, game.0],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        Ok(running || self.is_maybe_open(conn, server, game)?)
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    /// A clock the test moves by hand.
    struct TestClock(Mutex<DateTime<Utc>>);

    impl TestClock {
        fn at(t: DateTime<Utc>) -> Arc<Self> {
            Arc::new(Self(Mutex::new(t)))
        }
        fn advance(&self, secs: i64) {
            *self.0.lock().unwrap() += chrono::Duration::seconds(secs);
        }
    }

    impl Clock for TestClock {
        fn now(&self) -> DateTime<Utc> {
            *self.0.lock().unwrap()
        }
    }

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 30, 12, 0, 0).unwrap()
    }

    fn setup(config: TrackerConfig) -> (Connection, Arc<TestClock>, SessionTracker) {
        let clock = TestClock::at(t0());
        let tracker = SessionTracker::new(clock.clone(), config);
        (rd_db::open_in_memory().unwrap(), clock, tracker)
    }

    fn desktop(game: i64) -> NewSession {
        NewSession {
            server_id: ServerId(1),
            game_id: GameId(game),
            player_id: "retroarch:snes9x".into(),
            display_key: Some("edid:abc".into()),
            process: None,
            android_display_id: None,
        }
    }

    fn android(game: i64, package: &str, display: Option<i32>) -> NewSession {
        NewSession {
            server_id: ServerId(1),
            game_id: GameId(game),
            player_id: "retroarch:mgba".into(),
            display_key: None,
            process: Some(ProcessRef::Package(package.into())),
            android_display_id: display,
        }
    }

    #[test]
    fn desktop_session_ends_when_its_process_exits() {
        let (conn, clock, tracker) = setup(TrackerConfig::default());
        let id = tracker.begin(&conn, &desktop(7)).unwrap();
        assert_eq!(tracker.open_sessions(&conn).unwrap()[0].process, None);
        tracker
            .attach(&conn, id, &LaunchHandle::Process { pid: 4242 })
            .unwrap();
        clock.advance(60);
        tracker.heartbeat(&conn, id).unwrap();
        assert_eq!(
            tracker.open_sessions(&conn).unwrap()[0].last_seen_at,
            t0() + chrono::Duration::seconds(60)
        );
        clock.advance(65);

        // Another process exiting changes nothing.
        let other = SessionSignal::ProcessExited {
            pid: 1,
            code: Some(0),
        };
        assert!(tracker.on_signal(&conn, &other).unwrap().is_empty());

        let ended = tracker
            .on_signal(
                &conn,
                &SessionSignal::ProcessExited {
                    pid: 4242,
                    code: Some(0),
                },
            )
            .unwrap();
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].reason, EndReason::Exited);
        assert_eq!(ended[0].duration, Duration::from_secs(125));
        assert_eq!(ended[0].process, Some(ProcessRef::Pid(4242)));
        assert!(tracker.open_sessions(&conn).unwrap().is_empty());
        // Ending twice is a no-op.
        assert_eq!(tracker.end(&conn, id, EndReason::Exited).unwrap(), None);

        assert_eq!(tracker.pending_save_work(&conn).unwrap().len(), 1);
        assert_eq!(
            tracker.complete_save_work(&conn, id, false).unwrap(),
            SessionFate::Kept
        );
        assert!(tracker.pending_save_work(&conn).unwrap().is_empty());
        let (reason, ms): (String, i64) = conn
            .query_row(
                "SELECT end_reason, duration_ms FROM play_session WHERE id = ?1",
                [id.0],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((reason.as_str(), ms), ("exited", 125_000));
    }

    #[test]
    fn an_exit_seen_before_attach_ends_the_session_on_attach() {
        let (conn, clock, tracker) = setup(TrackerConfig::default());
        let id = tracker.begin(&conn, &desktop(7)).unwrap();
        clock.advance(1);
        let signal = SessionSignal::ProcessExited {
            pid: 99,
            code: Some(1),
        };
        assert!(tracker.on_signal(&conn, &signal).unwrap().is_empty());
        let ended = tracker
            .attach(&conn, id, &LaunchHandle::Process { pid: 99 })
            .unwrap()
            .expect("ended on attach");
        assert_eq!(ended.reason, EndReason::Exited);
        assert_eq!(ended.duration, Duration::from_secs(1));
        assert!(tracker.open_sessions(&conn).unwrap().is_empty());
        // The remembered exit is used once.
        let again = tracker.begin(&conn, &desktop(8)).unwrap();
        assert_eq!(
            tracker
                .attach(&conn, again, &LaunchHandle::Process { pid: 99 })
                .unwrap(),
            None
        );
    }

    #[test]
    fn short_sessions_are_discarded_only_without_a_save_write() {
        let (conn, clock, tracker) = setup(TrackerConfig::default());
        let mut fates = Vec::new();
        for (secs, saved) in [
            (10, false),
            (10, true),
            (29, false),
            (30, false),
            (300, false),
        ] {
            let id = tracker.begin(&conn, &desktop(secs)).unwrap();
            clock.advance(secs);
            tracker.end(&conn, id, EndReason::Exited).unwrap().unwrap();
            fates.push(tracker.complete_save_work(&conn, id, saved).unwrap());
        }
        use SessionFate::*;
        assert_eq!(fates, [Discarded, Kept, Discarded, Kept, Kept]);
        let discarded: i64 = conn
            .query_row(
                "SELECT count(*) FROM play_session WHERE end_reason = 'discarded'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(discarded, 2);
        assert!(matches!(
            tracker.complete_save_work(&conn, SessionId(999), false),
            Err(SessionError::NotFound(999))
        ));
    }

    #[test]
    fn recovery_ends_open_sessions_at_the_last_heartbeat() {
        let (conn, clock, tracker) = setup(TrackerConfig::default());
        let id = tracker
            .begin(&conn, &android(3, "com.retroarch", None))
            .unwrap();
        clock.advance(600);
        tracker.heartbeat_all(&conn).unwrap();
        clock.advance(3_600); // RommDeck was killed; an hour passes.

        // A new tracker at start-up (nothing in memory).
        let restarted = SessionTracker::new(clock.clone(), TrackerConfig::default());
        let pending = restarted.recover(&conn).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, id);
        assert_eq!(pending[0].reason, EndReason::Recovered);
        assert_eq!(pending[0].duration, Duration::from_secs(600));
        assert_eq!(pending[0].ended_at, t0() + chrono::Duration::seconds(600));
        // The emulator may still hold the game.
        assert!(
            restarted
                .is_maybe_open(&conn, ServerId(1), GameId(3))
                .unwrap()
        );
        // Recovery again finds the same pending work until it is done.
        assert_eq!(restarted.recover(&conn).unwrap().len(), 1);
        restarted.complete_save_work(&conn, id, true).unwrap();
        assert!(restarted.recover(&conn).unwrap().is_empty());
    }

    #[test]
    fn android_sessions_end_when_the_launcher_returns_on_the_game_display() {
        let (conn, clock, tracker) = setup(TrackerConfig::default());
        let id = tracker
            .begin(&conn, &android(5, "com.retroarch.aarch64", Some(1)))
            .unwrap();
        tracker
            .attach(
                &conn,
                id,
                &LaunchHandle::AndroidPackage {
                    package: "com.retroarch.aarch64".into(),
                },
            )
            .unwrap();
        // Resumed during the launch: ignored.
        clock.advance(1);
        assert!(
            tracker
                .on_signal(&conn, &SessionSignal::LauncherResumed { display_id: 1 })
                .unwrap()
                .is_empty()
        );
        clock.advance(120);
        // The Control screen (display 0) resuming does not end a game on display 1.
        assert!(
            tracker
                .on_signal(&conn, &SessionSignal::LauncherResumed { display_id: 0 })
                .unwrap()
                .is_empty()
        );
        let ended = tracker
            .on_signal(&conn, &SessionSignal::LauncherResumed { display_id: 1 })
            .unwrap();
        assert_eq!(ended.len(), 1);
        assert_eq!(ended[0].reason, EndReason::FocusReturned);
        assert_eq!(ended[0].duration, Duration::from_secs(121));
    }

    #[test]
    fn android_sessions_end_on_usage_stats() {
        let (conn, clock, tracker) = setup(TrackerConfig::default());
        tracker
            .begin(&conn, &android(5, "com.retroarch", None))
            .unwrap();
        clock.advance(40);
        let other = SessionSignal::PackageLeftForeground {
            package: "me.magnum.melonds".into(),
        };
        assert!(tracker.on_signal(&conn, &other).unwrap().is_empty());
        let ended = tracker
            .on_signal(
                &conn,
                &SessionSignal::PackageLeftForeground {
                    package: "com.retroarch".into(),
                },
            )
            .unwrap();
        assert_eq!(ended[0].reason, EndReason::UsageStats);
    }

    #[test]
    fn maybe_open_marks_follow_the_package() {
        let config = TrackerConfig {
            boot_id: Some("boot-a".into()),
            ..Default::default()
        };
        let (conn, clock, tracker) = setup(config);
        let a = tracker
            .begin(&conn, &android(1, "com.retroarch", None))
            .unwrap();
        assert!(tracker.is_in_use(&conn, ServerId(1), GameId(1)).unwrap());
        assert!(
            !tracker
                .is_maybe_open(&conn, ServerId(1), GameId(1))
                .unwrap()
        );
        clock.advance(100);
        tracker.end(&conn, a, EndReason::FocusReturned).unwrap();
        assert!(
            tracker
                .is_maybe_open(&conn, ServerId(1), GameId(1))
                .unwrap()
        );
        let marks = tracker.maybe_open(&conn).unwrap();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].package, "com.retroarch");
        assert_eq!(marks[0].session_id, Some(a));

        // Desktop sessions never mark anything.
        let d = tracker.begin(&conn, &desktop(9)).unwrap();
        tracker
            .attach(&conn, d, &LaunchHandle::Process { pid: 77 })
            .unwrap();
        tracker.end(&conn, d, EndReason::Exited).unwrap();
        assert!(
            !tracker
                .is_maybe_open(&conn, ServerId(1), GameId(9))
                .unwrap()
        );

        // Another game in the same emulator replaces the mark.
        let b = tracker
            .begin(&conn, &android(2, "com.retroarch", None))
            .unwrap();
        assert!(
            !tracker
                .is_maybe_open(&conn, ServerId(1), GameId(1))
                .unwrap()
        );
        clock.advance(100);
        tracker.end(&conn, b, EndReason::FocusReturned).unwrap();
        assert!(
            tracker
                .is_maybe_open(&conn, ServerId(1), GameId(2))
                .unwrap()
        );

        // Same boot: kept. After a reboot: gone.
        assert_eq!(tracker.forget_marks_from_other_boots(&conn).unwrap(), 0);
        let rebooted = SessionTracker::new(
            clock.clone(),
            TrackerConfig {
                boot_id: Some("boot-b".into()),
                ..Default::default()
            },
        );
        assert_eq!(rebooted.forget_marks_from_other_boots(&conn).unwrap(), 1);
        assert!(rebooted.maybe_open(&conn).unwrap().is_empty());
    }

    #[test]
    fn aborted_launches_leave_no_session() {
        let (conn, _clock, tracker) = setup(TrackerConfig::default());
        let id = tracker.begin(&conn, &desktop(1)).unwrap();
        tracker.abort(&conn, id).unwrap();
        assert!(tracker.open_sessions(&conn).unwrap().is_empty());
        assert!(tracker.recover(&conn).unwrap().is_empty());
        assert!(matches!(
            tracker.attach(&conn, id, &LaunchHandle::Process { pid: 1 }),
            Err(SessionError::NotFound(_))
        ));
    }

    #[test]
    fn process_refs_round_trip() {
        for p in [
            ProcessRef::Pid(123),
            ProcessRef::Package("com.retroarch".into()),
        ] {
            assert_eq!(ProcessRef::from_db(&p.to_db()), p);
        }
        for r in [
            EndReason::Exited,
            EndReason::FocusReturned,
            EndReason::UsageStats,
            EndReason::Recovered,
            EndReason::Discarded,
        ] {
            assert_eq!(EndReason::parse(r.as_str()), Some(r));
        }
    }
}
