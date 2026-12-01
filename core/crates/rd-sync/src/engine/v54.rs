//! RomM 5.4: negotiate and slots (design 03 §3.12).
//!
//! * Negotiate is scoped to the game (`rom_ids`) and the line's emulator
//!   (`emulators`), with `restore_unlisted` so a missing local save is offered
//!   back as a download instead of being read as a deletion.
//! * Uploads carry `overwrite=false` (the server's 409 guard); only "Keep mine"
//!   sends `overwrite=true`. A 409 is a conflict.
//! * Downloads are non-optimistic: written, re-hashed, then acknowledged with
//!   `POST /saves/{id}/downloaded`; only then does the ledger move.

use std::collections::BTreeMap;

use rd_model::{ConflictContext, GameId, Slot};

use super::{
    CheckMode, Deadline, GameReport, Prepared, Resolution, SyncEngine, SyncStatus, Tally, Transfer,
    keep_both_name, server_pending,
};
use crate::conflict::{self, PendingConflict, ServerSideInfo};
use crate::decision::{Action, Agreed, DecisionInput, Row, ServerSide, cross_check, decide};
use crate::error::{Result, SyncError};
use crate::hash;
use crate::ledger::{self, KIND_SAVE, LedgerEntry, ServerKind};
use crate::locator::{Located, SaveTarget};
use crate::pending::PendingReason;
use crate::play;
use crate::server::{
    ClientSave, CompleteSession, NegotiateRequest, ServerError, ServerSave, SyncOperation,
    UploadSave,
};
use crate::unit::UnitBytes;
use crate::vault::{self, LineKey, NewVersion};

/// The operation for `line` among negotiate's answers.
fn pick_op<'a>(ops: &'a [SyncOperation], line: &LineKey) -> Option<&'a SyncOperation> {
    ops.iter().find(|o| {
        o.rom_id == line.game_id
            && o.slot.as_deref() == Some(line.slot.as_str())
            && o.emulator
                .as_deref()
                .is_none_or(|e| e == line.lineage.emulator)
    })
}

/// What this device reports holding: its head, when there is a local save.
fn client_save(p: &Prepared) -> Option<ClientSave> {
    p.local.as_ref()?;
    let head = p.head.as_ref()?;
    Some(ClientSave {
        rom_id: p.game,
        file_name: p.target.upload_name.clone(),
        slot: p.line.slot.clone(),
        emulator: p.line.lineage.emulator.clone(),
        content_hash: head.content_hash.clone(),
        updated_at: head.created_at,
        file_size_bytes: head.size,
    })
}

fn negotiate_request(e: &SyncEngine, items: &[&Prepared], emulator: &str) -> NegotiateRequest {
    NegotiateRequest {
        device_id: e.cfg.device_id.clone(),
        saves: items.iter().filter_map(|p| client_save(p)).collect(),
        rom_ids: Some(items.iter().map(|p| p.game).collect()),
        emulators: Some(vec![emulator.to_owned()]),
        restore_unlisted: true,
    }
}

fn report(p: &Prepared, transfer: Transfer, status: SyncStatus, row: Option<Row>) -> GameReport {
    GameReport {
        game: p.game,
        disk: Some(p.disk),
        transfer,
        status,
        row,
    }
}

/// Pre-launch and session end: one game, lock held.
pub(super) async fn sync_one(
    e: &SyncEngine,
    p: &Prepared,
    ctx: ConflictContext,
    deadline: &mut Deadline,
    writes_allowed: bool,
) -> Result<GameReport> {
    let req = negotiate_request(e, &[p], &p.line.lineage.emulator);
    let resp = match deadline.call(e.server().negotiate(req)).await {
        Ok(r) => r,
        Err(err) => return Ok(e.pending_report(p, server_pending(&err))),
    };
    let mut tally = Tally::default();
    let op = pick_op(&resp.operations, &p.line).cloned();
    let result = act(
        e,
        p,
        op.as_ref(),
        Some(resp.session_id),
        ctx,
        deadline,
        writes_allowed,
        &mut tally,
    )
    .await;
    complete(e, resp.session_id, tally, Some(p.game), deadline).await;
    result
}

