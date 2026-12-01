//! Persistent download queue: per-file ranged downloads, resume,
//! verification, m3u generation, extraction (design 02 §2.6).
//!
//! [`DownloadManager`] installs RomM games into a library root, file by file
//! through `GET /api/roms/{file_id}/files/content/{name}`:
//!
//! 1. each file is written to `<target>.part` next to its target (same
//!    volume), resuming with `Range` + `If-Range` from what is on disk;
//! 2. a 200 to a ranged request starts the part over; a 416 whose total
//!    equals the part's size means the part is complete;
//! 3. every file is checked (size, then SHA-1, else MD5, else CRC32) and
//!    renamed into place;
//! 4. zips are extracted when the policy asks, and a multi-disc game gets an
//!    `.m3u` in natural disc order when the policy asks.
//!
//! The queue lives in the `install` and `download` tables, so it survives
//! restarts. Two games download at once, highest priority first ("Play now"
//! jumps ahead); the user can reorder the games waiting ([`order`]);
//! transient failures retry with exponential back-off (being offline never
//! gives up), and each step is reported as a [`DownloadEvent`].

mod extract;
mod failure;
pub mod order;
pub mod plan;
mod queue;
pub mod verify;
mod worker;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rd_library::Db;
use rd_model::{FileCategory, GameId, InstallState, RootId, ServerId};
use rd_romm::RommClient;
use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, mpsc::UnboundedSender};

pub use extract::extract_zip;
pub use failure::Failure;
pub use queue::part_path;

/// Games downloaded at once.
pub const CONCURRENT_GAMES: usize = 2;

/// What to do with a game's files after download.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InstallPolicy {
    /// Write an `.m3u` listing the discs of a multi-disc game (catalog flag
    /// `wants_m3u` of the chosen player).
    pub make_m3u: bool,
    /// Extract zip files (the chosen player cannot open archives). The
    /// archive is deleted once extracted.
    pub extract_archives: bool,
}

/// How to queue a game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EnqueueOptions {
    /// File categories to take; empty means the default (`game` or none).
    pub include_categories: Vec<FileCategory>,
    /// "Download and play": goes to the front of the queue, and
    /// [`DownloadEvent::Installed`] says so.
    pub play_when_ready: bool,
    /// Higher downloads sooner.
    pub priority: i32,
    pub policy: InstallPolicy,
}

/// What the queue reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadEvent {
    /// Bytes received of the game's whole download (throttled), and the
    /// smoothed speed once it is known.
    Progress {
        game_id: i64,
        received: u64,
        total: u64,
        bytes_per_sec: Option<u64>,
    },
    /// The game's install state changed.
    StateChanged { game_id: i64, state: InstallState },
    /// The game is installed (after `StateChanged(Installed)`).
    Installed { game_id: i64, play_when_ready: bool },
    /// The download gave up (after `StateChanged(Failed)`); `resume` retries.
    Failed { game_id: i64, failure: Failure },
}

/// One game in the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadStatus {
    pub game_id: i64,
    pub received: u64,
    pub total: u64,
    pub state: InstallState,
    /// Why the last attempt failed (a queued game retrying) or why the
    /// download gave up.
    pub error: Option<Failure>,
    /// The smoothed speed of a running download, once known.
    pub bytes_per_sec: Option<u64>,
    /// Seconds left at that speed.
    pub eta_secs: Option<u64>,
}

/// Why a game could not be queued. Returned inside `anyhow::Error`; use
/// `downcast_ref::<DownloadError>()` to show a specific message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    #[error("game {0} is not in the library")]
    UnknownGame(i64),
    #[error("game {0} is no longer on the server")]
    NotOnServer(i64),
    #[error("library folder {0} does not exist")]
    UnknownRoot(i64),
    #[error("game {0} has no files to download")]
    NothingToDownload(i64),
    #[error("not enough free space: {needed} bytes needed, {available} available")]
    NotEnoughSpace { needed: u64, available: u64 },
}

/// Control word of a running job.
const RUN: u8 = 0;
const PAUSE: u8 = 1;
const CANCEL: u8 = 2;
const SHUTDOWN: u8 = 3;

/// A game a worker is running.
pub(crate) struct Active {
    control: AtomicU8,
    received: AtomicU64,
    total: AtomicU64,
    started: Instant,
    meter: Mutex<order::RateMeter>,
}

impl Active {
    fn new() -> Self {
        Self {
            control: AtomicU8::new(RUN),
            received: AtomicU64::new(0),
            total: AtomicU64::new(0),
            started: Instant::now(),
            meter: Mutex::new(order::RateMeter::default()),
        }
    }

