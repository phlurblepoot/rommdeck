//! Knowing when a game ends, and what happens then (design 04 §4.7, design
//! 03 §3.9 "Session end").
//!
//! A thread feeds `rd_platform::signals` (desktop process exits, Android
//! lifecycle callbacks) into the session tracker. Each ended session then
//! runs, in the background: the sync engine's `end_session` (cache, push,
//! acknowledge, upload play time), the tracker's `complete_save_work` (which
//! discards short sessions that wrote no save), and clearing "now playing".

use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Weak};
use std::time::Duration;

use rd_db::rusqlite::params;
use rd_emu::session::{EndedSession, ProcessRef, TrackerConfig};
use rd_model::GameId;
use rd_platform::{SessionSignal, signals};
use rd_sync::{DiskOutcome, SessionEnd};

use crate::Shared;
use crate::account::Account;
use crate::background::{self, ReportContext};
use crate::error::Result;
use crate::events::{CoreEvent, NoticeLevel};

/// Starts the thread that turns platform signals into ended sessions. It
/// stops when the core is dropped.
pub fn start_signal_watcher(shared: &Arc<Shared>, handle: tokio::runtime::Handle) {
    let rx = signals::subscribe();
    let weak: Weak<Shared> = Arc::downgrade(shared);
    let spawned = std::thread::Builder::new()
        .name("rd-core-signals".into())
        .spawn(move || {
            loop {
                let signal = match rx.recv_timeout(Duration::from_millis(250)) {
                    Ok(signal) => Some(signal),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let Some(s) = weak.upgrade() else { return };
                if s.is_shut_down() {
                    return;
                }
                if let Some(signal) = signal {
                    on_signal(&s, &signal, &handle);
                }
            }
        });
    if let Err(e) = spawned {
        tracing::error!(error = %e, "could not start the session signal watcher");
    }
}

fn on_signal(s: &Arc<Shared>, signal: &SessionSignal, handle: &tokio::runtime::Handle) {
    match s.with_db(|c| Ok(s.tracker.on_signal(c, signal)?)) {
        Ok(ended) => {
            for e in ended {
                handle.spawn(handle_end(s.clone(), e));
            }
        }
        Err(e) => tracing::warn!(error = %e, ?signal, "could not apply a session signal"),
    }
}

/// Runs the end handling of a session (from the core's runtime).
pub fn spawn_end(s: &Arc<Shared>, ended: EndedSession) {
    tokio::spawn(handle_end(s.clone(), ended));
}

async fn handle_end(s: Arc<Shared>, ended: EndedSession) {
    let game = ended.game_id;
    if let Ok(mut running) = s.running.lock() {
        running.remove(&ended.id.0);
    }
    s.events.emit(CoreEvent::SessionEnded { game });
    if let Err(e) = end_work(&s, &ended).await {
        tracing::warn!(game = game.0, error = %e, "session end work failed");
        s.events.notice(
            NoticeLevel::Error,
            format!("The save of the last session could not be processed: {e}"),
        );
    }
    s.busy_dec();
}

async fn end_work(s: &Arc<Shared>, ended: &EndedSession) -> Result<()> {
    let Some(a) = s.account().filter(|a| a.server_id == ended.server_id) else {
        // Signed out meanwhile: the save work stays pending for recovery.
        tracing::info!(
            session = ended.id.0,
            "no paired server; save work stays pending"
        );
        return Ok(());
    };
    // Design 04 §4.7: a session under 30 s that wrote no save is discarded.
    // rd-sync uploads play time inside `end_session`, before the tracker can
    // decide, so a short session is held back (marked discarded) until the
    // save work says whether it wrote a save.
    let reason = ended.reason.as_str();
    let short = ended.duration < TrackerConfig::default().min_session;
    if short {
        s.with_db(|c| {
            c.execute(
                "UPDATE play_session SET end_reason = 'discarded' WHERE id = ?1",
                [ended.id.0],
            )?;
            Ok(())
        })?;
    }
    let report = a
        .sync
        .end_session(
            ended.id.0,
            SessionEnd {
                ended_at: ended.ended_at,
                active_ms: ended.duration.as_millis() as i64,
                reason: reason.to_owned(),
                // Android cannot tell whether the emulator still holds the game.
                maybe_open: matches!(ended.process, Some(ProcessRef::Package(_))),
            },
        )
        .await?;
    let wrote = report.disk == Some(DiskOutcome::Cached);
    s.with_db(|c| {
        if short && wrote {
            // It wrote a save: keep it after all.
            c.execute(
                "UPDATE play_session SET end_reason = ?2 WHERE id = ?1",
                params![ended.id.0, reason],
            )?;
        }
        s.tracker.complete_save_work(c, ended.id, wrote)?;
        Ok(())
    })?;
    if short
        && wrote
        && let Err(e) = a.sync.upload_play_sessions().await
    {
        tracing::debug!(error = %e, "play sessions stay queued");
    }
    background::note_report(s, &report, ReportContext::SessionEnd);
    // The game page asks the server for play time again.
    if let Ok(mut fetched) = a.details_fetched.lock() {
        fetched.remove(&ended.game_id);
    }
    clear_presence(&a).await;
    Ok(())
}

/// "Now playing" is best effort: it never delays anything.
async fn clear_presence(a: &Account) {
    let call = a.client.clear_activity(&a.device_id);
    match tokio::time::timeout(Duration::from_secs(5), call).await {
        Ok(Err(e)) => tracing::debug!(error = %e, "could not clear now-playing"),
        Err(_) => tracing::debug!("clearing now-playing timed out"),
        Ok(Ok(())) => {}
    }
}

/// Sends "now playing" every minute while the session runs (design 03 §3.15).
pub fn spawn_presence(s: &Arc<Shared>, a: Arc<Account>, session: i64, game: GameId) {
    let weak = Arc::downgrade(s);
    let every = s.timings.activity_heartbeat;
    tokio::spawn(async move {
        loop {
            let running = weak.upgrade().is_some_and(|s| {
                !s.is_shut_down() && s.running.lock().is_ok_and(|r| r.contains_key(&session))
            });
            if !running {
                return;
            }
            let call = a.client.activity_heartbeat(game, &a.device_id);
            if let Ok(Err(e)) = tokio::time::timeout(Duration::from_secs(10), call).await {
                tracing::debug!(error = %e, "now-playing heartbeat failed");
            }
            tokio::time::sleep(every).await;
        }
    });
}
