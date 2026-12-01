//! The real backend (`StartConfig.demo_mode = false`): every API function
//! through `rd-core`, and rd-core's events forwarded as [`AppEvent`]s.

use std::path::PathBuf;
use std::sync::{Arc, Weak};

use anyhow::Result;
use chrono::{DateTime, SecondsFormat, Utc};
use rd_core::{
    ConflictAnswer, ConflictView, Core, CoreEvent, CoreOptions, CoreStatus, GameQuery,
    GameTileView, PairPoll, PlayResult,
};
use rd_model::{ConflictContext, GameId, InstallState, SaveSource};
use tokio::sync::broadcast::error::RecvError;

use crate::api::app::emit;
use crate::api::types::*;

pub struct CoreBackend {
    core: Arc<Core>,
    appearance: rd_core::appearance::Appearance,
}

fn time(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub(crate) fn app_status(s: CoreStatus) -> AppStatus {
    AppStatus {
        paired: s.paired,
        server_url: s.server_url,
        username: s.username,
        server_version: s.server_version,
        online: s.online,
        library_ready: s.library_ready,
        demo_mode: false,
        sync: crate::shell_backend::sync_state(s.sync),
        sync_waiting: s.sync_waiting,
        sync_conflicts: s.sync_conflicts,
    }
}

fn side(s: rd_core::ConflictSide) -> ConflictSide {
    ConflictSide {
        device: s.device,
        time: s.time.map(time),
        playtime_minutes: s.playtime_minutes,
        screenshot_path: s.screenshot_path.map(|p| p.to_string_lossy().into_owned()),
    }
}

pub(crate) fn conflict_info(c: ConflictView) -> ConflictInfo {
    ConflictInfo {
        id: c.id,
        game_id: c.game_id.0,
        game_name: c.game_name,
        slot: c.slot,
        local: side(c.local),
        server: side(c.server),
        context: match c.context {
            ConflictContext::PreLaunch => "pre_launch",
            ConflictContext::SessionEnd => "session_end",
            ConflictContext::Background => "background",
        }
        .into(),
    }
}

pub(crate) fn play_outcome(r: PlayResult) -> PlayOutcome {
    match r {
        PlayResult::Launched { .. } => PlayOutcome::Launched,
        PlayResult::NeedsDownload => PlayOutcome::NeedsDownload,
        PlayResult::NeedsEmulator { platform_name } => PlayOutcome::NeedsEmulator { platform_name },
        PlayResult::Conflict { conflict } => PlayOutcome::Conflict {
            conflict: conflict_info(*conflict),
        },
        PlayResult::Error { error } => PlayOutcome::Error {
            error: launch_error(error),
        },
    }
}

pub(crate) fn launch_error(e: rd_core::LaunchError) -> LaunchError {
    use rd_core::LaunchError as E;
    match e {
        E::AlreadyRunning => LaunchError::AlreadyRunning,
        E::PrivateInstall => LaunchError::PrivateInstall,
        E::WrongInstall { emulator } => LaunchError::WrongInstall { emulator },
        E::NeedsExtraction { player } => LaunchError::NeedsExtraction { player },
        E::NeedsPlaylist { player } => LaunchError::NeedsPlaylist { player },
        E::Setup { detail } => LaunchError::Setup { detail },
        E::Prepare { detail } => LaunchError::Prepare { detail },
        E::StartFailed { detail } => LaunchError::StartFailed { detail },
        E::ConflictNotResolved { detail } => LaunchError::ConflictNotResolved { detail },
    }
}

pub(crate) fn download_failure(f: rd_core::DownloadFailure) -> DownloadFailure {
    use rd_core::DownloadFailure as F;
    match f {
        F::Offline => DownloadFailure::Offline,
        F::Server { detail } => DownloadFailure::Server { detail },
        F::NotOnServer => DownloadFailure::NotOnServer,
        F::SignInRefused => DownloadFailure::SignInRefused,
        F::DiskFull => DownloadFailure::DiskFull,
        F::NotEnoughSpace { needed, available } => {
            DownloadFailure::NotEnoughSpace { needed, available }
        }
        F::WriteFailed { detail } => DownloadFailure::WriteFailed { detail },
        F::Checksum { detail } => DownloadFailure::Checksum { detail },
        F::ExtractFailed { detail } => DownloadFailure::ExtractFailed { detail },
        F::ChangedOnServer { file } => DownloadFailure::ChangedOnServer { file },
        F::Interrupted { detail } => DownloadFailure::Interrupted { detail },
        F::Other { detail } => DownloadFailure::Other { detail },
    }
}

fn notice(n: rd_core::Notice) -> Notice {
    use rd_core::Notice as N;
    match n {
        N::SaveUploaded => Notice::SaveUploaded,
        N::SaveDownloaded => Notice::SaveDownloaded,
        N::SavedOffline => Notice::SavedOffline,
        N::SignInRefused => Notice::SignInRefused,
        N::SavesUnreadable { reason } => Notice::SavesUnreadable { reason },
        N::DownloadFailed { game_name, failure } => Notice::DownloadFailed {
            game_name,
            failure: download_failure(failure),
        },
        N::DownloadedNeedsEmulator { platform_name } => {
            Notice::DownloadedNeedsEmulator { platform_name }
        }
        N::DownloadedFilesMissing => Notice::DownloadedFilesMissing,
        N::LaunchFailed { error } => Notice::LaunchFailed {
            error: launch_error(error),
        },
        N::SessionSaveFailed { detail } => Notice::SessionSaveFailed { detail },
        N::RemovalsHeld { count } => Notice::RemovalsHeld { count },
        N::KeystoreUnavailable => Notice::KeystoreUnavailable,
    }
}

fn path(p: PathBuf) -> String {
    p.to_string_lossy().into_owned()
}

fn sync_badge(b: rd_core::SyncBadge) -> SyncBadge {
    match b {
        rd_core::SyncBadge::None => SyncBadge::None,
        rd_core::SyncBadge::Synced => SyncBadge::Synced,
        rd_core::SyncBadge::Pending => SyncBadge::Pending,
        rd_core::SyncBadge::Conflict => SyncBadge::Conflict,
        rd_core::SyncBadge::Offline => SyncBadge::Offline,
    }
}

pub(crate) fn install_status(t: &GameTileView) -> InstallStatus {
    let progress = t.game.install_progress.unwrap_or(0.0);
    match t.game.install_state {
        InstallState::NotInstalled => InstallStatus::NotInstalled,
        InstallState::Queued => InstallStatus::Queued,
        InstallState::Downloading => InstallStatus::Downloading { progress },
        // Checking and unpacking come after the bytes: show a full bar.
        InstallState::Verifying | InstallState::Extracting => {
            InstallStatus::Downloading { progress: 1.0 }
        }
        InstallState::Paused => InstallStatus::Paused { progress },
        InstallState::Installed => InstallStatus::Installed,
        InstallState::Failed => InstallStatus::Failed {
            failure: t.install_error.clone().map(download_failure).unwrap_or(
                DownloadFailure::Other {
                    detail: String::new(),
                },
            ),
        },
        InstallState::Missing => InstallStatus::Missing,
        InstallState::Orphaned => InstallStatus::Orphaned,
    }
}

pub(crate) fn game_tile(t: GameTileView) -> GameTile {
    let install = install_status(&t);
    GameTile {
        id: t.game.id,
        platform_id: t.game.platform_id,
        platform_slug: t.game.platform_slug,
        platform_name: t.game.platform_name,
        name: t.game.name,
        cover_path: t.cover_path.map(path),
        color: t.color,
        install,
        sync: sync_badge(t.sync),
        favorite: t.game.favorite,
        last_played: t.game.last_played,
    }
}

pub(crate) fn platform_tile(p: rd_core::PlatformView) -> PlatformTile {
    PlatformTile {
        id: p.platform.id,
        slug: p.platform.slug,
        name: p.platform.name,
        game_count: p.platform.game_count,
        installed_count: p.platform.installed_count,
        logo_path: p.logo_path.map(path),
        color: p.color,
    }
}

fn save_source(s: SaveSource) -> &'static str {
    match s {
        SaveSource::Session => "session",
        SaveSource::Download => "download",
        SaveSource::Adopted => "adopted",
        SaveSource::Restore => "restore",
        SaveSource::Import => "import",
    }
}

