//! The one launch function (design 04 §4.1). Every way of starting a game
//! goes through [`play`], so none skips pre-launch save sync (design 03 §3.2
//! rule 8):
//!
//! 1. resolve the player (none installed → [`PlayResult::NeedsEmulator`]);
//! 2. check the install (not installed → [`PlayResult::NeedsDownload`]);
//! 3. BIOS checks are not done in Milestone 1;
//! 4. plan the launch (`rd_emu::plan_launch`);
//! 5. pre-launch sync with a 5 s budget, extended while the server answers
//!    (20 s at most); a conflict stops here with a stored id
//!    ([`PlayResult::Conflict`]) and launches after [`resolve_and_play`];
//! 6. record the session, start the emulator, attach the process; the
//!    session end runs the save work in the background (`sessions`).

use std::sync::Arc;

use rd_emu::session::{NewSession, ProcessRef};
use rd_emu::{LaunchPlan, SessionOptions, plan_launch};
use rd_model::GameId;
use rd_platform::LaunchSpec;
use rd_sync::{PreLaunch, SyncStatus};

use crate::account::Account;
use crate::background::{self, ReportContext};
use crate::error::{CoreError, Result};
use crate::events::CoreEvent;
use crate::views::{ConflictAnswer, PlayResult, SyncBadge};
use crate::{RunningGame, Shared, queries, sessions};

pub async fn play(s: &Arc<Shared>, game: GameId, skip_sync: bool) -> Result<PlayResult> {
    // A crash left a session's save work pending: finish it first.
    s.wait_recovered().await;
    let a = s.require_account()?;
    let running = s
        .running
        .lock()
        .is_ok_and(|r| r.values().any(|g| g.game == game));
    if running {
        return Ok(PlayResult::Error {
            message: "this game is already running".into(),
        });
    }
    let info = a
        .library
        .game(game)?
        .ok_or(CoreError::UnknownGame(game.0))?;

    // 1. The player.
    let chosen = match s.with_db(|c| s.env.choose(c, a.server_id, &info))? {
        Ok(chosen) => chosen,
        Err(_) => {
            let platform_name = s
                .env
                .platform_id(&info)
                .and_then(|p| s.env.catalog.platform(&p).map(|p| p.name.clone()))
                .unwrap_or_else(|| info.platform_name.clone());
            return Ok(PlayResult::NeedsEmulator { platform_name });
        }
    };
    // 2. The install.
    let files = match a.library.install(game)? {
        Some(i) if i.is_playable() => i.files,
        _ => None,
    };
    let Some(files) = files else {
        return Ok(PlayResult::NeedsDownload);
    };
    // Builds before the Android fix installed into RommDeck's private folder,
    // which emulators cannot read: RetroArch then starts with a black screen.
    if !crate::platform::readable_by_emulators(s.os, &files.rom) {
        tracing::warn!(
            game = game.0,
            "install is in a folder emulators cannot read"
        );
        return Ok(PlayResult::Error {
            message: "Emulators can't open this copy: an earlier RommDeck build saved it in \
                      RommDeck's private storage. Uninstall it on this page, then download it \
                      again."
                .into(),
        });
    }
    // 3. BIOS: Milestone 1 does not check (design 04 §4.8 comes later).
    // 4. The plan.
    let Some(emulator) = s.env.emulator(&chosen.player.emulator) else {
        return Ok(PlayResult::NeedsEmulator {
            platform_name: info.platform_name,
        });
    };
    let discovered = s.env.discover(emulator, &chosen.install.location);
    let session_dir = s.paths.tmp_dir().join("session").join(game.0.to_string());
    let plan = match plan_launch(
        &s.env.catalog,
        &chosen.player,
        s.os,
        &chosen.install.location,
        &files,
        &discovered.locations,
        &SessionOptions {
            display: None,
            session_dir,
        },
    ) {
        Ok(p) => p,
        Err(e) => {
            return Ok(PlayResult::Error {
                message: e.to_string(),
            });
        }
    };
    let player_id = chosen.player.id();

    // 5. Pre-launch sync.
    if !skip_sync {
        match a
            .sync
            .pre_launch(game, Some(&player_id), s.timings.pre_launch)
            .await
        {
            PreLaunch::Conflict(prompt) => {
                // Not launching now: background sync may touch the game again.
                a.sync.launch_aborted(game);
                s.events.emit(CoreEvent::SyncChanged { game: Some(game) });
                let conflict = Box::new(queries::conflict_view(s, &a, &prompt.conflict)?);
                return Ok(PlayResult::Conflict { conflict });
            }
            PreLaunch::Launch(report) => {
                background::note_report(s, &report, ReportContext::PreLaunch);
            }
        }
    }

    // 6. Start it.
    start(s, &a, game, &player_id, plan).await
}

