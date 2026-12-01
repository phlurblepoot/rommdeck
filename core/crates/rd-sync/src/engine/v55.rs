//! RomM 5.5: channels and snapshots (design 03 §3.13), behind
//! `ServerCapabilities::snapshots`.
//!
//! What works: discovery of the line's channel (`GET /channels` for the
//! game's `rom_file_id`), the §3.10 decision with S = the channel's current
//! snapshot and B = the snapshot this device holds, push with
//! `expected_current_id` and the `400 missing` re-send, `409` branches as
//! stored conflicts, pull with `hold=true`, creating a channel with a
//! client-chosen UUIDv7, the three conflict choices, and pinning a
//! version's snapshot (`SyncEngine::pin`).
//!
//! TODO(5.5), in order of importance:
//! * States: the snapshot's state bank (`states`, `state:<core>:<slot>` parts)
//!   is neither sent nor applied (Milestone 4, with `StatesMode`).
//! * Hardcore lines: `is_hardcore` channels and the separate downgrade prompt;
//!   `approve_hardcore_downgrade` is never sent. A `hardcore_downgrade` 409 is
//!   reported as pending.
//! * Offline chain: only the head is pushed; intermediate offline versions are
//!   not pushed one by one.
//! * Library-refresh discovery in batches of `rom_file_id`s, and the
//!   "Parent snapshot not found" retry without a parent.
//! * The server's identity hash (RTC-insensitive) is not used yet; the
//!   decision compares content hashes.
//! * The 409 branch id is not stored with the conflict.

use rd_model::{ConflictContext, Slot};

use super::{
    CheckMode, Deadline, GameReport, Prepared, Resolution, SyncEngine, SyncStatus, Transfer,
    channel_label, keep_both_name, server_pending,
};
use crate::conflict::{self, PendingConflict, ServerSideInfo};
use crate::decision::{Action, Agreed, DecisionInput, Row, ServerSide, decide};
use crate::error::{Result, SyncError};
use crate::hash;
use crate::ledger::{self, KIND_SAVE, LedgerEntry, ServerKind};
use crate::locator::SaveTarget;
use crate::pending::PendingReason;
use crate::server::{
    Channel, ExpectedCurrent, ManifestSave, PushOutcome, ServerError, Snapshot, SnapshotManifest,
    SnapshotPart,
};
use crate::unit::UnitBytes;
use crate::vault::{self, NewVersion};

fn report(p: &Prepared, transfer: Transfer, status: SyncStatus, row: Option<Row>) -> GameReport {
    GameReport {
        game: p.game,
        disk: Some(p.disk),
        transfer,
        status,
        row,
    }
}

/// The line's channel: the one the ledger tracks, else the one with its label.
fn find_channel(channels: &[Channel], entry: Option<&LedgerEntry>, label: &str) -> Option<Channel> {
    if let Some(id) = entry.and_then(|e| e.server_ref.as_deref())
        && let Some(c) = channels.iter().find(|c| c.id == id)
    {
        return Some(c.clone());
    }
    channels
        .iter()
        .find(|c| c.label == label && !c.is_hardcore)
        .cloned()
}

fn rom_file_id(p: &Prepared) -> Result<i64> {
    p.target
        .rom_file_id
        .ok_or_else(|| SyncError::Invalid("the 5.5 path needs a rom_file_id".into()))
}

async fn discover(
    e: &SyncEngine,
    p: &Prepared,
    deadline: &mut Deadline,
) -> std::result::Result<(Option<Channel>, Option<LedgerEntry>), ServerError> {
    let channels = deadline
        .call(e.server().list_channels(
            vec![p.target.rom_file_id.unwrap_or_default()],
            e.cfg.device_id.clone(),
        ))
        .await?;
    let entry = e
        .with_db(|c| ledger::get(c, &p.line, KIND_SAVE))
        .map_err(|err| ServerError::Protocol(err.to_string()))?;
    let channel = find_channel(&channels, entry.as_ref(), channel_label(&p.line.slot));
    Ok((channel, entry))
}