    fn stopped(&self) -> bool {
        self.control.load(Ordering::Relaxed) != RUN
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// Record the bytes received so far; returns the smoothed speed.
    pub(crate) fn sample(&self, received: u64) -> Option<u64> {
        let now = self.now_ms();
        self.meter.lock().ok()?.sample(received, now)
    }

    fn rate(&self) -> Option<u64> {
        let now = self.now_ms();
        self.meter.lock().ok()?.rate_at(now)
    }
}

pub(crate) struct Inner {
    db: Db,
    client: Arc<RommClient>,
    server: ServerId,
    tmp_dir: PathBuf,
    events: UnboundedSender<DownloadEvent>,
    notify: Notify,
    active: Mutex<HashMap<i64, Arc<Active>>>,
    started: AtomicBool,
    shutdown: AtomicBool,
    /// First retry delay; doubles per attempt.
    retry_base_ms: AtomicU64,
}

/// First retry delay of a failed download.
pub const RETRY_BASE: std::time::Duration = std::time::Duration::from_secs(2);

/// The download queue for one server.
pub struct DownloadManager {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for DownloadManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadManager")
            .field("server", &self.inner.server)
            .finish_non_exhaustive()
    }
}

impl DownloadManager {
    /// A manager for `server_id`'s games. `tmp_dir` is scratch space for the
    /// queue; part files are written next to their targets instead, so they
    /// are on the same volume and rename atomically (design 02 §2.6).
    pub fn new(
        db: Db,
        client: Arc<RommClient>,
        server_id: ServerId,
        tmp_dir: PathBuf,
        events: UnboundedSender<DownloadEvent>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                client,
                server: server_id,
                tmp_dir,
                events,
                notify: Notify::new(),
                active: Mutex::new(HashMap::new()),
                started: AtomicBool::new(false),
                shutdown: AtomicBool::new(false),
                retry_base_ms: AtomicU64::new(RETRY_BASE.as_millis() as u64),
            }),
        }
    }

    /// Change the first retry delay (it doubles per attempt). For tests.
    #[doc(hidden)]
    pub fn set_retry_base(&self, base: std::time::Duration) {
        self.inner
            .retry_base_ms
            .store(base.as_millis() as u64, Ordering::Relaxed);
    }

    /// The scratch folder given to [`DownloadManager::new`].
    pub fn tmp_dir(&self) -> &Path {
        &self.inner.tmp_dir
    }

    /// Spawn workers (2 concurrent) on the current tokio runtime; resumes
    /// queued/interrupted downloads from the DB. Calling it again does nothing.
    pub fn start(&self) {
        if self.inner.started.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Err(e) = self
            .inner
            .with_db(|conn| Ok(queue::recover(conn, self.inner.server)?))
        {
            tracing::warn!(error = %e, "could not recover interrupted downloads");
        }
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            tracing::error!("DownloadManager::start needs a tokio runtime");
            self.inner.started.store(false, Ordering::SeqCst);
            return;
        };
        for _ in 0..CONCURRENT_GAMES {
            handle.spawn(worker::run(self.inner.clone()));
        }
    }

    /// Queue a game for download into `root`. Fails if the game is unknown or
    /// gone from the server, has no files to take, or the root lacks the
    /// space (size + 10%). Queuing an installed game does nothing; queuing a
    /// queued one only raises its priority (and "Play now" resumes it).
    pub fn enqueue_game(
        &self,
        game: GameId,
        root: RootId,
        options: EnqueueOptions,
    ) -> anyhow::Result<()> {
        let outcome = self
            .inner
            .with_db(|conn| queue::enqueue(conn, self.inner.server, game, root, &options))?;
        match outcome {
            queue::Enqueued::Queued | queue::Enqueued::AlreadyQueued { resumed: true } => {
                self.inner.emit(DownloadEvent::StateChanged {
                    game_id: game.0,
                    state: InstallState::Queued,
                });
            }
            queue::Enqueued::AlreadyQueued { resumed: false }
            | queue::Enqueued::AlreadyInstalled => {}
        }
        self.inner.notify.notify_waiters();
        Ok(())
    }

    /// Give a queued game a new priority (higher downloads sooner). A
    /// running download is not interrupted.
    pub fn set_priority(&self, game: GameId, priority: i32) -> anyhow::Result<()> {
        self.inner.with_db(|conn| {
            Ok(queue::set_priority(
                conn,
                self.inner.server,
                game,
                priority,
            )?)
        })?;
        self.inner.notify.notify_waiters();
        Ok(())
    }

    /// Reorder the queue: move a waiting (queued or paused) game to
    /// position `to` among the waiting games, 0 being the next to start.
    /// The order is stored as priorities, so it survives restarts; running
    /// downloads are not interrupted (see [`order`]). Returns false when the
    /// game is not waiting.
    pub fn move_in_queue(&self, game: GameId, to: usize) -> anyhow::Result<bool> {
        let moved = self
            .inner
            .with_db(|conn| Ok(queue::move_waiting(conn, self.inner.server, game, to)?))?;
        if moved {
            self.inner.notify.notify_waiters();
        }
        Ok(moved)
    }

    /// Pause a queued or running download (the part file stays).
    pub fn pause(&self, game: GameId) -> anyhow::Result<()> {
        let paused = self
            .inner
            .with_db(|conn| Ok(queue::pause(conn, self.inner.server, game)?))?;
        if paused {
            self.inner.signal(game.0, PAUSE);
            self.inner.emit(DownloadEvent::StateChanged {
                game_id: game.0,
                state: InstallState::Paused,
            });
        }
        Ok(())
    }

    /// Resume a paused download, or retry a failed one.
    pub fn resume(&self, game: GameId) -> anyhow::Result<()> {
        let resumed = self
            .inner
            .with_db(|conn| Ok(queue::resume(conn, self.inner.server, game)?))?;
        if resumed {
            self.inner.emit(DownloadEvent::StateChanged {
                game_id: game.0,
                state: InstallState::Queued,
            });
            self.inner.notify.notify_waiters();
        }
        Ok(())
    }

    /// Cancel a download: its rows go and the files written so far are
    /// deleted. An installed game is not touched (uninstall it instead).
    pub fn cancel(&self, game: GameId) -> anyhow::Result<()> {
        let cancelled = self
            .inner
            .with_db(|conn| queue::cancel(conn, self.inner.server, game))?;
        self.inner.signal(game.0, CANCEL);
        if let Some((root, paths)) = cancelled {
            worker::delete_files(&root, &paths);
            self.inner.emit(DownloadEvent::StateChanged {
                game_id: game.0,
                state: InstallState::NotInstalled,
            });
        }
        Ok(())
    }

    /// The queue: running games first, then the waiting ones (queued and
    /// paused, in their order), then failed ones.
    pub fn queue(&self) -> anyhow::Result<Vec<DownloadStatus>> {
        let rows = self
            .inner
            .with_db(|conn| Ok(queue::list(conn, self.inner.server)?))?;
        let active = self.inner.active.lock().map_err(|_| poisoned())?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let running = active
                    .get(&r.game_id)
                    .filter(|a| a.total.load(Ordering::Relaxed) > 0);
                let (received, total) = match running {
                    Some(a) => (
                        a.received.load(Ordering::Relaxed),
                        a.total.load(Ordering::Relaxed),
                    ),
                    None => (r.received, r.total),
                };
                let bytes_per_sec = running.and_then(|a| a.rate());
                DownloadStatus {
                    game_id: r.game_id,
                    received,
                    total,
                    state: r.state,
                    error: r.error.as_deref().map(Failure::decode),
                    bytes_per_sec,
                    eta_secs: order::eta_secs(total.saturating_sub(received), bytes_per_sec),
                }
            })
            .collect())
    }
}

impl Drop for DownloadManager {
    /// Stops the workers. Running transfers stop where they are and resume
    /// from their part files next time.
    fn drop(&mut self) {
        self.inner.shutdown.store(true, Ordering::SeqCst);
        if let Ok(active) = self.inner.active.lock() {
            for a in active.values() {
                let _ =
                    a.control
                        .compare_exchange(RUN, SHUTDOWN, Ordering::SeqCst, Ordering::SeqCst);
            }
        }
        self.inner.notify.notify_waiters();
    }
}

fn poisoned() -> anyhow::Error {
    anyhow::anyhow!("the download queue lock is poisoned")
}

impl Inner {
    pub(crate) fn with_db<T>(
        &self,
        f: impl FnOnce(&rusqlite::Connection) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        let conn = self.db.lock().map_err(|_| poisoned())?;
        f(&conn)
    }

    pub(crate) fn emit(&self, event: DownloadEvent) {
        let _ = self.events.send(event);
    }

    /// Tell a running job to stop (pause or cancel).
    fn signal(&self, game: i64, control: u8) {
        if let Ok(active) = self.active.lock()
            && let Some(a) = active.get(&game)
        {
            a.control.store(control, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests;
