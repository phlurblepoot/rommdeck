//! RommDeck application core (design 01): one [`Core`] per process wires the
//! services together and exposes commands, queries and events to the bridge.
//!
//! The core owns:
//! - a Tokio runtime (multi-thread, 2–4 workers) that every command runs on,
//!   whatever executor the caller uses;
//! - the SQLite database ([`Db`]);
//! - the OS credential store, the app launcher and (Android) the package query;
//! - the paired server ([`account::Account`]): its record, the RomM client,
//!   the [`rd_sync::SyncEngine`] with this crate's adapters
//!   ([`adapters::RommSaveServer`], [`adapters::EmuSaveLocator`]), the
//!   library ([`library::Library`]: `rd_library`'s mirror and `rd_media`'s
//!   artwork), the `rd_download` queue and the artwork fetcher ([`art`]);
//! - the emulator catalog and detection results ([`emulators::EmuEnv`]);
//! - the session tracker and an event bus ([`events::EventBus`]).
//!
//! | Area | Commands |
//! |---|---|
//! | Home (05 §5.2) | [`Core::home_layout`], [`Core::home_edit`], [`Core::home_undo`], [`Core::home_set_zoom`], [`Core::home_set_scroll_mode`], [`Core::home_reset`], [`Core::home_add_options`] |
//! | Library (02 §2.4–2.8) | [`Core::refresh_library`], [`Core::platforms`], [`Core::games`], [`Core::game`], [`Core::game_detail`], [`Core::set_favorite`] |
//! | Library pages (05 §5.3) | [`Core::library_folders`], [`Core::library_jump_index`], [`Core::library_rows`], [`Core::game_summary`] |
//! | Installs (02 §2.5–2.6) | [`Core::download_game`], [`Core::downloads`], [`Core::pause_download`], [`Core::resume_download`], [`Core::cancel_download`], [`Core::move_download`], [`Core::uninstall_game`], [`Core::library_roots`], [`Core::add_library_root`] |
//! | Space (02 §2.5, 05 §5.5) | [`Core::storage`], [`Core::free_up_candidates`], [`Core::uninstall_games`] |
//! | Pairing (02 §2.3) | [`Core::check_server`], [`Core::pair_start`], [`Core::pair_poll`], [`Core::pair_cancel`], [`Core::pair_with_token`], [`Core::sign_out`] |
//! | Playing (04 §4.1) | [`Core::play`], [`Core::resolve_conflict`], [`Core::resolve_and_play`], [`Core::pending_conflicts`] |
//! | Game page (05 §5.4) | [`Core::game_facts`], [`Core::save_history`], [`Core::restore_save`], [`Core::pin_save`], [`Core::export_save`], [`Core::game_activity`] |
//! | Saves (03) | [`Core::game_saves`], [`Core::sync_now`], [`Core::sync_overview`], [`Core::set_save_slot`] |
//! | Emulators (04 §4.3) | [`Core::emulators`], [`Core::rescan_emulators`], [`Core::set_emulator_location`], [`Core::game_player`] |
//! | Diagnostics (01 §1.8) | [`Core::export_diagnostics`]; the log itself is [`logging`] |

pub mod account;
pub mod adapters;
pub mod appearance;
pub mod art;
mod background;
mod browse;
pub mod diagnostics;
mod downloads;
pub mod emulators;
pub mod error;
pub mod events;
pub mod game_page;
pub mod home;
mod launch;
pub mod library;
pub mod library_pages;
pub mod logging;
pub mod onboarding;
mod pairing;
pub mod platform;
mod queries;
pub mod search;
pub mod server_record;
mod sessions;
pub mod settings;
pub mod storage;
pub mod sync_center;
pub mod views;

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use rd_db::rusqlite::Connection;
use rd_emu::Catalog;
use rd_emu::host::{HostEnv, RealFs};
use rd_emu::session::{SessionTracker, TrackerConfig, current_boot_id};
use rd_model::{GameId, Os, ServerId};
use rd_platform::{AppLauncher, AppPaths, CredentialStore, PackageQuery};
use rd_romm::ClientConfig;
use rd_sync::Budget;
use tokio::sync::{broadcast, watch};