/// One game on the 5.5 path, lock held.
pub(super) async fn sync(
    e: &SyncEngine,
    p: &Prepared,
    ctx: ConflictContext,
    deadline: &mut Deadline,
    writes_allowed: bool,
) -> Result<GameReport> {
    rom_file_id(p)?;
    let (channel, entry) = match discover(e, p, deadline).await {
        Ok(x) => x,
        Err(err) => return Ok(e.pending_report(p, server_pending(&err))),
    };
    let current = channel.as_ref().and_then(|c| c.current.clone());
    let marker = current
        .as_ref()
        .map(|s| s.id.to_string())
        .unwrap_or_default();
    let server = match &current {
        Some(s) if s.save.is_some() => ServerSide::Present {
            marker: &marker,
            content_hash: s.save.as_ref().map(|x| x.content_hash.as_str()),
        },
        _ => ServerSide::Empty,
    };
    let (played, open) = e.with_db(|c| {
        Ok((
            e.played_here(c, &p.line)?,
            conflict::open_for_line(c, &p.line)?,
        ))
    })?;
    let verdict = decide(&DecisionInput {
        local: p.local.as_deref(),
        ledger: entry.as_ref().map(|l| Agreed {
            local: &l.agreed_local_hash,
            server: l.server_marker().unwrap_or(""),
        }),
        server,
        played_here: played,
        restored: p.restored(),
    });
    tracing::debug!(game = p.game.0, row = ?verdict.row, action = ?verdict.action, "save sync decision (5.5)");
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
            let snap = current.expect("agreement needs a current snapshot");
            let channel_id = channel.as_ref().map(|c| c.id.clone()).unwrap_or_default();
            // Tell the server this device holds the current snapshot.
            if let Err(err) = deadline
                .call(
                    e.server()
                        .get_snapshot(snap.id, e.cfg.device_id.clone(), true),
                )
                .await
            {
                return Ok(e.pending_report(p, server_pending(&err)));
            }
            confirm(e, p, &channel_id, &snap)?;
            e.close_obsolete_conflict(&p.line)?;
            Ok(e.finish(
                report(p, Transfer::Agreed, SyncStatus::Synced, Some(verdict.row)),
                Some(&p.line),
            ))
        }
        Action::Upload => {
            let held = entry
                .as_ref()
                .and_then(|l| l.held_snapshot_id.as_deref())
                .and_then(|s| s.parse::<i64>().ok());
            let expected = match held {
                Some(id) => ExpectedCurrent::Id(id),
                None => ExpectedCurrent::Empty,
            };
            push(e, p, channel, expected, held, ctx, deadline, verdict.row).await
        }
        Action::Download => {
            if !writes_allowed {
                return Ok(e.pending_report(p, PendingReason::Deferred));
            }
            let (Some(channel), Some(snap)) = (channel, current) else {
                return Ok(e.pending_report(
                    p,
                    PendingReason::ServerUnknown("no current snapshot".into()),
                ));
            };
            pull(e, p, &channel, snap.id, deadline, verdict.row).await
        }
        Action::Conflict => {
            let info = current.as_ref().map(server_info).unwrap_or_default();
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

fn server_info(s: &Snapshot) -> ServerSideInfo {
    ServerSideInfo {
        server_ref: Some(s.id.to_string()),
        server_hash: s.save.as_ref().map(|x| x.content_hash.clone()),
        server_device: s.device_name.clone().or_else(|| s.device_id.clone()),
        server_time: Some(s.created_at),
    }
}

/// This device holds `snap` and agrees with it.
fn confirm(e: &SyncEngine, p: &Prepared, channel_id: &str, snap: &Snapshot) -> Result<()> {
    let head = p
        .head
        .as_ref()
        .ok_or_else(|| SyncError::Invalid("agreement without a head".into()))?;
    let now = e.now();
    e.with_db(|c| {
        vault::mark_confirmed(c, head.id, Some(&snap.id.to_string()))?;
        ledger::record_agreement(
            c,
            &p.line,
            KIND_SAVE,
            &LedgerEntry {
                server_kind: ServerKind::Channel,
                server_ref: Some(channel_id.to_owned()),
                agreed_local_hash: head.content_hash.clone(),
                agreed_server_hash: snap.save.as_ref().map(|s| s.content_hash.clone()),
                held_snapshot_id: Some(snap.id.to_string()),
                agreed_at: now,
            },
        )
    })
}

/// Push the head as the channel's next snapshot.
#[allow(clippy::too_many_arguments)]
async fn push(
    e: &SyncEngine,
    p: &Prepared,
    channel: Option<Channel>,
    expected: ExpectedCurrent,
    parent: Option<i64>,
    ctx: ConflictContext,
    deadline: &mut Deadline,
    row: Row,
) -> Result<GameReport> {
    let rom_file_id = rom_file_id(p)?;
    let head = p
        .head
        .clone()
        .ok_or_else(|| SyncError::Invalid("there is no local save to push".into()))?;
    let unit = e.vault.load(&head)?;
    let label = channel_label(&p.line.slot).to_owned();
    let channel_id = match channel {
        Some(c) => c.id,
        None => {
            // A client-chosen UUIDv7, so the id is stable even if the call is retried.
            let id = uuid::Uuid::now_v7().to_string();
            match deadline
                .call(e.server().create_channel(rom_file_id, label.clone(), id))
                .await
            {
                Ok(c) => c.id,
                Err(err) => return Ok(e.pending_report(p, server_pending(&err))),
            }
        }
    };
    let manifest = SnapshotManifest {
        rom_file_id,
        channel_id: Some(channel_id.clone()),
        label: Some(label),
        expected_current_id: expected,
        parent_snapshot_id: parent,
        save: Some(ManifestSave {
            hash: head.content_hash.clone(),
            shape: p.target.layout.shape().as_api_str().to_owned(),
            format: "native".into(),
        }),
        states: Default::default(),
        is_hardcore: false,
        approve_hardcore_downgrade: false,
        emulator: Some(p.line.lineage.emulator.clone()),
        core: None,
    };
    let device = e.cfg.device_id.clone();
    let mut out = deadline
        .call(
            e.server()
                .push_snapshot(device.clone(), manifest.clone(), vec![]),
        )
        .await;
    if let Ok(PushOutcome::Missing(parts)) = &out {
        let mut send = Vec::new();
        for name in parts {
            if name == "save" {
                send.push(SnapshotPart {
                    name: "save".into(),
                    bytes: unit.bytes.clone(),
                });
            } else {
                // TODO(5.5): state and screenshot parts.
                return Ok(e.pending_report(
                    p,
                    PendingReason::ServerUnknown(format!("the server asked for part {name}")),
                ));
            }
        }
        out = deadline
            .call(e.server().push_snapshot(device, manifest, send))
            .await;
    }
    match out {
        Ok(PushOutcome::Created(snap)) | Ok(PushOutcome::Unchanged(snap)) => {
            confirm(e, p, &channel_id, &snap)?;
            Ok(e.finish(
                report(p, Transfer::Uploaded, SyncStatus::Synced, Some(row)),
                Some(&p.line),
            ))
        }
        Ok(PushOutcome::Branched { current, branch }) => {
            // Our push is kept on the server as a branch (30 days) and in the vault.
            tracing::info!(game = p.game.0, branch = branch.id, "push branched");
            let info = current.as_ref().map(server_info).unwrap_or_default();
            e.conflict_report(p, ctx, &info, Some(Row::ServerVerdictConflict))
        }
        Ok(PushOutcome::Missing(parts)) => Ok(e.pending_report(
            p,
            PendingReason::ServerUnknown(format!("the server still lacks {parts:?}")),
        )),
        Ok(PushOutcome::HardcoreDowngrade) => Ok(e.pending_report(
            p,
            // TODO(5.5): the separate hardcore prompt.
            PendingReason::ServerUnknown("the server refused a hardcore downgrade".into()),
        )),
        Err(err) => {
            let reason = match err {
                ServerError::Offline(_) | ServerError::Unauthorized => server_pending(&err),
                other => PendingReason::UploadFailed(other.to_string()),
            };
            Ok(e.pending_report(p, reason))
        }
    }
}

/// Pull a snapshot's save: download, verify, write (backup first), then hold.
async fn pull(
    e: &SyncEngine,
    p: &Prepared,
    channel: &Channel,
    snapshot_id: i64,
    deadline: &mut Deadline,
    row: Row,
) -> Result<GameReport> {
    let device = e.cfg.device_id.clone();
    let snap = match deadline
        .call(e.server().get_snapshot(snapshot_id, device.clone(), false))
        .await
    {
        Ok(s) => s,
        Err(err) => return Ok(e.pending_report(p, server_pending(&err))),
    };
    let Some(save) = snap.save.clone() else {
        // TODO(5.5): a snapshot holding only states.
        return Ok(e.pending_report(
            p,
            PendingReason::ServerUnknown("the snapshot has no save".into()),
        ));
    };
    let mut last_err = String::new();
    for _attempt in 0..2 {
        let bytes = match deadline
            .call(e.server().download_save(save.id, device.clone(), None))
            .await
        {
            Ok(b) => b,
            Err(err) => {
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
        if unit.content_hash != save.content_hash {
            last_err = format!(
                "hash mismatch: expected {}, got {}",
                save.content_hash, unit.content_hash
            );
            continue;
        }
        let version = match e.write_download(p, &unit, &snapshot_id.to_string()) {
            Ok(v) => v,
            Err(SyncError::WriteFailed { reason, .. }) => {
                return Ok(e.pending_report(p, PendingReason::WriteFailed(reason)));
            }
            Err(SyncError::Unreadable(r)) => {
                return Ok(e.pending_report(p, PendingReason::Unreadable(r)));
            }
            Err(other) => return Err(other),
        };
        if let Err(err) = deadline
            .call(e.server().get_snapshot(snapshot_id, device.clone(), true))
            .await
        {
            // Written but not held: the next sync records agreement.
            return Ok(e.finish(
                report(
                    p,
                    Transfer::Downloaded,
                    SyncStatus::Pending(server_pending(&err)),
                    Some(row),
                ),
                Some(&p.line),
            ));
        }
        let held = Prepared {
            head: Some(version),
            ..p.clone()
        };
        confirm(e, &held, &channel.id, &snap)?;
        return Ok(e.finish(
            report(p, Transfer::Downloaded, SyncStatus::Synced, Some(row)),
            Some(&p.line),
        ));
    }
    Ok(e.pending_report(p, PendingReason::DownloadFailed(last_err)))
}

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

/// Take the channel's current snapshot, or follow the line's deletion.
async fn take_theirs(
    e: &SyncEngine,
    p: &Prepared,
    channel: Option<&Channel>,
    deadline: &mut Deadline,
) -> Result<GameReport> {
    match channel.and_then(|c| c.current.as_ref().map(|s| (c, s))) {
        Some((c, s)) if s.save.is_some() => pull(e, p, c, s.id, deadline, Row::BothChanged).await,
        _ => {
            e.follow_deletion(p)?;
            Ok(e.finish(
                report(p, Transfer::FollowedDeletion, SyncStatus::Synced, None),
                Some(&p.line),
            ))
        }
    }
}

/// Resolve a conflict on the 5.5 path (§3.13). Lock held.
pub(super) async fn resolve(
    e: &SyncEngine,
    c: &PendingConflict,
    target: &SaveTarget,
    choice: Resolution,
    deadline: &mut Deadline,
    writes_allowed: bool,
) -> Result<GameReport> {
    let p = e.prepare(c.line.game_id, target, CheckMode::Normal)?;
    let (channel, entry) = match discover(e, &p, deadline).await {
        Ok(x) => x,
        Err(err) => return Ok(e.pending_report(&p, server_pending(&err))),
    };
    let current_id = channel.as_ref().and_then(|c| c.current_snapshot_id);
    match choice {
        Resolution::KeepMine => {
            if p.local.is_none() {
                return Err(SyncError::Invalid("there is no local save to keep".into()));
            }
            // Push on top of the current snapshot; no history is rewritten.
            let expected = current_id
                .map(ExpectedCurrent::Id)
                .unwrap_or(ExpectedCurrent::Empty);
            let r = push(
                e,
                &p,
                channel,
                expected,
                current_id,
                c.context,
                deadline,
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
            let r = take_theirs(e, &p, channel.as_ref(), deadline).await?;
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
            // 1. A new channel "<device> <date>" gets our version.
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
            let held = entry
                .as_ref()
                .and_then(|l| l.held_snapshot_id.as_deref())
                .and_then(|s| s.parse::<i64>().ok());
            let up = push(
                e,
                &copy_p,
                None,
                ExpectedCurrent::Empty,
                held,
                c.context,
                deadline,
                Row::BothChanged,
            )
            .await?;
            if up.transfer != Transfer::Uploaded {
                return Ok(up);
            }
            e.with_db(|db| vault::mark_clean(db, head.id))?;
            // 2. The current snapshot becomes the head here.
            let r = take_theirs(e, &p, channel.as_ref(), deadline).await?;
            if succeeded(&r) && r.transfer != Transfer::None {
                return close(e, c, "keep_both", r);
            }
            Ok(r)
        }
        Resolution::PlayWithoutSync => Ok(GameReport::new(p.game, SyncStatus::Conflict(c.id))),
    }
}