fn save_line(l: rd_core::SaveLineView) -> SaveLineInfo {
    SaveLineInfo {
        slot: l.slot,
        emulator: l.emulator,
        status: sync_badge(l.status),
        last_synced: l.last_synced.map(time),
        versions: l
            .versions
            .into_iter()
            .map(|v| SaveVersionInfo {
                id: v.id.0,
                created_at: time(v.created_at),
                device: v.device,
                source: save_source(v.source).into(),
                size: v.size,
                is_head: v.is_head,
                pinned: v.pinned,
                on_server: v.on_server,
            })
            .collect(),
    }
}

pub(crate) fn game_query(q: &LibraryQuery) -> GameQuery {
    GameQuery {
        platform_id: q.platform_id,
        collection_id: q.collection_id,
        search: q.search.clone().filter(|s| !s.trim().is_empty()),
        installed_only: q.installed_only,
        favorites_only: q.favorites_only,
        played: q.played,
        genre: q.genre.clone().filter(|g| !g.trim().is_empty()),
        sort: match q.sort {
            LibrarySort::Name => rd_core::LibrarySort::Name,
            LibrarySort::LastPlayed => rd_core::LibrarySort::LastPlayed,
            LibrarySort::RecentlyAdded => rd_core::LibrarySort::RecentlyAdded,
            LibrarySort::ReleaseDate => rd_core::LibrarySort::ReleaseDate,
        },
        reverse: q.reverse,
    }
}

