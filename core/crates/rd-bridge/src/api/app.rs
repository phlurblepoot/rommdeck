//! Every function Flutter can call. Each one dispatches to the active backend:
//! the built-in demo data (`StartConfig.demo_mode`) or, once wired, the real core.

use std::sync::{Mutex, RwLock};

use anyhow::{anyhow, Result};

use super::types::*;
use crate::backend::Backend;
use crate::frb_generated::StreamSink;

static BACKEND: RwLock<Option<Backend>> = RwLock::new(None);
static SINKS: Mutex<Vec<StreamSink<AppEvent>>> = Mutex::new(Vec::new());

fn with_backend<T>(f: impl FnOnce(&Backend) -> Result<T>) -> Result<T> {
    let guard = BACKEND
        .read()
        .map_err(|_| anyhow!("backend lock poisoned"))?;
    let backend = guard
        .as_ref()
        .ok_or_else(|| anyhow!("app_start has not been called"))?;
    f(backend)
}

/// Send an event to every subscribed surface. Closed streams are dropped.
pub(crate) fn emit(event: AppEvent) {
    if let Ok(mut sinks) = SINKS.lock() {
        sinks.retain(|sink| sink.add(event.clone()).is_ok());
    }
}

// ---------- App ----------

/// Start (or re-attach to) the core. Safe to call from every surface: the first
/// call creates the backend, later calls return the current status.
pub async fn app_start(config: StartConfig) -> Result<AppStatus> {
    crate::input::start();
    {
        let mut guard = BACKEND
            .write()
            .map_err(|_| anyhow!("backend lock poisoned"))?;
        if guard.is_none() {
            *guard = Some(Backend::start(config)?);
        }
    }
    app_status().await
}

pub async fn app_status() -> Result<AppStatus> {
    with_backend(|b| b.status())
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
    with_backend(|b| b.pair_check_server(&url))
}

pub async fn pair_start(url: String) -> Result<PairingCode> {
    with_backend(|b| b.pair_start(&url))
}

pub async fn pair_poll() -> Result<PairState> {
    with_backend(|b| b.pair_poll())
}

pub async fn pair_with_token(url: String, token: String) -> Result<AppStatus> {
    with_backend(|b| b.pair_with_token(&url, &token))
}

pub async fn sign_out() -> Result<()> {
    with_backend(|b| b.sign_out())
}

// ---------- Library ----------

pub async fn library_refresh() -> Result<()> {
    with_backend(|b| b.library_refresh())
}

pub async fn home() -> Result<HomeModel> {
    with_backend(|b| b.home())
}

pub async fn platforms() -> Result<Vec<PlatformTile>> {
    with_backend(|b| b.platforms())
}

pub async fn library_page(query: LibraryQuery, offset: u32, limit: u32) -> Result<LibraryPage> {
    with_backend(|b| b.library_page(&query, offset, limit))
}

pub async fn game_detail(game_id: i64) -> Result<GameDetail> {
    with_backend(|b| b.game_detail(game_id))
}

pub async fn set_favorite(game_id: i64, favorite: bool) -> Result<()> {
    with_backend(|b| b.set_favorite(game_id, favorite))
}

// ---------- Downloads ----------

pub async fn download_game(game_id: i64, play_when_ready: bool) -> Result<()> {
    with_backend(|b| b.download_game(game_id, play_when_ready))
}

pub async fn downloads() -> Result<Vec<DownloadItem>> {
    with_backend(|b| b.downloads())
}

pub async fn download_pause(game_id: i64) -> Result<()> {
    with_backend(|b| b.download_pause(game_id))
}

pub async fn download_resume(game_id: i64) -> Result<()> {
    with_backend(|b| b.download_resume(game_id))
}

pub async fn download_cancel(game_id: i64) -> Result<()> {
    with_backend(|b| b.download_cancel(game_id))
}

pub async fn uninstall_game(game_id: i64) -> Result<()> {
    with_backend(|b| b.uninstall_game(game_id))
}

// ---------- Playing ----------

pub async fn play_game(game_id: i64, options: PlayOptions) -> Result<PlayOutcome> {
    with_backend(|b| b.play_game(game_id, &options))
}

pub async fn resolve_conflict(conflict_id: i64, choice: ConflictChoiceDto) -> Result<PlayOutcome> {
    with_backend(|b| b.resolve_conflict(conflict_id, choice))
}

pub async fn pending_conflicts() -> Result<Vec<ConflictInfo>> {
    with_backend(|b| b.pending_conflicts())
}

// ---------- Settings ----------

pub async fn settings() -> Result<SettingsModel> {
    with_backend(|b| b.settings())
}

pub async fn add_library_root(path: String) -> Result<()> {
    with_backend(|b| b.add_library_root(&path))
}

pub async fn set_emulator_location(emulator_id: String, location: String) -> Result<()> {
    with_backend(|b| b.set_emulator_location(&emulator_id, &location))
}

pub async fn rescan_emulators() -> Result<Vec<EmulatorInfo>> {
    with_backend(|b| b.rescan_emulators())
}

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_default_user_utils();
}
