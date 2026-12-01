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
use rd_sync::{DiskOutcome, GameReport, SessionEnd, SyncStatus, Transfer};

use crate::Shared;
use crate::account::Account;
use crate::background::{self, ReportContext};
use crate::error::Result;
use crate::events::{CoreEvent, Notice, NoticeLevel};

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
            Notice::SessionSaveFailed {
                detail: e.to_string(),
            },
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
    // Where the save was looked for, at info level: with the outcome below,
    // a diagnostics export says why a session uploaded nothing.
    a.locator
        .log_session_lookup(ended.id.0, ended.game_id, &ended.player_id);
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
    tracing::info!(
        session = ended.id.0,
        game = ended.game_id.0,
        "session end: {}",
        save_outcome(&report)
    );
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

/// What the session-end save work did, in words for the log. Details that
/// may quote the server are kept free of URLs (info level).
fn save_outcome(r: &GameReport) -> String {
    let pending = |reason: &rd_sync::pending::PendingReason| match reason.detail() {
        Some(d) => format!("{}: {}", reason.code(), without_urls(d)),
        None => reason.code().to_owned(),
    };
    match (&r.status, r.transfer, r.disk) {
        (SyncStatus::NotSynced, ..) => "no save sync for this player; nothing uploaded".into(),
        (SyncStatus::Pending(reason), _, Some(DiskOutcome::Absent)) => format!(
            "no save file to upload; the server check is pending ({})",
            pending(reason)
        ),
        (SyncStatus::Pending(reason), ..) => {
            format!("save not uploaded yet: sync pending ({})", pending(reason))
        }
        (SyncStatus::Conflict(id), ..) => {
            format!("save not uploaded: conflict {id} with the server's save waits for the user")
        }
        (SyncStatus::Synced, Transfer::Uploaded, _) => "save uploaded".into(),
        (SyncStatus::Synced, Transfer::Downloaded, _) => "the server's save was downloaded".into(),
        (SyncStatus::Synced, Transfer::Agreed, _) => {
            "the server already holds this save; nothing uploaded".into()
        }
        (SyncStatus::Synced, Transfer::FollowedDeletion, _) => {
            "the server deleted this save; the local copy moved to the vault".into()
        }
        (SyncStatus::Synced, Transfer::None, None | Some(DiskOutcome::Absent)) => {
            "no save file to upload".into()
        }
        (SyncStatus::Synced, Transfer::None, Some(DiskOutcome::Unchanged)) => {
            "save unchanged since the last sync; nothing to upload".into()
        }
        (SyncStatus::Synced, Transfer::None, Some(other)) => {
            format!("nothing uploaded (disk check: {other:?})")
        }
    }
}

/// `text` with every word that holds a URL replaced, so it can be logged at
/// info level.
fn without_urls(text: &str) -> String {
    text.split(' ')
        .map(|w| if w.contains("://") { "<url>" } else { w })
        .collect::<Vec<_>>()
        .join(" ")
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

#[cfg(test)]
mod tests {
    use rd_model::GameId;
    use rd_sync::pending::PendingReason;

    use super::*;

    fn report(status: SyncStatus, transfer: Transfer, disk: Option<DiskOutcome>) -> GameReport {
        GameReport {
            game: GameId(1),
            disk,
            transfer,
            status,
            row: None,
        }
    }

    #[test]
    fn session_end_outcomes_say_why_nothing_was_uploaded() {
        use DiskOutcome::*;
        let rows = [
            (
                SyncStatus::Synced,
                Transfer::None,
                Some(Absent),
                "no save file to upload",
            ),
            (
                SyncStatus::Synced,
                Transfer::Uploaded,
                Some(Cached),
                "save uploaded",
            ),
            (
                SyncStatus::Synced,
                Transfer::None,
                Some(Unchanged),
                "save unchanged since the last sync; nothing to upload",
            ),
            (
                SyncStatus::NotSynced,
                Transfer::None,
                None,
                "no save sync for this player; nothing uploaded",
            ),
            (
                SyncStatus::Pending(PendingReason::Offline),
                Transfer::None,
                Some(Cached),
                "save not uploaded yet: sync pending (offline)",
            ),
            (
                SyncStatus::Pending(PendingReason::Offline),
                Transfer::None,
                Some(Absent),
                "no save file to upload; the server check is pending (offline)",
            ),
            (
                SyncStatus::Pending(PendingReason::ServerUnknown(
                    "the server rejected the request (400) at https://romm.example/api/sync/negotiate".into(),
                )),
                Transfer::None,
                Some(Cached),
                "save not uploaded yet: sync pending (server_unknown: the server rejected the request (400) at <url>)",
            ),
            (
                SyncStatus::Pending(PendingReason::Unreadable("C:/RA/saves: denied".into())),
                Transfer::None,
                None,
                "save not uploaded yet: sync pending (unreadable: C:/RA/saves: denied)",
            ),
            (
                SyncStatus::Conflict(7),
                Transfer::None,
                Some(Cached),
                "save not uploaded: conflict 7 with the server's save waits for the user",
            ),
            (
                SyncStatus::Synced,
                Transfer::Agreed,
                Some(Cached),
                "the server already holds this save; nothing uploaded",
            ),
        ];
        for (status, transfer, disk, want) in rows {
            let r = report(status, transfer, disk);
            assert_eq!(save_outcome(&r), want, "{r:?}");
        }
    }

    #[test]
    fn urls_are_removed_from_logged_details() {
        for (text, want) in [
            ("plain words", "plain words"),
            ("see http://h:8080/x now", "see <url> now"),
            ("(https://h/api)", "<url>"),
            ("", ""),
        ] {
            assert_eq!(without_urls(text), want, "{text}");
        }
    }
}