/// Close the sync session, carrying this game's pending play sessions.
async fn complete(
    e: &SyncEngine,
    session_id: i64,
    tally: Tally,
    game: Option<GameId>,
    deadline: &mut Deadline,
) {
    let rows = match game {
        Some(g) => e
            .with_db(|c| play::outbox(c, e.cfg.server_id, Some(g), play::BATCH))
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let body = CompleteSession {
        operations_completed: tally.completed,
        operations_failed: tally.failed,
        play_sessions: rows.iter().filter_map(play::entry).collect(),
    };
    match deadline
        .call(e.server().complete_session(session_id, body))
        .await
    {
        Ok(Some(ingest)) => {
            if let Err(err) = e.mark_ingested(&rows, &ingest) {
                tracing::warn!(error = %err, "could not mark play sessions uploaded");
            }
        }
        Ok(None) => {}
        // The server fails sessions nobody completes after 24 hours.
        Err(err) => tracing::debug!(error = %err, session_id, "sync session not completed"),
    }
}

/// Decide and act on one line, given negotiate's operation for it.
#[allow(clippy::too_many_arguments)]
async fn act(
    e: &SyncEngine,
    p: &Prepared,
    op: Option<&SyncOperation>,
    session_id: Option<i64>,
    ctx: ConflictContext,
    deadline: &mut Deadline,
    writes_allowed: bool,
    tally: &mut Tally,
) -> Result<GameReport> {
    let save_id = op.and_then(|o| o.save_id);
    let server_hash = op.and_then(|o| o.server_content_hash.clone());
    // B is in server-hash space; a server that did not hash the save gets a
    // marker that never equals an agreed hash (so it reads as changed).
    let marker = match (&server_hash, save_id) {
        (Some(h), _) => h.clone(),
        (None, Some(id)) => format!("save:{id}"),
        (None, None) => String::new(),
    };
    let server = if save_id.is_some() {
        ServerSide::Present {
            marker: &marker,
            content_hash: server_hash.as_deref(),
        }
    } else {
        ServerSide::Empty
    };
    let (entry, played, open) = e.with_db(|c| {
        Ok((
            ledger::get(c, &p.line, KIND_SAVE)?,
            e.played_here(c, &p.line)?,
            conflict::open_for_line(c, &p.line)?,
        ))
    })?;
    let input = DecisionInput {
        local: p.local.as_deref(),
        ledger: entry.as_ref().map(|l| Agreed {
            local: &l.agreed_local_hash,
            server: l.server_marker().unwrap_or(""),
        }),
        server,
        played_here: played,
        restored: p.restored(),
    };
    let mut verdict = decide(&input);
    if let Some(o) = op {
        verdict = cross_check(verdict, o.action.into());
    }
    tracing::debug!(game = p.game.0, row = ?verdict.row, action = ?verdict.action, "save sync decision");
    // A conflict waiting for the user blocks automatic transfers on its line.
    if let Some(open) = &open
        && !matches!(
            verdict.action,
            Action::Conflict | Action::Nothing | Action::RecordAgreement
        )
    {
        return Ok(e.finish(
            report(
                p,
                Transfer::None,
                SyncStatus::Conflict(open.id),
                Some(verdict.row),
            ),
            Some(&p.line),
        ));
    }
    match verdict.action {
        Action::Nothing => {
            e.close_obsolete_conflict(&p.line)?;
            Ok(e.finish(
                report(p, Transfer::None, SyncStatus::Synced, Some(verdict.row)),
                Some(&p.line),
            ))
        }
        Action::RecordAgreement => {
            record_agreement(e, p, save_id, server_hash.as_deref())?;
            e.close_obsolete_conflict(&p.line)?;
            Ok(e.finish(
                report(p, Transfer::Agreed, SyncStatus::Synced, Some(verdict.row)),
                Some(&p.line),
            ))
        }
        Action::Upload => upload(e, p, false, session_id, ctx, deadline, tally, verdict.row).await,
        Action::Download => {
            if !writes_allowed {
                return Ok(e.pending_report(p, PendingReason::Deferred));
            }
            let Some(id) = save_id else {
                return Ok(e.pending_report(
                    p,
                    PendingReason::ServerUnknown("download without a save id".into()),
                ));
            };
            download(
                e,
                p,
                id,
                server_hash.as_deref(),
                session_id,
                deadline,
                tally,
                verdict.row,
            )
            .await
        }
        Action::Conflict => {
            let info = server_info(e, p, op, deadline).await;
            e.conflict_report(p, ctx, &info, Some(verdict.row))
        }
        Action::FollowDeletion => {
            if !writes_allowed {
                return Ok(e.pending_report(p, PendingReason::Deferred));
            }
            e.follow_deletion(p)?;
            Ok(e.finish(
                report(
                    p,
                    Transfer::FollowedDeletion,
                    SyncStatus::Synced,
                    Some(verdict.row),
                ),
                Some(&p.line),
            ))
        }
    }
}

/// Both sides hold the head's bytes: confirm it and move the ledger.
fn record_agreement(
    e: &SyncEngine,
    p: &Prepared,
    save_id: Option<i64>,
    server_hash: Option<&str>,
) -> Result<()> {
    let head = p
        .head
        .as_ref()
        .ok_or_else(|| SyncError::Invalid("agreement without a head".into()))?;
    let now = e.now();
    e.with_db(|c| {
        let server_ref = save_id.map(|i| i.to_string());
        vault::mark_confirmed(c, head.id, server_ref.as_deref())?;
        ledger::record_agreement(
            c,
            &p.line,
            KIND_SAVE,
            &LedgerEntry {
                server_kind: ServerKind::Slot,
                server_ref,
                agreed_local_hash: head.content_hash.clone(),
                agreed_server_hash: Some(server_hash.unwrap_or(&head.content_hash).to_owned()),
                held_snapshot_id: None,
                agreed_at: now,
            },
        )
    })
}

/// Upload the head. `overwrite` only for "Keep mine".
#[allow(clippy::too_many_arguments)]
async fn upload(
    e: &SyncEngine,
    p: &Prepared,
    overwrite: bool,
    session_id: Option<i64>,
    ctx: ConflictContext,
    deadline: &mut Deadline,
    tally: &mut Tally,
    row: Row,
) -> Result<GameReport> {
    let head = p
        .head
        .clone()
        .ok_or_else(|| SyncError::Invalid("there is no local save to upload".into()))?;
    let unit = e.vault.load(&head)?;
    let req = UploadSave {
        rom_id: p.game,
        slot: p.line.slot.clone(),
        emulator: p.line.lineage.emulator.clone(),
        file_name: p.target.upload_name.clone(),
        device_id: e.cfg.device_id.clone(),
        content_hash: head.content_hash.clone(),
        overwrite,
        autocleanup_limit: (p.line.slot == Slot::AUTOSAVE).then_some(e.cfg.server_history_limit),
        session_id,
        bytes: unit.bytes,
    };
    match deadline.call(e.server().upload_save(req)).await {
        Ok(saved) => {
            tally.completed += 1;
            confirm_upload(e, &p.line, head.id, &head.content_hash, &saved)?;
            Ok(e.finish(
                report(p, Transfer::Uploaded, SyncStatus::Synced, Some(row)),
                Some(&p.line),
            ))
        }
        Err(ServerError::Conflict(msg)) => {
            // The slot moved since this device's baseline.
            tally.failed += 1;
            tracing::info!(game = p.game.0, %msg, "upload refused with 409");
            let info = server_info_from_listing(e, p, deadline).await;
            e.conflict_report(p, ctx, &info, Some(Row::ServerVerdictConflict))
        }
        Err(err) => {
            tally.failed += 1;
            let reason = match err {
                ServerError::Offline(_) | ServerError::Unauthorized => server_pending(&err),
                other => PendingReason::UploadFailed(other.to_string()),
            };
            Ok(e.pending_report(p, reason))
        }
    }
}

fn confirm_upload(
    e: &SyncEngine,
    line: &LineKey,
    version: rd_model::SaveVersionId,
    local_hash: &str,
    saved: &ServerSave,
) -> Result<()> {
    let now = e.now();
    e.with_db(|c| {
        let server_ref = saved.id.to_string();
        vault::mark_confirmed(c, version, Some(&server_ref))?;
        ledger::record_agreement(
            c,
            line,
            KIND_SAVE,
            &LedgerEntry {
                server_kind: ServerKind::Slot,
                server_ref: Some(server_ref),
                agreed_local_hash: local_hash.to_owned(),
                agreed_server_hash: Some(
                    saved
                        .content_hash
                        .clone()
                        .unwrap_or_else(|| local_hash.to_owned()),
                ),
                held_snapshot_id: None,
                agreed_at: now,
            },
        )
    })
}

/// Download, verify, write (backup first), acknowledge, then move the ledger.
/// A hash mismatch is discarded and retried once (§3.18).
#[allow(clippy::too_many_arguments)]
async fn download(
    e: &SyncEngine,
    p: &Prepared,
    save_id: i64,
    expected: Option<&str>,
    session_id: Option<i64>,
    deadline: &mut Deadline,
    tally: &mut Tally,
    row: Row,
) -> Result<GameReport> {
    let mut last_err = String::new();
    for _attempt in 0..2 {
        let bytes = match deadline
            .call(
                e.server()
                    .download_save(save_id, e.cfg.device_id.clone(), session_id),
            )
            .await
        {
            Ok(b) => b,
            Err(err) => {
                // Interrupted: nothing was written.
                tally.failed += 1;
                let reason = match err {
                    ServerError::Offline(_) | ServerError::Unauthorized => server_pending(&err),
                    other => PendingReason::DownloadFailed(other.to_string()),
                };
                return Ok(e.pending_report(p, reason));
            }
        };
        let unit = UnitBytes {
            content_hash: hash::content_hash(&bytes),
            bytes,
        };
        if let Some(exp) = expected
            && unit.content_hash != exp
        {
            last_err = format!("hash mismatch: expected {exp}, got {}", unit.content_hash);
            tracing::warn!(game = p.game.0, %last_err, "discarding a download");
            continue;
        }
        let version = match e.write_download(p, &unit, &save_id.to_string()) {
            Ok(v) => v,
            Err(SyncError::WriteFailed { reason, .. }) => {
                tally.failed += 1;
                return Ok(e.pending_report(p, PendingReason::WriteFailed(reason)));
            }
            Err(SyncError::Unreadable(r)) => {
                tally.failed += 1;
                return Ok(e.pending_report(p, PendingReason::Unreadable(r)));
            }
            Err(other) => return Err(other),
        };
        let ack = deadline
            .call(e.server().ack_download(
                save_id,
                e.cfg.device_id.clone(),
                version.content_hash.clone(),
            ))
            .await;
        return match ack {
            Ok(()) => {
                tally.completed += 1;
                let now = e.now();
                e.with_db(|c| {
                    ledger::record_agreement(
                        c,
                        &p.line,
                        KIND_SAVE,
                        &LedgerEntry {
                            server_kind: ServerKind::Slot,
                            server_ref: Some(save_id.to_string()),
                            agreed_local_hash: version.content_hash.clone(),
                            agreed_server_hash: Some(
                                expected.unwrap_or(&version.content_hash).to_owned(),
                            ),
                            held_snapshot_id: None,
                            agreed_at: now,
                        },
                    )
                })?;
                Ok(e.finish(
                    report(p, Transfer::Downloaded, SyncStatus::Synced, Some(row)),
                    Some(&p.line),
                ))
            }
            Err(err) => {
                // Written but not acknowledged: the ledger stays where it was.
                // The next sync finds the same bytes on both sides and records
                // agreement then.
                tally.failed += 1;
                Ok(e.finish(
                    report(
                        p,
                        Transfer::Downloaded,
                        SyncStatus::Pending(server_pending(&err)),
                        Some(row),
                    ),
                    Some(&p.line),
                ))
            }
        };
    }
    tally.failed += 1;
    Ok(e.pending_report(p, PendingReason::DownloadFailed(last_err)))
}

fn device_label(save: &ServerSave) -> Option<String> {
    let origin = save.origin_device_id.as_ref()?;
    Some(
        save.device_syncs
            .iter()
            .find(|d| &d.device_id == origin)
            .and_then(|d| d.device_name.clone())
            .unwrap_or_else(|| origin.clone()),
    )
}

/// The server side of a conflict from negotiate's operation, plus the device
/// that wrote it (best effort).
async fn server_info(
    e: &SyncEngine,
    p: &Prepared,
    op: Option<&SyncOperation>,
    deadline: &mut Deadline,
) -> ServerSideInfo {
    let mut info = ServerSideInfo {
        server_ref: op.and_then(|o| o.save_id).map(|i| i.to_string()),
        server_hash: op.and_then(|o| o.server_content_hash.clone()),
        server_device: None,
        server_time: op.and_then(|o| o.server_updated_at),
    };
    if let Some(id) = op.and_then(|o| o.save_id)
        && let Ok(saves) = deadline
            .call(e.server().list_saves(p.game, e.cfg.device_id.clone()))
            .await
    {
        info.server_device = saves.iter().find(|s| s.id == id).and_then(device_label);
    }
    info
}

/// After a 409 the slot's newest save is the server side.
async fn server_info_from_listing(
    e: &SyncEngine,
    p: &Prepared,
    deadline: &mut Deadline,
) -> ServerSideInfo {
    let Ok(saves) = deadline
        .call(e.server().list_saves(p.game, e.cfg.device_id.clone()))
        .await
    else {
        return ServerSideInfo::default();
    };
    let newest = saves
        .iter()
        .filter(|s| s.slot.as_deref() == Some(p.line.slot.as_str()))
        .max_by_key(|s| (s.updated_at, s.id));
    match newest {
        Some(s) => ServerSideInfo {
            server_ref: Some(s.id.to_string()),
            server_hash: s.content_hash.clone(),
            server_device: device_label(s),
            server_time: Some(s.updated_at),
        },
        None => ServerSideInfo::default(),
    }
}

/// Background reconcile: inventory each game under its lock, negotiate in
/// batches per emulator, then act on each game under its lock after checking
/// that nothing changed since the inventory.
pub(super) async fn reconcile(e: &SyncEngine, games: &[GameId]) -> Vec<GameReport> {
    let mut reports: Vec<GameReport> = Vec::new();
    let mut inventory: Vec<Prepared> = Vec::new();
    for &game in games {
        match e.is_busy_running(game) {
            Ok(true) => {
                reports.push(e.finish(
                    GameReport::new(game, SyncStatus::Pending(PendingReason::Deferred)),
                    None,
                ));
                continue;
            }
            Ok(false) => {}
            Err(err) => {
                reports.push(e.local_error_report(game, &err));
                continue;
            }
        }
        let _guard = e.lock_game(game).await;
        match e.locate(game, None) {
            Located::Unsupported => {
                reports.push(e.finish(GameReport::new(game, SyncStatus::NotSynced), None))
            }
            Located::Unreadable { reason } => reports.push(e.finish(
                GameReport::new(game, SyncStatus::Pending(PendingReason::Unreadable(reason))),
                None,
            )),
            Located::Found(target) => match e.prepare(game, &target, CheckMode::Normal) {
                Ok(p) if e.uses_snapshots(&target) => {
                    let mut deadline = Deadline::unlimited();
                    let r =
                        super::v55::sync(e, &p, ConflictContext::Background, &mut deadline, true)
                            .await;
                    reports.push(r.unwrap_or_else(|err| e.local_error_report(game, &err)));
                }
                Ok(p) => inventory.push(p),
                Err(err) => reports.push(e.local_error_report(game, &err)),
            },
        }
    }
    let mut groups: BTreeMap<String, Vec<Prepared>> = BTreeMap::new();
    for p in inventory {
        groups
            .entry(p.line.lineage.emulator.clone())
            .or_default()
            .push(p);
    }
    for (emulator, items) in groups {
        for chunk in items.chunks(e.cfg.negotiate_batch.max(1)) {
            let refs: Vec<&Prepared> = chunk.iter().collect();
            let mut deadline = Deadline::unlimited();
            let resp = match deadline
                .call(e.server().negotiate(negotiate_request(e, &refs, &emulator)))
                .await
            {
                Ok(r) => r,
                Err(err) => {
                    for p in chunk {
                        reports.push(e.pending_report(p, server_pending(&err)));
                    }
                    continue;
                }
            };
            let mut tally = Tally::default();
            for p0 in chunk {
                let _guard = e.lock_game(p0.game).await;
                if matches!(e.is_busy_running(p0.game), Ok(true)) {
                    reports.push(e.pending_report(p0, PendingReason::Deferred));
                    continue;
                }
                // Act only on what was inventoried.
                let mut p = match e.prepare(p0.game, &p0.target, CheckMode::Normal) {
                    Ok(p) => p,
                    Err(err) => {
                        reports.push(e.local_error_report(p0.game, &err));
                        continue;
                    }
                };
                if p.local != p0.local {
                    reports.push(e.pending_report(&p, PendingReason::Busy));
                    continue;
                }
                p.disk = p0.disk;
                let op = pick_op(&resp.operations, &p.line);
                let r = act(
                    e,
                    &p,
                    op,
                    Some(resp.session_id),
                    ConflictContext::Background,
                    &mut deadline,
                    true,
                    &mut tally,
                )
                .await;
                reports.push(r.unwrap_or_else(|err| e.local_error_report(p0.game, &err)));
            }
            complete(e, resp.session_id, tally, None, &mut deadline).await;
        }
    }
    let order = |g: GameId| games.iter().position(|x| *x == g).unwrap_or(usize::MAX);
    reports.sort_by_key(|r| order(r.game));
    reports
}

/// Take the server's current save for the line (it may have moved since the
/// conflict was found), or follow its deletion.
async fn take_theirs(e: &SyncEngine, p: &Prepared, deadline: &mut Deadline) -> Result<GameReport> {
    let req = negotiate_request(e, &[p], &p.line.lineage.emulator);
    let resp = match deadline.call(e.server().negotiate(req)).await {
        Ok(r) => r,
        Err(err) => return Ok(e.pending_report(p, server_pending(&err))),
    };
    let mut tally = Tally::default();
    let op = pick_op(&resp.operations, &p.line).cloned();
    let result = match op.as_ref().and_then(|o| o.save_id) {
        Some(id) => {
            let expected = op.as_ref().and_then(|o| o.server_content_hash.clone());
            if expected.is_some() && expected == p.local {
                // Same bytes already here: record agreement, move nothing.
                record_agreement(e, p, Some(id), expected.as_deref())?;
                Ok(e.finish(
                    report(p, Transfer::Agreed, SyncStatus::Synced, None),
                    Some(&p.line),
                ))
            } else {
                download(
                    e,
                    p,
                    id,
                    expected.as_deref(),
                    Some(resp.session_id),
                    deadline,
                    &mut tally,
                    Row::BothChanged,
                )
                .await
            }
        }
        None => {
            e.follow_deletion(p)?;
            Ok(e.finish(
                report(p, Transfer::FollowedDeletion, SyncStatus::Synced, None),
                Some(&p.line),
            ))
        }
    };
    complete(e, resp.session_id, tally, None, deadline).await;
    result
}

/// Mark the conflict resolved and report the game afresh.
fn close(e: &SyncEngine, c: &PendingConflict, how: &str, mut r: GameReport) -> Result<GameReport> {
    let now = e.now();
    e.with_db(|db| conflict::resolve(db, c.id, how, now))?;
    if r.status == SyncStatus::Conflict(c.id) {
        r.status = SyncStatus::Synced;
    }
    Ok(e.finish(r, Some(&c.line)))
}

fn succeeded(r: &GameReport) -> bool {
    matches!(r.status, SyncStatus::Synced | SyncStatus::Conflict(_))
}

/// Resolve a conflict on the 5.4 path (§3.11–3.12). Lock held.
pub(super) async fn resolve(
    e: &SyncEngine,
    c: &PendingConflict,
    target: &SaveTarget,
    choice: Resolution,
    deadline: &mut Deadline,
    writes_allowed: bool,
) -> Result<GameReport> {
    // Pick up anything played meanwhile ("Play without syncing").
    let p = e.prepare(c.line.game_id, target, CheckMode::Normal)?;
    let mut tally = Tally::default();
    match choice {
        Resolution::KeepMine => {
            if p.head.is_none() || p.local.is_none() {
                return Err(SyncError::Invalid("there is no local save to keep".into()));
            }
            let r = upload(
                e,
                &p,
                true,
                None,
                c.context,
                deadline,
                &mut tally,
                Row::BothChanged,
            )
            .await?;
            if r.transfer == Transfer::Uploaded {
                return close(e, c, "keep_mine", r);
            }
            Ok(r)
        }
        Resolution::UseTheirs => {
            if !writes_allowed {
                return Ok(e.pending_report(&p, PendingReason::Deferred));
            }
            let r = take_theirs(e, &p, deadline).await?;
            if succeeded(&r) && r.transfer != Transfer::None {
                return close(e, c, "use_theirs", r);
            }
            Ok(r)
        }
        Resolution::KeepBoth => {
            if !writes_allowed {
                return Ok(e.pending_report(&p, PendingReason::Deferred));
            }
            let head = p
                .head
                .clone()
                .filter(|_| p.local.is_some())
                .ok_or_else(|| SyncError::Invalid("there is no local save to keep".into()))?;
            // 1. Our version becomes a new playthrough, uploaded under its own slot.
            let name = keep_both_name(&e.cfg.device_name, c.detected_at);
            let new_line = p.line.with_slot(name.clone());
            let unit = e.vault.load(&head)?;
            let now = e.now();
            let copy =
                e.with_db(
                    |db| match vault::find_by_hash(db, &new_line, &head.content_hash)? {
                        Some(v) => vault::set_head(db, v.id),
                        None => e.vault.insert(
                            db,
                            &new_line,
                            &unit,
                            &NewVersion {
                                source: head.source,
                                created_at: now,
                                origin_device: head.origin_device.clone(),
                                session_id: head.session_id,
                                dirty: true,
                                parent_id: None,
                                server_ref: None,
                                note: Some(format!("kept from conflict {}", c.id)),
                                head: true,
                            },
                        ),
                    },
                )?;
            let mut copy_target = p.target.clone();
            copy_target.slot = Slot(name);
            let copy_p = Prepared {
                game: p.game,
                target: copy_target,
                line: new_line,
                disk: p.disk,
                local: Some(copy.content_hash.clone()),
                head: Some(copy),
            };
            let up = upload(
                e,
                &copy_p,
                false,
                None,
                c.context,
                deadline,
                &mut tally,
                Row::BothChanged,
            )
            .await?;
            if up.transfer != Transfer::Uploaded {
                return Ok(up);
            }
            // Its bytes are on the server now, in the new slot.
            e.with_db(|db| vault::mark_clean(db, head.id))?;
            // 2. The server's version becomes the head here.
            let r = take_theirs(e, &p, deadline).await?;
            if succeeded(&r) && r.transfer != Transfer::None {
                return close(e, c, "keep_both", r);
            }
            Ok(r)
        }
        Resolution::PlayWithoutSync => Ok(GameReport::new(p.game, SyncStatus::Conflict(c.id))),
    }
}