/// The Downloads screen's state word.
fn download_state(s: InstallState) -> DownloadState {
    match s {
        InstallState::Queued => DownloadState::Queued,
        InstallState::Downloading => DownloadState::Downloading,
        InstallState::Paused => DownloadState::Paused,
        InstallState::Verifying => DownloadState::Verifying,
        InstallState::Extracting => DownloadState::Extracting,
        InstallState::Failed => DownloadState::Failed,
        // The queue lists only games with a download; anything else
        // (installed meanwhile) shows as waiting.
        InstallState::NotInstalled
        | InstallState::Installed
        | InstallState::Missing
        | InstallState::Orphaned => DownloadState::Queued,
    }
}

pub(crate) fn download_item(d: rd_core::DownloadView) -> DownloadItem {
    DownloadItem {
        state: download_state(d.status.state),
        received: d.status.received,
        total: d.status.total,
        error: d.status.error.map(download_failure),
        bytes_per_sec: d.status.bytes_per_sec,
        eta_secs: d.status.eta_secs,
        game: game_tile(d.tile),
    }
}

fn emulator_info(e: rd_core::EmulatorView) -> EmulatorInfo {
    EmulatorInfo {
        id: e.id,
        name: e.name,
        installed: e.installed,
        location: e.location,
        platforms: e.platforms,
        issues: e.issues,
    }
}

fn notice_level(l: rd_core::NoticeLevel) -> NoticeLevel {
    match l {
        rd_core::NoticeLevel::Info => NoticeLevel::Info,
        rd_core::NoticeLevel::Success => NoticeLevel::Success,
        rd_core::NoticeLevel::Warning => NoticeLevel::Warning,
        rd_core::NoticeLevel::Error => NoticeLevel::Error,
    }
}