pub use account::Account;
pub use error::{CoreError, Result};
pub use events::{CoreEvent, EventBus, Notice, NoticeLevel};
/// The download queue's order and speed rules (the demo backend uses them too).
pub use rd_download::Failure as DownloadFailure;
pub use rd_download::order as download_order;
pub use views::*;

/// The database connection every service shares.
pub type Db = Arc<Mutex<Connection>>;

/// How often the background work runs. `Default` is the design's schedule.
#[derive(Debug, Clone)]
pub struct Timings {
    /// Background save reconcile (design 03 §3.9: every 6 hours).
    pub reconcile_every: Duration,
    /// Library delta refresh while running (design 02 §2.4: 15 minutes).
    pub refresh_every: Duration,
    /// How often an offline core checks whether the server is back.
    pub probe_every: Duration,
    /// Session heartbeat for crash recovery (design 04 §4.7: 30 seconds).
    pub session_heartbeat: Duration,
    /// "Now playing" presence (design 03 §3.15: 60 seconds).
    pub activity_heartbeat: Duration,
    /// Pre-launch sync budget (design 03 §3.9: 5 s, up to 20 s).
    pub pre_launch: Budget,
}

impl Default for Timings {
    fn default() -> Self {
        Self {
            reconcile_every: Duration::from_secs(6 * 3600),
            refresh_every: Duration::from_secs(15 * 60),
            probe_every: Duration::from_secs(60),
            session_heartbeat: rd_emu::session::HEARTBEAT_INTERVAL,
            activity_heartbeat: Duration::from_secs(60),
            pre_launch: Budget::default(),
        }
    }
}

/// How to build a [`Core`]. [`CoreOptions::new`] gives the platform defaults;
/// tests swap in fakes.
pub struct CoreOptions {
    pub paths: AppPaths,
    /// Defaults to the OS keystore.
    pub credentials: Option<Arc<dyn CredentialStore>>,
    /// Defaults to the desktop or Android launcher.
    pub launcher: Option<Arc<dyn AppLauncher>>,
    /// Defaults to the Android package manager (none on desktop).
    pub packages: Option<Arc<dyn PackageQuery>>,
    /// Defaults to this machine.
    pub host: Option<HostEnv>,
    /// User catalog entries (`custom.` players) on top of the bundled
    /// catalog. Defaults to `<data>/catalog`.
    pub catalog_dir: Option<PathBuf>,
    /// The name RomM shows for this device. Defaults to the stored one, else
    /// the hardware model or computer name.
    pub device_name: Option<String>,
    /// Detect installed emulators at start.
    pub detect_emulators: bool,
    pub client: ClientConfig,
    pub timings: Timings,
}

impl CoreOptions {
    pub fn new(paths: AppPaths) -> Self {
        Self {
            paths,
            credentials: None,
            launcher: None,
            packages: None,
            host: None,
            catalog_dir: None,
            device_name: None,
            detect_emulators: true,
            client: ClientConfig::default(),
            timings: Timings::default(),
        }
    }
}

/// A game running now.
#[derive(Debug, Clone)]
pub(crate) struct RunningGame {
    pub game: GameId,
}

/// State shared by the commands and the background tasks.
pub(crate) struct Shared {
    pub paths: AppPaths,
    pub os: Os,
    pub db: Db,
    pub creds: Arc<dyn CredentialStore>,
    pub launcher: Arc<dyn AppLauncher>,
    pub packages: Option<Arc<dyn PackageQuery>>,
    pub env: Arc<emulators::EmuEnv>,
    pub tracker: Arc<SessionTracker>,
    pub events: EventBus,
    pub install_id: String,
    device_name: RwLock<String>,
    pub client_config: ClientConfig,
    pub timings: Timings,
    account: RwLock<Option<Arc<Account>>>,
    pub pairing: tokio::sync::Mutex<Option<pairing::Pairing>>,
    online: AtomicBool,
    /// Running sessions by `play_session` id.
    pub running: Mutex<HashMap<i64, RunningGame>>,
    /// Launches and sessions whose end handling has not finished.
    busy: watch::Sender<usize>,
    /// Start-up crash recovery has finished; launches wait for it.
    recovered: watch::Sender<bool>,
    /// The start-up (or after-pairing) work has finished: heartbeat,
    /// recovery, reconcile, library sync.
    started: watch::Sender<bool>,
    /// Ended sessions found at start-up whose save work is pending.
    pub recovering: Mutex<Vec<rd_emu::session::SessionId>>,
    /// The first library sync's progress, for Home.
    library_progress: Mutex<Option<SyncProgress>>,
    /// Library syncs and save reconciles running now ([`SyncActivity`]).
    sync_activity: AtomicUsize,
    /// When the last save reconcile finished.
    last_reconcile: Mutex<Option<chrono::DateTime<chrono::Utc>>>,
    shutdown: AtomicBool,
}

