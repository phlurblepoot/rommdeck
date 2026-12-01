//! Installing games (design 02 §2.6): queueing downloads with the install
//! policy of the game's player, reordering the queue, the queue's events,
//! "Download and play", and uninstalling.

use std::sync::{Arc, Weak};

use rd_download::{DownloadEvent, EnqueueOptions, InstallPolicy};
use rd_library::install;
use rd_model::{GameId, InstallState};
use tokio::sync::mpsc;

use crate::account::Account;
use crate::error::{CoreError, Result};
use crate::events::{CoreEvent, Notice, NoticeLevel};
use crate::library::GameInfo;
use crate::views::{DownloadView, LaunchError, PlayResult};
use crate::{Shared, browse, launch};

/// What to do with a game's files, from the player that will open them:
/// an `.m3u` when it wants one, zips extracted when it cannot open them.
/// Without an installed player, the platform's first catalog player decides.
pub fn install_policy(s: &Shared, a: &Account, info: &GameInfo) -> Result<InstallPolicy> {
    let player = match s.with_db(|c| s.env.choose(c, a.server_id, info))? {
        Ok(chosen) => Some(chosen.player),
        Err(_) => s.env.platform_id(info).and_then(|p| {
            s.env
                .catalog
                .players_for(&p, s.os)
                .first()
                .map(|p| (*p).clone())
        }),
    };
    Ok(player
        .and_then(|p| {
            let e = s.env.emulator(&p.emulator)?;
            let core = p.core.as_deref();
            Some(InstallPolicy {
                make_m3u: e.wants_m3u(core),
                extract_archives: !e.accepts_archives(core),
            })
        })
        .unwrap_or_default())
}

/// Queue a game into the default library folder. With `play_when_ready`
/// it goes to the front and launches once installed (at once when it
/// already is).
pub fn download_game(s: &Arc<Shared>, game: GameId, play_when_ready: bool) -> Result<()> {
    let a = s.require_account()?;
    let info = a
        .library
        .game(game)?
        .ok_or(CoreError::UnknownGame(game.0))?;
    if a.library.install(game)?.is_some_and(|i| i.is_playable()) {
        if play_when_ready {
            spawn_play(s, game);
        }
        return Ok(());
    }
    let policy = install_policy(s, &a, &info)?;
    // The folder the user picked (onboarding or Settings), else the default.
    let root =
        s.with_db(|c| crate::onboarding::install_root(c, s.os, &s.paths.default_library_dir))?;
    a.downloads
        .enqueue_game(
            game,
            root,
            EnqueueOptions {
                play_when_ready,
                policy,
                ..EnqueueOptions::default()
            },
        )
        .map_err(CoreError::from_anyhow)?;
    tracing::info!(game = game.0, play_when_ready, ?policy, "download queued");
    Ok(())
}

/// The queue: running first, then the waiting games (queued and paused,
/// in their order), then failed ones.
pub fn downloads(s: &Shared) -> Result<Vec<DownloadView>> {
    let a = s.require_account()?;
    let queue = a.downloads.queue().map_err(CoreError::from_anyhow)?;
    let mut out = Vec::with_capacity(queue.len());
    for status in queue {
        if let Some(tile) = browse::game(s, &a, GameId(status.game_id))? {
            out.push(DownloadView { tile, status });
        }
    }
    Ok(out)
}

pub fn pause(s: &Shared, game: GameId) -> Result<()> {
    let a = s.require_account()?;
    a.downloads.pause(game).map_err(CoreError::from_anyhow)
}

pub fn resume(s: &Shared, game: GameId) -> Result<()> {
    let a = s.require_account()?;
    a.downloads.resume(game).map_err(CoreError::from_anyhow)
}

/// Move a waiting (queued or paused) download to position `to` among the
/// waiting ones, 0 being the next to start (`rd_download::order`).
pub fn move_in_queue(s: &Shared, game: GameId, to: usize) -> Result<()> {
    let a = s.require_account()?;
    let moved = a
        .downloads
        .move_in_queue(game, to)
        .map_err(CoreError::from_anyhow)?;
    if !moved {
        return Err(CoreError::Invalid(
            "only a waiting download can be moved".into(),
        ));
    }
    tracing::info!(game = game.0, to, "download moved in the queue");
    s.events.emit(CoreEvent::InstallChanged { game });
    Ok(())
}