/// rd-core's event as the UI's. `StatusChanged` carries the fresh status.
pub(crate) fn app_event(core: &Core, e: CoreEvent) -> AppEvent {
    match e {
        CoreEvent::LibraryChanged => AppEvent::LibraryChanged,
        CoreEvent::StatusChanged => AppEvent::StatusChanged {
            status: app_status(core.status()),
        },
        CoreEvent::DownloadProgress {
            game,
            received,
            total,
            bytes_per_sec,
            eta_secs,
        } => AppEvent::DownloadProgress {
            game_id: game.0,
            received,
            total,
            bytes_per_sec,
            eta_secs,
        },
        CoreEvent::InstallChanged { game } => AppEvent::InstallChanged { game_id: game.0 },
        CoreEvent::DownloadFinished { game } => AppEvent::DownloadFinished {
            game_id: game.0,
            game_name: core
                .game(game)
                .ok()
                .flatten()
                .map(|t| t.game.name)
                .unwrap_or_else(|| format!("Game {}", game.0)),
        },
        CoreEvent::SyncChanged { game } => AppEvent::SyncChanged {
            game_id: game.map(|g| g.0),
        },
        CoreEvent::ConflictDetected { conflict } => AppEvent::ConflictDetected {
            conflict: conflict_info(*conflict),
        },
        CoreEvent::SessionStarted { game } => AppEvent::SessionStarted { game_id: game.0 },
        CoreEvent::SessionEnded { game } => AppEvent::SessionEnded { game_id: game.0 },
        CoreEvent::Notice { level, notice: n } => AppEvent::Notice {
            level: notice_level(level),
            notice: notice(n),
        },
    }
}

/// Forwards rd-core's events to every subscribed surface, on its own thread.
fn forward_events(core: &Arc<Core>) {
    let mut rx = core.subscribe();
    let weak: Weak<Core> = Arc::downgrade(core);
    let spawned = std::thread::Builder::new()
        .name("rd-bridge-events".into())
        .spawn(move || loop {
            let event = match rx.blocking_recv() {
                Ok(e) => e,
                // Events only trigger re-queries: missing old ones is harmless.
                // A missed session event must not leave the controller
                // suspended (or not), so re-read the running games.
                Err(RecvError::Lagged(_)) => {
                    let Some(core) = weak.upgrade() else { return };
                    crate::input::set_game_running(!core.running_games().is_empty());
                    continue;
                }
                Err(RecvError::Closed) => return,
            };
            let Some(core) = weak.upgrade() else { return };
            let sessions_changed = matches!(
                event,
                CoreEvent::SessionStarted { .. } | CoreEvent::SessionEnded { .. }
            );
            // The status bar's sync state counts waiting saves and conflicts.
            let sync_changed = matches!(
                event,
                CoreEvent::SyncChanged { .. } | CoreEvent::ConflictDetected { .. }
            );
            emit(app_event(&core, event));
            if sync_changed {
                emit(AppEvent::StatusChanged {
                    status: app_status(core.status()),
                });
            }
            if sessions_changed {
                // The core's running games are the truth, whatever order the
                // events arrive in. After SessionEnded, the UI has the event
                // before any navigation that follows it.
                crate::input::set_game_running(!core.running_games().is_empty());
            }
        });
    if let Err(e) = spawned {
        eprintln!("rd_bridge: could not start the event thread: {e}");
    }
}

impl CoreBackend {
    pub fn start(config: &StartConfig) -> Result<Self> {
        let options = CoreOptions::new(crate::backend::paths(config));
        let core = Arc::new(Core::new(options)?);
        forward_events(&core);
        let appearance = core.appearance();
        Ok(Self { core, appearance })
    }

    pub fn appearance(&self) -> &rd_core::appearance::Appearance {
        &self.appearance
    }

    pub(crate) fn core(&self) -> &Core {
        &self.core
    }

    // ---------- App ----------

    pub async fn status(&self) -> Result<AppStatus> {
        Ok(app_status(self.core.status()))
    }

    // ---------- Pairing ----------

    pub async fn pair_check_server(&self, url: &str) -> Result<ServerCheck> {
        let c = self.core.check_server(url).await?;
        Ok(ServerCheck {
            url: c.url,
            version: c.version,
            supported: c.supported,
            save_sync_v2: c.save_sync_v2,
            message: c.message,
        })
    }

    pub async fn pair_start(&self, url: &str) -> Result<PairingCode> {
        let c = self.core.pair_start(url).await?;
        Ok(PairingCode {
            user_code: c.user_code,
            verification_url: c.verification_url,
            expires_in_secs: c.expires_in_secs,
            interval_secs: c.interval_secs,
        })
    }