/// Marks a library sync or save reconcile as running while it lives; the
/// status bar shows "syncing" (`StatusChanged` when the first starts and
/// the last ends).
pub(crate) struct SyncActivity<'a>(&'a Shared);

impl Drop for SyncActivity<'_> {
    fn drop(&mut self) {
        if self.0.sync_activity.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.events.emit(CoreEvent::StatusChanged);
        }
    }
}

impl Shared {
    pub fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self
            .db
            .lock()
            .map_err(|_| CoreError::Internal("database lock poisoned".into()))?;
        f(&conn)
    }

    pub fn with_db_mut<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut conn = self
            .db
            .lock()
            .map_err(|_| CoreError::Internal("database lock poisoned".into()))?;
        f(&mut conn)
    }

    pub fn account(&self) -> Option<Arc<Account>> {
        self.account.read().ok().and_then(|a| a.clone())
    }

    pub fn require_account(&self) -> Result<Arc<Account>> {
        self.account().ok_or(CoreError::NotPaired)
    }

    pub fn set_account(&self, account: Option<Arc<Account>>) {
        if let Ok(mut slot) = self.account.write() {
            *slot = account;
        }
    }

    pub fn device_name(&self) -> String {
        self.device_name
            .read()
            .map(|n| n.clone())
            .unwrap_or_default()
    }

    pub fn is_online(&self) -> bool {
        self.online.load(Ordering::SeqCst)
    }

    /// Records connectivity; emits `StatusChanged` on a change.
    pub fn set_online(&self, online: bool) {
        if self.online.swap(online, Ordering::SeqCst) != online {
            tracing::info!(online, "server reachability changed");
            self.events.emit(CoreEvent::StatusChanged);
        }
    }

    pub fn library_progress(&self) -> Option<SyncProgress> {
        self.library_progress.lock().ok().and_then(|p| p.clone())
    }

    pub fn set_library_progress(&self, progress: Option<SyncProgress>) {
        if let Ok(mut p) = self.library_progress.lock() {
            *p = progress;
        }
    }

    /// Marks sync work as running until the guard drops.
    pub fn sync_activity(&self) -> SyncActivity<'_> {
        if self.sync_activity.fetch_add(1, Ordering::SeqCst) == 0 {
            self.events.emit(CoreEvent::StatusChanged);
        }
        SyncActivity(self)
    }

    pub fn is_syncing(&self) -> bool {
        self.sync_activity.load(Ordering::SeqCst) > 0
    }

    pub fn last_reconcile(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        self.last_reconcile.lock().ok().and_then(|t| *t)
    }

    pub fn set_last_reconcile(&self, at: chrono::DateTime<chrono::Utc>) {
        if let Ok(mut t) = self.last_reconcile.lock() {
            *t = Some(at);
        }
    }

    pub fn is_shut_down(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }

    pub fn busy_inc(&self) {
        self.busy.send_modify(|n| *n += 1);
    }

    pub fn busy_dec(&self) {
        self.busy.send_modify(|n| *n = n.saturating_sub(1));
    }

    pub fn mark_recovered(&self) {
        self.recovered.send_replace(true);
    }

    pub fn mark_started(&self) {
        self.started.send_replace(true);
    }

    /// New start-up work begins (after pairing).
    pub fn mark_starting(&self) {
        self.started.send_replace(false);
    }

    pub async fn wait_recovered(&self) {
        let mut rx = self.recovered.subscribe();
        let _ = rx.wait_for(|done| *done).await;
    }
}