pub fn cancel(s: &Shared, game: GameId) -> Result<()> {
    let a = s.require_account()?;
    a.downloads.cancel(game).map_err(CoreError::from_anyhow)
}

/// Remove a game from this device: a download in progress is cancelled,
/// an install is deleted (its saves stay with the emulator and the vault).
pub fn uninstall(s: &Shared, game: GameId) -> Result<()> {
    let a = s.require_account()?;
    let running = s
        .running
        .lock()
        .is_ok_and(|r| r.values().any(|g| g.game == game));
    if running {
        return Err(CoreError::Invalid("the game is running".into()));
    }
    let state = s.with_db(|c| {
        Ok(install::get(c, a.server_id, game)
            .map_err(CoreError::from_anyhow)?
            .map(|r| r.state))
    })?;
    match state {
        None | Some(InstallState::NotInstalled) => return Ok(()),
        Some(
            InstallState::Queued
            | InstallState::Downloading
            | InstallState::Paused
            | InstallState::Verifying
            | InstallState::Extracting
            | InstallState::Failed,
        ) => return cancel(s, game),
        Some(InstallState::Installed | InstallState::Missing | InstallState::Orphaned) => {}
    }
    s.with_db(|c| install::uninstall(c, a.server_id, game, true).map_err(CoreError::from_anyhow))?;
    tracing::info!(game = game.0, "uninstalled");
    s.events.emit(CoreEvent::InstallChanged { game });
    s.events.emit(CoreEvent::LibraryChanged);
    Ok(())
}

/// Forwards the queue's events as core events; launches "Download and
/// play" games. Ends when the account's download manager is gone.
pub(crate) async fn forward_events(
    shared: Weak<Shared>,
    account: Weak<Account>,
    mut rx: mpsc::UnboundedReceiver<DownloadEvent>,
) {
    while let Some(event) = rx.recv().await {
        let Some(s) = shared.upgrade() else { return };
        match event {
            DownloadEvent::Progress {
                game_id,
                received,
                total,
                bytes_per_sec,
            } => s.events.emit(CoreEvent::DownloadProgress {
                game: GameId(game_id),
                received,
                total,
                bytes_per_sec,
                eta_secs: rd_download::order::eta_secs(
                    total.saturating_sub(received),
                    bytes_per_sec,
                ),
            }),
            DownloadEvent::StateChanged { game_id, .. } => {
                s.events.emit(CoreEvent::InstallChanged {
                    game: GameId(game_id),
                });
            }
            DownloadEvent::Installed {
                game_id,
                play_when_ready,
            } => {
                tracing::info!(game = game_id, "installed");
                s.events.emit(CoreEvent::DownloadFinished {
                    game: GameId(game_id),
                });
                if play_when_ready {
                    spawn_play(&s, GameId(game_id));
                }
            }
            DownloadEvent::Failed { game_id, failure } => {
                let game_name = account
                    .upgrade()
                    .and_then(|a| a.library.game(GameId(game_id)).ok().flatten())
                    .map(|g| g.name)
                    .unwrap_or_else(|| format!("#{game_id}"));
                s.events.notice(
                    NoticeLevel::Error,
                    Notice::DownloadFailed { game_name, failure },
                );
            }
        }
    }
}

/// "Download and play": launch through the one launch function. Outcomes
/// the caller can no longer return come back as events.
fn spawn_play(s: &Arc<Shared>, game: GameId) {
    let s = s.clone();
    tokio::spawn(async move {
        match launch::play(&s, game, false).await {
            Ok(PlayResult::Launched { .. }) => {}
            Ok(PlayResult::Conflict { conflict }) => {
                s.events.emit(CoreEvent::ConflictDetected { conflict });
            }
            Ok(PlayResult::NeedsEmulator { platform_name }) => s.events.notice(
                NoticeLevel::Warning,
                Notice::DownloadedNeedsEmulator { platform_name },
            ),
            Ok(PlayResult::NeedsDownload) => s
                .events
                .notice(NoticeLevel::Warning, Notice::DownloadedFilesMissing),
            Ok(PlayResult::Error { error }) => s
                .events
                .notice(NoticeLevel::Error, Notice::LaunchFailed { error }),
            Err(e) => s.events.notice(
                NoticeLevel::Error,
                Notice::LaunchFailed {
                    error: LaunchError::StartFailed {
                        detail: e.to_string(),
                    },
                },
            ),
        }
    });
}