    pub async fn pair_poll(&self) -> Result<PairState> {
        Ok(match self.core.pair_poll().await? {
            PairPoll::Pending => PairState::Pending,
            PairPoll::Approved { username } => PairState::Approved { username },
            PairPoll::Denied => PairState::Denied,
            PairPoll::Expired => PairState::Expired,
            PairPoll::Failed { message } => PairState::Failed { message },
            PairPoll::Cancelled => PairState::Cancelled,
        })
    }

    pub async fn pair_with_token(&self, url: &str, token: &str) -> Result<AppStatus> {
        Ok(app_status(self.core.pair_with_token(url, token).await?))
    }

    pub async fn sign_out(&self) -> Result<()> {
        Ok(self.core.sign_out().await?)
    }

    // ---------- Library ----------

    pub async fn library_refresh(&self) -> Result<()> {
        self.core.refresh_library().await?;
        Ok(())
    }

    pub async fn platforms(&self) -> Result<Vec<PlatformTile>> {
        Ok(self
            .core
            .platforms()?
            .into_iter()
            .map(platform_tile)
            .collect())
    }

    pub async fn library_page(
        &self,
        q: &LibraryQuery,
        offset: u32,
        limit: u32,
    ) -> Result<LibraryPage> {
        let (total, items) = self.core.games(&game_query(q), offset, limit)?;
        Ok(LibraryPage {
            total,
            offset,
            items: items.into_iter().map(game_tile).collect(),
        })
    }

    pub async fn game_detail(&self, id: i64) -> Result<GameDetail> {
        let d = self.core.game_detail(GameId(id)).await?;
        Ok(GameDetail {
            tile: game_tile(d.tile),
            summary: d.summary,
            release_year: d.release_year,
            genres: d.genres,
            companies: d.companies,
            regions: d.regions,
            size_bytes: d.size_bytes,
            file_count: d.file_count,
            hero_path: d.hero_path.map(path),
            screenshot_paths: d.screenshot_paths.into_iter().map(path).collect(),
            playtime_minutes: d.playtime_minutes,
            player: d.player.map(|p| PlayerChoice {
                player_id: p.player_id,
                name: p.name,
                installed: p.installed,
            }),
            saves: d.saves.into_iter().map(save_line).collect(),
        })
    }

    pub async fn set_favorite(&self, id: i64, fav: bool) -> Result<()> {
        Ok(self.core.set_favorite(GameId(id), fav).await?)
    }

    // ---------- Downloads ----------

    /// Queue a download into the default library folder. With `play`, the
    /// core launches the game once installed (SessionStarted, then
    /// SessionEnded, as for any launch).
    pub async fn download_game(&self, id: i64, play: bool) -> Result<()> {
        Ok(self.core.download_game(GameId(id), play).await?)
    }

    pub async fn downloads(&self) -> Result<Vec<DownloadItem>> {
        Ok(self
            .core
            .downloads()?
            .into_iter()
            .map(download_item)
            .collect())
    }

    pub async fn download_pause(&self, id: i64) -> Result<()> {
        Ok(self.core.pause_download(GameId(id))?)
    }

    pub async fn download_resume(&self, id: i64) -> Result<()> {
        Ok(self.core.resume_download(GameId(id))?)
    }

    pub async fn download_cancel(&self, id: i64) -> Result<()> {
        Ok(self.core.cancel_download(GameId(id))?)
    }

    pub async fn uninstall_game(&self, id: i64) -> Result<()> {
        Ok(self.core.uninstall_game(GameId(id))?)
    }

    // ---------- Playing ----------

    pub async fn play_game(&self, id: i64, o: &PlayOptions) -> Result<PlayOutcome> {
        Ok(play_outcome(self.core.play(GameId(id), o.skip_sync).await?))
    }

    /// The pre-launch prompt's answer: resolve, then launch (as the demo does).
    pub async fn resolve_conflict(&self, id: i64, c: ConflictChoiceDto) -> Result<PlayOutcome> {
        let answer = match c {
            ConflictChoiceDto::KeepMine => ConflictAnswer::KeepMine,
            ConflictChoiceDto::UseTheirs => ConflictAnswer::UseTheirs,
            ConflictChoiceDto::KeepBoth => ConflictAnswer::KeepBoth,
            ConflictChoiceDto::PlayWithoutSync => ConflictAnswer::PlayWithoutSync,
        };
        Ok(play_outcome(self.core.resolve_and_play(id, answer).await?))
    }

