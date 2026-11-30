//! Background work (design 03 §3.9, 02 §2.4): what runs at start and after
//! pairing (heartbeat, crash recovery, reconcile, play-session upload,
//! library sync), the periodic loops (reconcile every 6 h, library refresh
//! every 15 min, session heartbeats), and reconnecting when the server comes
//! back.

use std::sync::{Arc, Weak};

use chrono::Utc;
use rd_emu::detect;
use rd_model::GameId;
use rd_sync::pending::PendingReason;
use rd_sync::{GameReport, SyncStatus, Transfer};

use crate::error::{CoreError, Result};
use crate::events::{CoreEvent, NoticeLevel};
use crate::{Shared, queries, server_record};

/// Starts the background work of a new core.
pub fn start(s: &Arc<Shared>, handle: &tokio::runtime::Handle, detect_emulators: bool) {
    if detect_emulators {
        let s2 = s.clone();
        handle.spawn_blocking(move || {
            if let Err(e) = detect(&s2) {
                tracing::warn!(error = %e, "emulator detection failed");
            }
        });
    }
    let s2 = s.clone();
    handle.spawn(async move {
        if s2.account().is_some() {
            connected(s2).await;
        } else {
            // Recovery of pending save work waits for a pairing; nothing can
            // launch without one anyway.
            s2.mark_recovered();
            s2.mark_started();
        }
    });
    let weak = Arc::downgrade(s);
    handle.spawn(loops(weak));
}

/// Detects emulators and stores the result (manual installs are kept).
pub fn detect(s: &Shared) -> Result<()> {
    let found = s.env.detect(s.packages.as_deref())?;
    s.with_db_mut(|c| Ok(detect::store_detected(c, &found, Utc::now())?))?;
    tracing::info!(count = found.len(), "emulators detected");
    Ok(())
}

/// Runs the after-connect work for a just-paired server (core runtime).
pub fn after_connect(s: &Arc<Shared>) {
    s.mark_starting();
    tokio::spawn(connected(s.clone()));
}

/// Heartbeat, crash recovery, reconcile, play sessions, library sync.
async fn connected(s: Arc<Shared>) {
    let Some(a) = s.account() else {
        s.mark_recovered();
        s.mark_started();
        return;
    };
    // Recovery first: launches wait for it, and it needs no heartbeat (the
    // stored capabilities pick the 5.4 or 5.5 path).
    let pending: Vec<_> = s
        .recovering
        .lock()
        .map(|mut p| std::mem::take(&mut *p))
        .unwrap_or_default();
    if !pending.is_empty() {
        // SyncEngine::recover runs before any reconcile (rd-sync's rule).
        match a.sync.recover().await {
            Ok(reports) => {
                for r in &reports {
                    note_report(&s, r, ReportContext::SessionEnd);
                }
            }
            Err(e) => tracing::warn!(error = %e, "session recovery failed"),
        }
        for id in pending {
            let res = s.with_db(|c| {
                let wrote: bool = c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM save_version WHERE session_id = ?1)",
                    [id.0],
                    |r| r.get(0),
                )?;
                s.tracker.complete_save_work(c, id, wrote)?;
                Ok(())
            });
            if let Err(e) = res {
                tracing::debug!(session = id.0, error = %e, "recovered session not completed");
            }
        }
    }
    s.mark_recovered();
    heartbeat(&s).await;
    if let Err(e) = reconcile(&s).await {
        tracing::warn!(error = %e, "start-up reconcile failed");
    }
    library_sync(&s).await;
    s.mark_started();
}

/// `GET /api/heartbeat`: reachability, and the version and capabilities.
async fn heartbeat(s: &Shared) -> bool {
    let Some(a) = s.account() else {
        return false;
    };
    match a.client.heartbeat().await {
        Ok(info) => {
            let changed = a.record().version.as_deref() != Some(info.version_string.as_str());
            if changed {
                let _ = s.with_db(|c| {
                    server_record::set_capabilities(c, a.server_id, &info.version_string, &info.raw)
                });
                a.update_record(|r| {
                    r.version = Some(info.version_string.clone());
                    r.capabilities = info.raw.clone();
                });
                s.events.emit(CoreEvent::StatusChanged);
            }
            s.set_online(true);
            true
        }
        Err(e) => {
            tracing::info!(error = %e, "the server did not answer the heartbeat");
            if e.is_offline() || e.is_retryable() {
                s.set_online(false);
            }
            false
        }
    }
}

/// Reconcile every installed game and every game with pending work, except
/// games that are running or may still be open (design 03 §3.9), then
/// upload play sessions.
pub async fn reconcile(s: &Arc<Shared>) -> Result<Vec<GameReport>> {
    let a = s.require_account()?;
    let mut games: Vec<GameId> = a.sync.games_needing_sync()?;
    games.extend(a.library.installed_games()?);
    games.sort();
    games.dedup();
    let in_use = s.with_db(|c| {
        let mut busy = Vec::new();
        for g in &games {
            if s.tracker.is_in_use(c, a.server_id, *g)? {
                busy.push(*g);
            }
        }
        Ok(busy)
    })?;
    games.retain(|g| !in_use.contains(g));
    let reports = if games.is_empty() {
        Vec::new()
    } else {
        a.sync.reconcile(&games).await
    };
    for r in &reports {
        note_report(s, r, ReportContext::Background);
    }
    if let Err(e) = a.sync.upload_play_sessions().await {
        tracing::debug!(error = %e, "play sessions stay queued");
    }
    if !reports.is_empty() {
        s.events.emit(CoreEvent::SyncChanged { game: None });
    }
    Ok(reports)
}