/// The application core. Create one per process; dropping it stops its
/// background work.
pub struct Core {
    shared: Arc<Shared>,
    runtime: Option<tokio::runtime::Runtime>,
    handle: tokio::runtime::Handle,
}

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core")
            .field("data_dir", &self.shared.paths.data_dir)
            .finish_non_exhaustive()
    }
}

impl Core {
    /// Opens the database, restores the paired server, recovers sessions a
    /// crash left open, and starts the background work.
    pub fn new(options: CoreOptions) -> Result<Self> {
        let paths = options.paths.clone();
        for dir in [
            paths.data_dir.clone(),
            paths.vault_dir(),
            paths.tmp_dir(),
            paths.media_dir(),
            paths.logs_dir(),
        ] {
            std::fs::create_dir_all(&dir)?;
        }
        let conn = rd_db::open(paths.database())?;
        let catalog_dir = options
            .catalog_dir
            .clone()
            .unwrap_or_else(|| paths.data_dir.join("catalog"));
        let catalog = match Catalog::load(Some(&catalog_dir)) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "ignoring the user catalog; using the bundled one");
                Catalog::load(None).map_err(|e| CoreError::Catalog(e.to_string()))?
            }
        };
        let os = Os::current();
        let env = Arc::new(emulators::EmuEnv {
            os,
            catalog: Arc::new(catalog),
            host: options.host.clone().unwrap_or_else(platform::host_env),
            fs: Arc::new(RealFs),
        });
        let tracker = Arc::new(SessionTracker::with_system_clock(TrackerConfig {
            boot_id: current_boot_id(),
            ..TrackerConfig::default()
        }));
        // Start-up recovery, before anything can start a session.
        tracker.forget_marks_from_other_boots(&conn)?;
        let pending = tracker.recover(&conn)?;
        let install_id = settings::install_id(&conn)?;
        let device_name = options
            .device_name
            .clone()
            .or(settings::get::<String>(&conn, settings::DEVICE_NAME)?)
            .unwrap_or_else(platform::default_device_name);

        let (busy, _) = watch::channel(0usize);
        let (recovered, _) = watch::channel(false);
        let (started, _) = watch::channel(false);
        let shared = Arc::new(Shared {
            paths,
            os,
            db: Arc::new(Mutex::new(conn)),
            creds: options
                .credentials
                .clone()
                .unwrap_or_else(platform::credential_store),
            launcher: options.launcher.clone().unwrap_or_else(platform::launcher),
            packages: options.packages.clone().or_else(platform::package_query),
            env,
            tracker,
            events: EventBus::new(),
            install_id,
            device_name: RwLock::new(device_name),
            client_config: options.client.clone(),
            timings: options.timings.clone(),
            account: RwLock::new(None),
            pairing: tokio::sync::Mutex::new(None),
            online: AtomicBool::new(false),
            running: Mutex::new(HashMap::new()),
            busy,
            recovered,
            started,
            recovering: Mutex::new(pending.iter().map(|s| s.id).collect()),
            library_progress: Mutex::new(None),
            sync_activity: AtomicUsize::new(0),
            last_reconcile: Mutex::new(None),
            shutdown: AtomicBool::new(false),
        });

        let restored = match shared.with_db(server_record::current)? {
            Some(record) => match Account::restore(&shared, record, &options.client) {
                Ok(a) => a,
                Err(e) => {
                    tracing::warn!(error = %e, "could not restore the paired server");
                    None
                }
            },
            None => None,
        };
        shared.set_account(restored.map(Arc::new));

        // Built last: a runtime dropped inside an async context (the bridge
        // starts the core from one) panics, so nothing may fail after this.
        let workers = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2)
            .clamp(2, 4);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(workers)
            .enable_all()
            .thread_name("rd-core")
            .build()?;
        let handle = runtime.handle().clone();
        let core = Self {
            shared: shared.clone(),
            runtime: Some(runtime),
            handle,
        };
        sessions::start_signal_watcher(&shared, core.handle.clone());
        background::start(&shared, &core.handle, options.detect_emulators);
        Ok(core)
    }

    /// Run a command on the core's runtime and await it from any executor.
    async fn run<T, F>(&self, f: impl FnOnce(Arc<Shared>) -> F) -> Result<T>
    where
        T: Send + 'static,
        F: Future<Output = Result<T>> + Send + 'static,
    {
        let fut = f(self.shared.clone());
        self.handle
            .spawn(fut)
            .await
            .map_err(|e| CoreError::Internal(format!("core task failed: {e}")))?
    }

    /// Block the current thread on `f`, on the core's runtime. Only for
    /// callers outside any async runtime (tests, tools).
    pub fn block_on<F: Future>(&self, f: F) -> F::Output {
        self.handle.block_on(f)
    }

    /// Subscribe to [`CoreEvent`]s.
    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.shared.events.subscribe()
    }

    pub fn paths(&self) -> &AppPaths {
        &self.shared.paths
    }

    /// The shared database (the bridge reads library tables through it once
    /// the library is wired).
    pub fn db(&self) -> Db {
        self.shared.db.clone()
    }

    /// The paired server's local id.
    pub fn server_id(&self) -> Option<ServerId> {
        self.shared.account().map(|a| a.server_id)
    }

    /// The device id RomM assigned to this install.
    pub fn device_id(&self) -> Option<String> {
        self.shared.account().map(|a| a.device_id.0.clone())
    }

    /// The paired server's services (for wiring and tests).
    pub fn account(&self) -> Option<Arc<Account>> {
        self.shared.account()
    }

    /// Games running now.
    pub fn running_games(&self) -> Vec<GameId> {
        let mut games: Vec<GameId> = self
            .shared
            .running
            .lock()
            .map(|r| r.values().map(|g| g.game).collect())
            .unwrap_or_default();
        games.sort();
        games.dedup();
        games
    }

    /// This install's stable id (`client_device_identifier`).
    pub fn install_id(&self) -> &str {
        &self.shared.install_id
    }

    // ------------------------------------------------------------ status

    pub fn status(&self) -> CoreStatus {
        queries::status(&self.shared)
    }

    // ----------------------------------------------------------- library

    /// The first full sync, or a delta refresh (pull to refresh).
    pub async fn refresh_library(&self) -> Result<SyncReport> {
        self.run(|s| async move { background::library_sync(&s).await })
            .await
    }

    pub fn platforms(&self) -> Result<Vec<PlatformView>> {
        browse::platforms(&self.shared)
    }

    /// A page of games and the total that match.
    pub fn games(
        &self,
        query: &GameQuery,
        offset: u32,
        limit: u32,
    ) -> Result<(u32, Vec<GameTileView>)> {
        browse::games(&self.shared, query, offset, limit)
    }

    /// One game's tile, if the mirror has it.
    pub fn game(&self, game: GameId) -> Result<Option<GameTileView>> {
        let a = self.shared.require_account()?;
        browse::game(&self.shared, &a, game)
    }

    /// A game page. The first open in a run asks the server for its detail.
    pub async fn game_detail(&self, game: GameId) -> Result<GameDetailView> {
        self.run(move |s| async move { browse::game_detail(&s, game).await })
            .await
    }

    /// Favourite on or off (sent later when offline).
    pub async fn set_favorite(&self, game: GameId, favorite: bool) -> Result<()> {
        self.run(move |s| async move {
            let a = s.require_account()?;
            a.library
                .service()
                .set_favorite(game, favorite)
                .await
                .map_err(CoreError::from_anyhow)?;
            s.events.emit(CoreEvent::LibraryChanged);
            Ok(())
        })
        .await
    }

    // ---------------------------------------------------------- installs

    /// Queue a game for download ("Download and play" launches it once
    /// installed, or at once when it already is).
    pub async fn download_game(&self, game: GameId, play_when_ready: bool) -> Result<()> {
        self.run(move |s| async move { downloads::download_game(&s, game, play_when_ready) })
            .await
    }

    pub fn downloads(&self) -> Result<Vec<DownloadView>> {
        downloads::downloads(&self.shared)
    }

    pub fn pause_download(&self, game: GameId) -> Result<()> {
        downloads::pause(&self.shared, game)
    }

    pub fn resume_download(&self, game: GameId) -> Result<()> {
        downloads::resume(&self.shared, game)
    }

    pub fn cancel_download(&self, game: GameId) -> Result<()> {
        downloads::cancel(&self.shared, game)
    }

    /// Reorder the queue: move a waiting download to position `to` among
    /// the waiting ones (0 starts next).
    pub fn move_download(&self, game: GameId, to: usize) -> Result<()> {
        downloads::move_in_queue(&self.shared, game, to)
    }

    /// Cancel a download in progress, or delete an installed game's files.
    pub fn uninstall_game(&self, game: GameId) -> Result<()> {
        downloads::uninstall(&self.shared, game)
    }

    /// Installed games by library folder, with sizes and free space.
    pub fn storage(&self) -> Result<storage::StorageView> {
        storage::storage(&self.shared)
    }

    /// "Free up space": installs, the longest untouched first.
    pub fn free_up_candidates(&self) -> Result<Vec<storage::InstalledGameView>> {
        storage::free_up_candidates(&self.shared)
    }

    /// Uninstall several games; the report says what was freed.
    pub fn uninstall_games(&self, games: &[GameId]) -> Result<storage::UninstallReport> {
        storage::uninstall_many(&self.shared, games)
    }

    pub fn library_roots(&self) -> Result<Vec<RootView>> {
        browse::roots(&self.shared)
    }

    /// Add a library folder (created when missing); returns its id.
    pub fn add_library_root(&self, path: &str) -> Result<i64> {
        browse::add_root(&self.shared, path)
    }

    // ----------------------------------------------------------- pairing

    /// Is `url` a RomM server RommDeck can use? Tries `https://` then
    /// `http://` when no scheme is given.
    pub async fn check_server(&self, url: &str) -> Result<ServerCheck> {
        let url = url.to_owned();
        self.run(|s| async move { pairing::check_server(&s, &url).await })
            .await
    }

    /// Start the device pairing flow: show the code and a QR of the URL.
    pub async fn pair_start(&self, url: &str) -> Result<PairingCode> {
        let url = url.to_owned();
        self.run(|s| async move { pairing::start(&s, &url).await })
            .await
    }

    /// Poll the pairing once (honours the server's interval).
    pub async fn pair_poll(&self) -> Result<PairPoll> {
        self.run(|s| async move { pairing::poll(&s).await }).await
    }

    /// Cancel the pairing in progress: polling stops and a late answer is
    /// dropped ([`PairPoll::Cancelled`]). True when one was running.
    pub async fn pair_cancel(&self) -> Result<bool> {
        self.run(|s| async move { Ok(pairing::cancel(&s).await) })
            .await
    }

    /// Pair with a client API token created in RomM's web UI.
    pub async fn pair_with_token(&self, url: &str, token: &str) -> Result<CoreStatus> {
        let (url, token) = (url.to_owned(), token.to_owned());
        self.run(|s| async move {
            pairing::with_token(&s, &url, &token).await?;
            Ok(queries::status(&s))
        })
        .await
    }

    /// Forget the token and stop syncing. Installs and the vault stay.
    pub async fn sign_out(&self) -> Result<()> {
        self.run(|s| async move { pairing::sign_out(&s).await })
            .await
    }

    // ----------------------------------------------------------- playing

    /// The one launch function (design 04 §4.1).
    pub async fn play(&self, game: GameId, skip_sync: bool) -> Result<PlayResult> {
        self.run(move |s| async move { launch::play(&s, game, skip_sync).await })
            .await
    }

    /// Resolve a stored conflict without launching anything.
    pub async fn resolve_conflict(
        &self,
        conflict_id: i64,
        answer: ConflictAnswer,
    ) -> Result<SyncBadge> {
        self.run(move |s| async move { launch::resolve(&s, conflict_id, answer).await })
            .await
    }

    /// Resolve the conflict a launch stopped at, then launch (or, with
    /// [`ConflictAnswer::PlayWithoutSync`], launch on the local save).
    pub async fn resolve_and_play(
        &self,
        conflict_id: i64,
        answer: ConflictAnswer,
    ) -> Result<PlayResult> {
        self.run(move |s| async move { launch::resolve_and_play(&s, conflict_id, answer).await })
            .await
    }

    /// Open conflicts, oldest first.
    pub fn pending_conflicts(&self) -> Result<Vec<ConflictView>> {
        queries::pending_conflicts(&self.shared)
    }

    /// Wait until the start-up work (heartbeat, crash recovery, reconcile,
    /// library sync) has finished. False on timeout.
    pub async fn wait_until_started(&self, timeout: Duration) -> bool {
        let mut rx = self.shared.started.subscribe();
        tokio::time::timeout(timeout, rx.wait_for(|done| *done))
            .await
            .is_ok_and(|r| r.is_ok())
    }

    /// Wait until no game is running and every session's save work is done.
    pub async fn wait_until_idle(&self, timeout: Duration) -> bool {
        let mut rx = self.shared.busy.subscribe();
        tokio::time::timeout(timeout, rx.wait_for(|n| *n == 0))
            .await
            .is_ok_and(|r| r.is_ok())
    }

    // ------------------------------------------------------------- saves

    /// A game's save lines with their local history (design 03 §3.6).
    pub fn game_saves(&self, game: GameId) -> Result<Vec<SaveLineView>> {
        queries::game_saves(&self.shared, game)
    }

    /// "Sync now": reconcile every installed game and every game with
    /// pending work, then upload play sessions.
    pub async fn sync_now(&self) -> Result<Vec<rd_sync::GameReport>> {
        self.run(|s| async move { background::reconcile(&s).await })
            .await
    }

    /// The Sync center (design 05 §5.5): what waits and why, open
    /// conflicts, the last sync per game, and whether "Sync now" can run.
    pub fn sync_overview(&self) -> Result<sync_center::SyncOverview> {
        sync_center::overview(&self.shared)
    }

    /// Play a game on a named save line ("playthrough") instead of `autosave`.
    pub fn set_save_slot(&self, game: GameId, slot: Option<&str>) -> Result<()> {
        let server = self.shared.require_account()?.server_id;
        self.shared
            .with_db(|c| settings::set_save_slot(c, server, game, slot))
    }

    // --------------------------------------------------------- emulators

    pub fn emulators(&self) -> Result<Vec<EmulatorView>> {
        queries::emulators(&self.shared)
    }

    /// Detect emulators again ("Rescan").
    pub async fn rescan_emulators(&self) -> Result<Vec<EmulatorView>> {
        self.run(|s| async move {
            let s2 = s.clone();
            tokio::task::spawn_blocking(move || background::detect(&s2))
                .await
                .map_err(|e| CoreError::Internal(e.to_string()))??;
            queries::emulators(&s)
        })
        .await
    }

    /// Set where an emulator is installed ("Browse…"); an empty location
    /// forgets it.
    pub fn set_emulator_location(&self, emulator_id: &str, location: &str) -> Result<()> {
        let packages = self.shared.packages.clone();
        self.shared.with_db(|c| {
            self.shared
                .env
                .set_location(c, emulator_id, location, packages.as_deref())
        })
    }

    /// The player a game would launch with.
    pub fn game_player(&self, game: GameId) -> Result<Option<PlayerView>> {
        queries::game_player(&self.shared, game)
    }

    // ---------------------------------------------------------- settings

    pub fn settings(&self) -> Result<SettingsView> {
        queries::settings(&self.shared)
    }

    /// Rename this device (takes effect in RomM at the next pairing).
    pub fn set_device_name(&self, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CoreError::Invalid("the device name is empty".into()));
        }
        self.shared
            .with_db(|c| settings::set(c, settings::DEVICE_NAME, &name))?;
        if let Ok(mut n) = self.shared.device_name.write() {
            *n = name.to_owned();
        }
        Ok(())
    }

    // ------------------------------------------------------- diagnostics

    /// Settings → About → Export diagnostics (design 01 §1.8): writes
    /// `RommDeck-diagnostics-<UTC time>.zip`, the logs and a redacted
    /// summary ([`diagnostics`]), into `dest_dir`; returns its path.
    pub async fn export_diagnostics(&self, dest_dir: PathBuf) -> Result<PathBuf> {
        self.run(move |s| async move {
            tokio::task::spawn_blocking(move || diagnostics::export_core(&s, &dest_dir))
                .await
                .map_err(|e| CoreError::Internal(e.to_string()))?
        })
        .await
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::SeqCst);
        if let Some(rt) = self.runtime.take() {
            // Never blocks, so a core may be dropped from async code too.
            rt.shutdown_background();
        }
    }
}