    pub async fn pending_conflicts(&self) -> Result<Vec<ConflictInfo>> {
        Ok(self
            .core
            .pending_conflicts()?
            .into_iter()
            .map(conflict_info)
            .collect())
    }

    // ---------- Settings ----------

    pub async fn settings(&self) -> Result<SettingsModel> {
        let s = self.core.settings()?;
        Ok(SettingsModel {
            server_url: s.server_url,
            username: s.username,
            device_name: Some(s.device_name),
            library_roots: self
                .core
                .library_roots()?
                .into_iter()
                .map(|r| LibraryRootInfo {
                    id: r.id,
                    path: r.path,
                    free_bytes: r.free_bytes,
                    used_by_games: r.used_by_games,
                })
                .collect(),
            emulators: s.emulators.into_iter().map(emulator_info).collect(),
            states_mode: s.states_mode,
        })
    }

    pub async fn add_library_root(&self, path: &str) -> Result<()> {
        self.core.add_library_root(path)?;
        Ok(())
    }

    pub async fn set_emulator_location(&self, id: &str, loc: &str) -> Result<()> {
        Ok(self.core.set_emulator_location(id, loc)?)
    }

    pub async fn rescan_emulators(&self) -> Result<Vec<EmulatorInfo>> {
        Ok(self
            .core
            .rescan_emulators()
            .await?
            .into_iter()
            .map(emulator_info)
            .collect())
    }

    // ---------- Diagnostics ----------

