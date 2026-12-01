//! Every function Flutter can call. Each one dispatches to the active backend:
//! the built-in demo data (`StartConfig.demo_mode`) or the real core.

use std::path::Path;
use std::sync::{Arc, Mutex, RwLock};

use anyhow::{anyhow, Result};

use super::types::*;
use crate::backend::Backend;
use crate::frb_generated::StreamSink;

static BACKEND: RwLock<Option<Arc<Backend>>> = RwLock::new(None);
static SINKS: Mutex<Vec<StreamSink<AppEvent>>> = Mutex::new(Vec::new());

/// The active backend. The lock is not held across an await.
fn backend() -> Result<Arc<Backend>> {
    BACKEND
        .read()
        .map_err(|_| anyhow!("backend lock poisoned"))?
        .clone()
        .ok_or_else(|| anyhow!("app_start has not been called"))
}

/// Send an event to every subscribed surface. Closed streams are dropped.
pub(crate) fn emit(event: AppEvent) {
    if let Ok(mut sinks) = SINKS.lock() {
        sinks.retain(|sink| sink.add(event.clone()).is_ok());
    }
}

// ---------- App ----------

/// Start (or re-attach to) the core. Safe to call from every surface: the first
/// call starts the log and creates the backend, later calls return the
/// current status.
pub async fn app_start(config: StartConfig) -> Result<AppStatus> {
    start_logging(&config);
    crate::input::start();
    {
        let mut guard = BACKEND
            .write()
            .map_err(|_| anyhow!("backend lock poisoned"))?;
        if guard.is_none() {
            tracing::info!(demo = config.demo_mode, "starting the backend");
            *guard = Some(Arc::new(Backend::start(config)?));
        }
    }
    app_status().await
}

/// The log file in `<data_dir>/logs` (design 01 §1.8). Only the first call
/// in a process starts it; a failure never stops the app.
fn start_logging(config: &StartConfig) {
    let logs = crate::backend::paths(config).logs_dir();
    if let Err(e) = rd_core::logging::init(&logs) {
        eprintln!("rd_bridge: no log file in {}: {e}", logs.display());
    }
}

pub async fn app_status() -> Result<AppStatus> {
    backend()?.status().await
}

/// Subscribe to app events. Each surface opens one stream.
pub fn app_events(sink: StreamSink<AppEvent>) -> Result<()> {
    SINKS
        .lock()
        .map_err(|_| anyhow!("event lock poisoned"))?
        .push(sink);
    Ok(())
}

// ---------- Pairing ----------

pub async fn pair_check_server(url: String) -> Result<ServerCheck> {
    backend()?.pair_check_server(&url).await
}

pub async fn pair_start(url: String) -> Result<PairingCode> {
    backend()?.pair_start(&url).await
}

pub async fn pair_poll() -> Result<PairState> {
    backend()?.pair_poll().await
}

pub async fn pair_with_token(url: String, token: String) -> Result<AppStatus> {
    backend()?.pair_with_token(&url, &token).await
}

pub async fn sign_out() -> Result<()> {
    backend()?.sign_out().await
}

// ---------- Library ----------

pub async fn library_refresh() -> Result<()> {
    backend()?.library_refresh().await
}

pub async fn home() -> Result<HomeModel> {
    backend()?.home().await
}

pub async fn platforms() -> Result<Vec<PlatformTile>> {
    backend()?.platforms().await
}

pub async fn library_page(query: LibraryQuery, offset: u32, limit: u32) -> Result<LibraryPage> {
    backend()?.library_page(&query, offset, limit).await
}

pub async fn game_detail(game_id: i64) -> Result<GameDetail> {
    backend()?.game_detail(game_id).await
}

pub async fn set_favorite(game_id: i64, favorite: bool) -> Result<()> {
    backend()?.set_favorite(game_id, favorite).await
}

// ---------- Downloads ----------

pub async fn download_game(game_id: i64, play_when_ready: bool) -> Result<()> {
    backend()?.download_game(game_id, play_when_ready).await
}

