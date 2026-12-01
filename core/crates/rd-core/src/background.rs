//! Background work (design 03 §3.9, 02 §2.4): what runs at start and after
//! pairing (the account's download workers and artwork fetcher, checking
//! installs on disk, crash recovery, heartbeat, queued favourites, library
//! sync, reconcile, play-session upload), the periodic loops (reconcile
//! every 6 h, library refresh every 15 min, session heartbeats), and
//! reconnecting when the server comes back.

use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use chrono::Utc;
use rd_emu::detect;
use rd_library::{SyncProgress, SyncReport, install};
use rd_model::GameId;
use rd_sync::pending::PendingReason;
use rd_sync::{GameReport, SyncStatus, Transfer};

use crate::account::Account;
use crate::error::{CoreError, Result};
use crate::events::{CoreEvent, NoticeLevel};
use crate::{Shared, browse, queries, server_record};

/// Sync progress triggers at most one `LibraryChanged` this often (and one
/// per platform).
const PROGRESS_EVERY: Duration = Duration::from_secs(1);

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

/// Downloads and artwork, installs on disk, crash recovery, heartbeat,
/// queued favourites, library sync, reconcile, play sessions.
async fn connected(s: Arc<Shared>) {
    let Some(a) = s.account() else {
        s.mark_recovered();
        s.mark_started();
        return;
    };
    a.start(&s);
    match s.with_db(|c| install::verify_on_disk(c, a.server_id).map_err(CoreError::from_anyhow)) {
        Ok(0) => {}
        Ok(n) => {
            tracing::info!(missing = n, "installed games are missing from disk");
            s.events.emit(CoreEvent::LibraryChanged);
        }
        Err(e) => tracing::warn!(error = %e, "could not check installs on disk"),
    }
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
    if heartbeat(&s).await {
        flush_intents(&s, &a).await;
    }
    // The library first: a new pairing shows nothing until it is there.
    if let Err(e) = library_sync(&s).await {
        tracing::warn!(error = %e, "start-up library sync failed");
    }
    if let Err(e) = reconcile(&s).await {
        tracing::warn!(error = %e, "start-up reconcile failed");
    }
    if let Err(e) = browse::prefetch_likely(&s, &a) {
        tracing::debug!(error = %e, "artwork prefetch skipped");
    }
    s.mark_started();
}

/// Send favourite changes made while offline.
async fn flush_intents(s: &Shared, a: &Account) {
    match a.library.service().flush_intents().await {
        Ok(0) => {}
        Ok(n) => {
            tracing::info!(sent = n, "queued library changes sent");
            s.events.emit(CoreEvent::LibraryChanged);
        }
        Err(e) => tracing::debug!(error = %format!("{e:#}"), "queued library changes wait"),
    }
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
    let _syncing = s.sync_activity();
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
    if s.is_online() {
        s.set_last_reconcile(Utc::now());
    }
    if !reports.is_empty() {
        s.events.emit(CoreEvent::SyncChanged { game: None });
    }
    Ok(reports)
}

/// The first library sync after pairing (with progress on Home), else a
/// delta refresh (design 02 §2.4).
pub async fn library_sync(s: &Arc<Shared>) -> Result<SyncReport> {
    let a = s.require_account()?;
    let _syncing = s.sync_activity();
    let service = a.library.service();
    let full = service.needs_full_sync().map_err(CoreError::from_anyhow)?;
    if full {
        s.set_library_progress(Some(SyncProgress {
            done: 0,
            total: 0,
            label: "Connecting".into(),
        }));
        s.events.emit(CoreEvent::LibraryChanged);
    }
    let weak = Arc::downgrade(s);
    let last: Mutex<Option<(Instant, String)>> = Mutex::new(None);
    let on_progress = move |p: SyncProgress| {
        let Some(s) = weak.upgrade() else { return };
        let emit = last.lock().is_ok_and(|mut l| {
            let due = l
                .as_ref()
                .is_none_or(|(t, label)| *label != p.label || t.elapsed() >= PROGRESS_EVERY);
            if due {
                *l = Some((Instant::now(), p.label.clone()));
            }
            due
        });
        if full {
            s.set_library_progress(Some(p));
        }
        if emit {
            s.events.emit(CoreEvent::LibraryChanged);
        }
    };
    let result = if full {
        service.full_sync(&on_progress).await
    } else {
        service.refresh(&on_progress).await
    };
    if full {
        s.set_library_progress(None);
    }
    let report = match result {
        Ok(r) => r,
        Err(e) => {
            let e = CoreError::from_anyhow(e);
            if e.is_offline() {
                s.set_online(false);
            }
            if full {
                s.events.emit(CoreEvent::LibraryChanged);
            }
            return Err(e);
        }
    };
    s.set_online(true);
    tracing::info!(?report, "library synced");
    if report.removals_held > 0 {
        // Design 02 §2.4: more than a fifth of the library would vanish at
        // once. Nothing is removed until the user agrees.
        s.events.notice(
            NoticeLevel::Warning,
            format!(
                "{} games are no longer listed by RomM. RommDeck keeps them until you confirm.",
                report.removals_held
            ),
        );
    }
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
    let changed = report.full
        || report.platforms > 0
        || report.games_added > 0
        || report.games_updated > 0
        || report.games_removed > 0;
    if changed {
        s.events.emit(CoreEvent::LibraryChanged);
    }
    Ok(report)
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
            Tick::Refresh => {
                if s.account().is_some()
                    && let Err(e) = library_sync(&s).await
                {
                    tracing::debug!(error = %e, "periodic library refresh failed");
                }
            }
            Tick::Probe => {
                // Reconnect: the server answers again after being offline.
                if let Some(a) = s.account()
                    && !s.is_online()
                    && heartbeat(&s).await
                {
                    tracing::info!("reconnected to the server");
                    flush_intents(&s, &a).await;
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