    pub async fn export_diagnostics(&self, dest_dir: &str) -> Result<String> {
        let path = self
            .core
            .export_diagnostics(PathBuf::from(dest_dir))
            .await?;
        Ok(path.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(dir: &std::path::Path) -> StartConfig {
        StartConfig {
            data_dir: dir.join("data").to_string_lossy().into_owned(),
            default_library_dir: dir.join("library").to_string_lossy().into_owned(),
            demo_mode: false,
        }
    }

    #[test]
    fn real_mode_starts_unpaired_and_needs_a_server() {
        let dir = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        // Started from inside an async runtime, as flutter_rust_bridge does.
        let backend = rt.block_on(async { CoreBackend::start(&config(dir.path())).unwrap() });
        let status = rt.block_on(backend.status()).unwrap();
        assert!(!status.paired && !status.demo_mode && !status.online);
        let err = backend
            .core()
            .home_layout(rd_core::home::SizeClass::Handheld)
            .unwrap_err();
        assert!(err.to_string().contains("not signed in"), "{err}");
        let err = rt.block_on(backend.download_game(1, true)).unwrap_err();
        assert!(err.to_string().contains("not signed in"), "{err}");
        let err = rt.block_on(backend.pair_poll()).unwrap_err();
        assert!(err.to_string().contains("no pairing"), "{err}");
        let err = rt
            .block_on(backend.play_game(1, &PlayOptions { skip_sync: false }))
            .unwrap_err();
        assert!(err.to_string().contains("not signed in"), "{err}");
        let settings = rt.block_on(backend.settings()).unwrap();
        assert!(settings.server_url.is_none());
        assert!(settings.device_name.is_some_and(|n| !n.is_empty()));
        assert!(settings.emulators.iter().any(|e| e.id == "retroarch"));
        assert!(rt
            .block_on(backend.set_emulator_location("nope", "/x"))
            .is_err());
        assert!(dir.path().join("data/rommdeck.db").is_file());
        // Export diagnostics works before pairing.
        let out = dir.path().join("out");
        let zip = rt
            .block_on(backend.export_diagnostics(out.to_str().unwrap()))
            .unwrap();
        assert!(std::path::Path::new(&zip).is_file(), "{zip}");
        assert!(zip.starts_with(out.to_str().unwrap()), "{zip}");
        drop(backend);
        drop(rt);
    }

    #[test]
    fn views_map_to_bridge_types() {
        let view = ConflictView {
            id: 4,
            game_id: GameId(9),
            game_name: "Sky Garden".into(),
            slot: "autosave".into(),
            emulator: "snes9x".into(),
            local: rd_core::ConflictSide {
                device: Some("Thor".into()),
                time: Some(
                    DateTime::parse_from_rfc3339("2026-11-30T10:00:00Z")
                        .unwrap()
                        .into(),
                ),
                playtime_minutes: Some(42),
                screenshot_path: None,
            },
            server: rd_core::ConflictSide::default(),
            context: ConflictContext::PreLaunch,
        };
        let info = conflict_info(view.clone());
        assert_eq!(
            (info.id, info.game_id, info.context.as_str()),
            (4, 9, "pre_launch")
        );
        assert_eq!(info.local.time.as_deref(), Some("2026-11-30T10:00:00Z"));
        assert_eq!(info.local.playtime_minutes, Some(42));
        assert!(matches!(
            play_outcome(PlayResult::Conflict {
                conflict: Box::new(view)
            }),
            PlayOutcome::Conflict { conflict } if conflict.id == 4
        ));
        assert!(matches!(
            play_outcome(PlayResult::Launched { session_id: 1 }),
            PlayOutcome::Launched
        ));
        assert!(matches!(
            play_outcome(PlayResult::NeedsEmulator {
                platform_name: "SNES".into()
            }),
            PlayOutcome::NeedsEmulator { platform_name } if platform_name == "SNES"
        ));
    }

    fn tile(state: InstallState, progress: Option<f32>) -> GameTileView {
        GameTileView {
            game: rd_core::GameRow {
                id: 7,
                platform_id: 2,
                platform_slug: "snes".into(),
                platform_name: "Super Nintendo".into(),
                name: "Sky Garden".into(),
                fs_name: "Sky Garden (USA).sfc".into(),
                cover_small: None,
                cover_large: None,
                install_state: state,
                install_progress: progress,
                favorite: true,
                last_played: Some("2026-11-30T10:00:00.000000Z".into()),
                release_year: None,
                size_bytes: 4,
                has_multiple_files: false,
            },
            cover_path: Some("/cache/a.webp".into()),
            color: 0xFF11_2233,
            sync: rd_core::SyncBadge::Pending,
            install_error: Some(rd_core::DownloadFailure::DiskFull),
        }
    }

    #[test]
    fn tiles_and_queries_map_to_bridge_types() {
        let t = game_tile(tile(InstallState::Downloading, Some(0.25)));
        assert!(matches!(t.install, InstallStatus::Downloading { progress } if progress == 0.25));
        assert_eq!(
            (t.id, t.cover_path.as_deref(), t.color, t.sync, t.favorite),
            (
                7,
                Some("/cache/a.webp"),
                0xFF11_2233,
                SyncBadge::Pending,
                true
            )
        );
        assert!(matches!(
            install_status(&tile(InstallState::Verifying, Some(0.5))),
            InstallStatus::Downloading { progress } if progress == 1.0
        ));
        assert!(matches!(
            install_status(&tile(InstallState::Failed, None)),
            InstallStatus::Failed {
                failure: DownloadFailure::DiskFull
            }
        ));
        assert!(matches!(
            install_status(&tile(InstallState::Paused, None)),
            InstallStatus::Paused { progress } if progress == 0.0
        ));
        assert_eq!(
            download_state(InstallState::Extracting),
            DownloadState::Extracting
        );
        let q = game_query(&LibraryQuery {
            platform_id: Some(3),
            collection_id: None,
            search: Some("  ".into()),
            installed_only: true,
            favorites_only: false,
            played: Some(false),
            genre: Some(" ".into()),
            sort: LibrarySort::RecentlyAdded,
            reverse: true,
        });
        assert_eq!(q.platform_id, Some(3));
        assert_eq!(q.search, None, "blank searches list everything");
        assert!(q.installed_only);
        assert_eq!(q.played, Some(false));
        assert_eq!(q.sort, rd_core::LibrarySort::RecentlyAdded);
        assert!(q.reverse);
        assert_eq!(q.genre, None, "a blank genre is no filter");
    }
}