pub async fn downloads() -> Result<Vec<DownloadItem>> {
    backend()?.downloads().await
}

pub async fn download_pause(game_id: i64) -> Result<()> {
    backend()?.download_pause(game_id).await
}

pub async fn download_resume(game_id: i64) -> Result<()> {
    backend()?.download_resume(game_id).await
}

pub async fn download_cancel(game_id: i64) -> Result<()> {
    backend()?.download_cancel(game_id).await
}

pub async fn uninstall_game(game_id: i64) -> Result<()> {
    backend()?.uninstall_game(game_id).await
}

// ---------- Playing ----------

pub async fn play_game(game_id: i64, options: PlayOptions) -> Result<PlayOutcome> {
    backend()?.play_game(game_id, &options).await
}

pub async fn resolve_conflict(conflict_id: i64, choice: ConflictChoiceDto) -> Result<PlayOutcome> {
    backend()?.resolve_conflict(conflict_id, choice).await
}

pub async fn pending_conflicts() -> Result<Vec<ConflictInfo>> {
    backend()?.pending_conflicts().await
}

// ---------- Settings ----------

pub async fn settings() -> Result<SettingsModel> {
    backend()?.settings().await
}

pub async fn add_library_root(path: String) -> Result<()> {
    backend()?.add_library_root(&path).await
}

pub async fn set_emulator_location(emulator_id: String, location: String) -> Result<()> {
    backend()?
        .set_emulator_location(&emulator_id, &location)
        .await
}

pub async fn rescan_emulators() -> Result<Vec<EmulatorInfo>> {
    backend()?.rescan_emulators().await
}

// ---------- Diagnostics ----------

/// Settings → About → Export diagnostics (design 01 §1.8): writes
/// `RommDeck-diagnostics-<UTC time>.zip`, the log files and a summary of this
/// install with tokens, server addresses and the home folder hidden, into
/// `dest_dir` (created when missing). Returns the zip's path.
pub async fn export_diagnostics(dest_dir: String) -> Result<String> {
    backend()?.export_diagnostics(&dest_dir).await
}

/// Where Export diagnostics writes on Android, which has no folder picker:
/// the public Download folder with all-files access, else the app's own
/// folder in shared storage (`app_files_dir`, path_provider's
/// `getExternalStorageDirectory`). None when neither is known.
pub fn android_export_folder(
    all_files_access: bool,
    app_files_dir: Option<String>,
) -> Option<String> {
    rd_core::diagnostics::android_export_folder(
        all_files_access,
        app_files_dir.as_deref().map(Path::new),
    )
    .map(|p| p.to_string_lossy().into_owned())
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    // `setup_default_user_utils` without its `log` console logger: the
    // `log` crate's records go to RommDeck's log instead (rd_core::logging,
    // started by app_start), which also writes logcat on Android.
    flutter_rust_bridge::setup_backtrace();
    disable_backtraces_on_linux();
}

/// `setup_backtrace` turns `RUST_BACKTRACE` on, so every `anyhow`
/// error captures a backtrace. In the Linux app, `libflutter_linux_gtk.so`
/// exports the `_Unwind_*` functions of its own bundled unwinder: a capture
/// then mixes them with libgcc's `_Unwind_Backtrace` and crashes the
/// process (a segfault in `unw_get_reg`) on the first error, such as the OS
/// keystore being unavailable while pairing. Errors and panics keep their
/// messages; only backtraces are turned off. This runs before anything
/// reads the variables (std caches them).
fn disable_backtraces_on_linux() {
    #[cfg(target_os = "linux")]
    for var in ["RUST_BACKTRACE", "RUST_LIB_BACKTRACE"] {
        // SAFETY: called once at start-up from Flutter's init call, before
        // the core or any other Rust thread exists.
        #[allow(unused_unsafe)]
        unsafe {
            std::env::set_var(var, "0");
        }
    }
}