/// The first library sync after pairing, else a delta refresh.
async fn library_sync(s: &Arc<Shared>) {
    let Some(a) = s.account() else {
        return;
    };
    let full = match a.library.needs_full_sync() {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!(error = %e, "library state unknown");
            return;
        }
    };
    let result = if full {
        a.library.full_sync().await
    } else {
        a.library.refresh().await
    };
    match result {
        Ok(()) => {
            // The library may have recorded its first full sync.
            if let Ok(Some(r)) = s.with_db(|c| server_record::get(c, a.server_id)) {
                let ready_before = a.record().last_full_sync_at.is_some();
                let ready_now = r.last_full_sync_at.is_some();
                a.update_record(|rec| {
                    rec.last_full_sync_at = r.last_full_sync_at.clone();
                    rec.last_refresh_at = r.last_refresh_at.clone();
                });
                if ready_before != ready_now {
                    s.events.emit(CoreEvent::StatusChanged);
                }
            }
            s.events.emit(CoreEvent::LibraryChanged);
        }
        // WIRE-LIBRARY: expected until rd-library is merged.
        Err(CoreError::LibraryNotWired) => tracing::debug!("library sync skipped: not wired"),
        Err(e) => tracing::warn!(error = %e, "library sync failed"),
    }
}

/// The periodic work. Stops when the core is dropped.
async fn loops(weak: Weak<Shared>) {
    let Some(timings) = weak.upgrade().map(|s| s.timings.clone()) else {
        return;
    };
    let mut reconcile_tick = tokio::time::interval(timings.reconcile_every);
    let mut refresh_tick = tokio::time::interval(timings.refresh_every);
    let mut probe_tick = tokio::time::interval(timings.probe_every);
    let mut heartbeat_tick = tokio::time::interval(timings.session_heartbeat);
    // The first tick of an interval fires at once; start-up already did that work.
    reconcile_tick.tick().await;
    refresh_tick.tick().await;
    probe_tick.tick().await;
    heartbeat_tick.tick().await;
    loop {
        enum Tick {
            Reconcile,
            Refresh,
            Probe,
            Heartbeat,
        }
        let tick = tokio::select! {
            _ = reconcile_tick.tick() => Tick::Reconcile,
            _ = refresh_tick.tick() => Tick::Refresh,
            _ = probe_tick.tick() => Tick::Probe,
            _ = heartbeat_tick.tick() => Tick::Heartbeat,
        };
        let Some(s) = weak.upgrade() else { return };
        if s.is_shut_down() {
            return;
        }
        match tick {
            Tick::Reconcile => {
                if s.account().is_some()
                    && let Err(e) = reconcile(&s).await
                {
                    tracing::warn!(error = %e, "periodic reconcile failed");
                }
            }
            Tick::Refresh => library_sync(&s).await,
            Tick::Probe => {
                // Reconnect: the server answers again after being offline.
                if s.account().is_some() && !s.is_online() && heartbeat(&s).await {
                    tracing::info!("reconnected to the server");
                    if let Err(e) = reconcile(&s).await {
                        tracing::warn!(error = %e, "reconnect reconcile failed");
                    }
                }
            }
            Tick::Heartbeat => {
                let any = s.running.lock().is_ok_and(|r| !r.is_empty());
                if any && let Err(e) = s.with_db(|c| Ok(s.tracker.heartbeat_all(c)?)) {
                    tracing::debug!(error = %e, "session heartbeat failed");
                }
            }
        }
    }
}

/// Where a sync report came from (decides what the user hears about it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportContext {
    PreLaunch,
    SessionEnd,
    Background,
    Resolution,
}

/// Turn a sync report into connectivity, events and notices.
pub fn note_report(s: &Shared, r: &GameReport, ctx: ReportContext) {
    let game = r.game;
    if r.row.is_some() {
        // The server answered.
        s.set_online(true);
    }
    match &r.status {
        SyncStatus::Pending(PendingReason::Offline) => {
            s.set_online(false);
            if ctx == ReportContext::SessionEnd {
                s.events.notice(
                    NoticeLevel::Info,
                    "Saved on this device; it will sync when RomM is reachable",
                );
            }
        }
        SyncStatus::Pending(PendingReason::Unauthorized) => {
            s.events.notice(
                NoticeLevel::Warning,
                "RomM did not accept this device's sign-in. Reconnect to RomM in Settings.",
            );
        }
        SyncStatus::Pending(PendingReason::Unreadable(reason)) => {
            s.events.notice(
                NoticeLevel::Warning,
                format!("RommDeck can't read this game's saves ({reason})"),
            );
        }
        SyncStatus::Conflict(id) if ctx != ReportContext::PreLaunch => {
            if let Some(a) = s.account()
                && let Ok(c) = queries::conflict(s, *id)
                && let Ok(conflict) = queries::conflict_view(s, &a, &c)
            {
                s.events.emit(CoreEvent::ConflictDetected {
                    conflict: Box::new(conflict),
                });
            }
        }
        SyncStatus::Synced => match (ctx, r.transfer) {
            (ReportContext::SessionEnd, Transfer::Uploaded) => {
                s.events.notice(NoticeLevel::Success, "Save synced to RomM")
            }
            (ReportContext::PreLaunch, Transfer::Downloaded) => s
                .events
                .notice(NoticeLevel::Info, "Loaded the latest save from RomM"),
            _ => {}
        },
        _ => {}
    }
    if r.transfer != Transfer::None || ctx != ReportContext::Background {
        s.events.emit(CoreEvent::SyncChanged { game: Some(game) });
    }
}