async fn start(
    s: &Arc<Shared>,
    a: &Arc<Account>,
    game: GameId,
    player_id: &str,
    plan: LaunchPlan,
) -> Result<PlayResult> {
    let abort = |message: String| {
        a.sync.launch_aborted(game);
        Ok(PlayResult::Error { message })
    };
    if let Err(e) = plan.write_session_files() {
        return abort(format!("could not prepare the launch: {e}"));
    }
    let (process, android_display_id) = match &plan.spec {
        LaunchSpec::AndroidIntent {
            package,
            display_id,
            ..
        } => (Some(ProcessRef::Package(package.clone())), *display_id),
        LaunchSpec::Process { .. } => (None, None),
    };
    // The session row exists before the emulator starts (design 04 §4.7).
    let session = s.with_db(|c| {
        Ok(s.tracker.begin(
            c,
            &NewSession {
                server_id: a.server_id,
                game_id: game,
                player_id: player_id.to_owned(),
                display_key: None,
                process,
                android_display_id,
            },
        )?)
    });
    let session = match session {
        Ok(id) => id,
        Err(e) => return abort(format!("could not record the session: {e}")),
    };
    s.busy_inc();
    if let Ok(mut running) = s.running.lock() {
        running.insert(session.0, RunningGame { game });
    }
    s.events.emit(CoreEvent::SessionStarted { game });

    let launcher = s.launcher.clone();
    let spec = plan.spec.clone();
    let launched = tokio::task::spawn_blocking(move || launcher.launch(&spec))
        .await
        .map_err(|e| anyhow::anyhow!("the launcher stopped: {e}"))
        .and_then(|r| r);
    let handle = match launched {
        Ok(h) => h,
        Err(e) => {
            tracing::warn!(game = game.0, error = %format!("{e:#}"), "launch failed");
            let _ = s.with_db(|c| Ok(s.tracker.abort(c, session)?));
            if let Ok(mut running) = s.running.lock() {
                running.remove(&session.0);
            }
            a.sync.launch_aborted(game);
            // Every SessionStarted is followed by a SessionEnded.
            s.events.emit(CoreEvent::SessionEnded { game });
            s.busy_dec();
            return Ok(PlayResult::Error {
                message: format!("{e:#}"),
            });
        }
    };
    match s.with_db(|c| Ok(s.tracker.attach(c, session, &handle)?)) {
        // It exited before it was attached (a launch that failed at once).
        Ok(Some(ended)) => sessions::spawn_end(s, ended),
        Ok(None) => sessions::spawn_presence(s, a.clone(), session.0, game),
        Err(e) => tracing::warn!(error = %e, "could not attach the session's process"),
    }
    tracing::info!(game = game.0, session = session.0, %player_id, "game launched");
    // "Recently played" on this device, before the server hears of it.
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Micros, true);
    let stamped = s.with_db(|c| {
        c.execute(
            "UPDATE install SET last_played_local = ?3 WHERE server_id = ?1 AND game_id = ?2",
            rd_db::rusqlite::params![a.server_id.0, game.0, now],
        )?;
        Ok(())
    });
    if let Err(e) = stamped {
        tracing::debug!(error = %e, "last played not recorded");
    }
    s.events.emit(CoreEvent::LibraryChanged);
    Ok(PlayResult::Launched {
        session_id: session.0,
    })
}

fn badge(status: &SyncStatus) -> SyncBadge {
    match status {
        SyncStatus::Synced => SyncBadge::Synced,
        SyncStatus::Conflict(_) => SyncBadge::Conflict,
        SyncStatus::NotSynced => SyncBadge::None,
        SyncStatus::Pending(rd_sync::pending::PendingReason::Offline) => SyncBadge::Offline,
        SyncStatus::Pending(_) => SyncBadge::Pending,
    }
}

/// Resolve a conflict (design 03 §3.11); nothing launches.
pub async fn resolve(
    s: &Arc<Shared>,
    conflict_id: i64,
    answer: ConflictAnswer,
) -> Result<SyncBadge> {
    let a = s.require_account()?;
    if answer == ConflictAnswer::PlayWithoutSync {
        return Ok(SyncBadge::Conflict);
    }
    let report = a.sync.resolve_conflict(conflict_id, answer.into()).await?;
    background::note_report(s, &report, ReportContext::Resolution);
    Ok(badge(&report.status))
}

/// Resolve the conflict a launch stopped at, then launch.
pub async fn resolve_and_play(
    s: &Arc<Shared>,
    conflict_id: i64,
    answer: ConflictAnswer,
) -> Result<PlayResult> {
    let conflict = queries::conflict(s, conflict_id)?;
    let game = conflict.line.game_id;
    if answer == ConflictAnswer::PlayWithoutSync {
        // The conflict stays open; the game starts on the local save.
        return play(s, game, true).await;
    }
    if let Err(e) = resolve(s, conflict_id, answer).await {
        return Ok(PlayResult::Error {
            message: e.to_string(),
        });
    }
    play(s, game, false).await
}
