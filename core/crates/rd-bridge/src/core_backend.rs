//! The real backend (`StartConfig.demo_mode = false`): every API function
//! through `rd-core`, and rd-core's events forwarded as [`AppEvent`]s.
//!
//! WIRE-LIBRARY: library browsing, downloads, installs and library roots come
//! from `rd-library`, `rd-download` and `rd-media`, which are being built in
//! parallel. Until they are wired in, those functions return
//! [`LIBRARY_NOT_WIRED`]. Each placeholder is marked `WIRE-LIBRARY` below.

use std::sync::{Arc, Weak};

use anyhow::{anyhow, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use rd_core::{
    ConflictAnswer, ConflictView, Core, CoreEvent, CoreOptions, CoreStatus, PairPoll, PlayResult,
};
use rd_model::{ConflictContext, GameId};
use rd_platform::AppPaths;
use tokio::sync::broadcast::error::RecvError;

use crate::api::app::emit;
use crate::api::types::*;

/// What the library placeholders answer.
pub const LIBRARY_NOT_WIRED: &str = "library not wired yet";

fn not_wired<T>() -> Result<T> {
    Err(anyhow!(LIBRARY_NOT_WIRED))
}

pub struct CoreBackend {
    core: Arc<Core>,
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
        PlayResult::Error { message } => PlayOutcome::Error { message },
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
        } => AppEvent::DownloadProgress {
            game_id: game.0,
            received,
            total,
        },
        CoreEvent::InstallChanged { game } => AppEvent::InstallChanged { game_id: game.0 },
        CoreEvent::SyncChanged { game } => AppEvent::SyncChanged {
            game_id: game.map(|g| g.0),
        },
        CoreEvent::ConflictDetected { conflict } => AppEvent::ConflictDetected {
            conflict: conflict_info(*conflict),
        },
        CoreEvent::SessionStarted { game } => AppEvent::SessionStarted { game_id: game.0 },
        CoreEvent::SessionEnded { game } => AppEvent::SessionEnded { game_id: game.0 },
        CoreEvent::Notice { level, message } => AppEvent::Notice {
            level: notice_level(level),
            message,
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
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return,
            };
            let Some(core) = weak.upgrade() else { return };
            emit(app_event(&core, event));
        });
    if let Err(e) = spawned {
        eprintln!("rd_bridge: could not start the event thread: {e}");
    }
}

impl CoreBackend {
    pub fn start(config: &StartConfig) -> Result<Self> {
        let options = CoreOptions::new(AppPaths {
            data_dir: config.data_dir.clone().into(),
            default_library_dir: config.default_library_dir.clone().into(),
        });
        let core = Arc::new(Core::new(options)?);
        forward_events(&core);
        Ok(Self { core })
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
        // WIRE-LIBRARY: rd_library::LibraryService::refresh (through rd-core's LibraryPort).
        not_wired()
    }

    pub async fn home(&self) -> Result<HomeModel> {
        // WIRE-LIBRARY: rd_library::query::{recently_played, recently_added, platforms}.
        not_wired()
    }

    pub async fn platforms(&self) -> Result<Vec<PlatformTile>> {
        // WIRE-LIBRARY: rd_library::query::platforms.
        not_wired()
    }

    pub async fn library_page(
        &self,
        _q: &LibraryQuery,
        _offset: u32,
        _limit: u32,
    ) -> Result<LibraryPage> {
        // WIRE-LIBRARY: rd_library::query::games(GameQuery, offset, limit).
        not_wired()
    }

    pub async fn game_detail(&self, _id: i64) -> Result<GameDetail> {
        // WIRE-LIBRARY: rd_library::query::{game, game_files, detail_json} and
        // LibraryService::fetch_detail, plus self.core.game_saves(id) and
        // self.core.game_player(id) for `saves` and `player`.
        not_wired()
    }

    pub async fn set_favorite(&self, _id: i64, _fav: bool) -> Result<()> {
        // WIRE-LIBRARY: rd_library::LibraryService::set_favorite.
        not_wired()
    }

    // ---------- Downloads ----------

    pub async fn download_game(&self, _id: i64, _play: bool) -> Result<()> {
        // WIRE-LIBRARY: rd_download::DownloadManager::enqueue_game. On
        // DownloadEvent::Installed { play_when_ready: true }, call
        // self.core.play(game, false), which emits SessionStarted and then
        // SessionEnded like any other launch.
        not_wired()
    }

    pub async fn downloads(&self) -> Result<Vec<DownloadItem>> {
        // WIRE-LIBRARY: rd_download::DownloadManager::queue.
        not_wired()
    }

    pub async fn download_pause(&self, _id: i64) -> Result<()> {
        // WIRE-LIBRARY: rd_download::DownloadManager::pause.
        not_wired()
    }

    pub async fn download_resume(&self, _id: i64) -> Result<()> {
        // WIRE-LIBRARY: rd_download::DownloadManager::resume.
        not_wired()
    }

    pub async fn download_cancel(&self, _id: i64) -> Result<()> {
        // WIRE-LIBRARY: rd_download::DownloadManager::cancel.
        not_wired()
    }

    pub async fn uninstall_game(&self, _id: i64) -> Result<()> {
        // WIRE-LIBRARY: rd_library::install::uninstall.
        not_wired()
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
            // WIRE-LIBRARY: rd_library::roots::{list, free_bytes}.
            library_roots: Vec::new(),
            emulators: s.emulators.into_iter().map(emulator_info).collect(),
            states_mode: s.states_mode,
        })
    }

    pub async fn add_library_root(&self, _path: &str) -> Result<()> {
        // WIRE-LIBRARY: rd_library::roots::add.
        not_wired()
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
    fn real_mode_starts_unpaired_and_library_calls_are_placeholders() {
        let dir = tempfile::tempdir().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        // Started from inside an async runtime, as flutter_rust_bridge does.
        let backend = rt.block_on(async { CoreBackend::start(&config(dir.path())).unwrap() });
        let status = rt.block_on(backend.status()).unwrap();
        assert!(!status.paired && !status.demo_mode && !status.online);
        let err = rt.block_on(backend.home()).unwrap_err();
        assert_eq!(err.to_string(), LIBRARY_NOT_WIRED);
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
}
