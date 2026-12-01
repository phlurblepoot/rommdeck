//! Two simulated devices sharing one in-memory RomM 5.4 (design 03).

mod common;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use common::{Device, GAME, Options, SERVER, World};
use rd_model::{ConflictContext, GameId, Lineage, Slot};
use rd_sync::decision::Row;
use rd_sync::fake::{DownloadFault, FakeOp};
use rd_sync::hash;
use rd_sync::history::{RestoreBlock, RestoreDecision};
use rd_sync::pending::PendingReason;
use rd_sync::server::ServerError;
use rd_sync::unit::UnitLayout;
use rd_sync::writer::{FsOps, RealFs, SaveWriter};
use rd_sync::{
    Budget, DiskOutcome, Located, PreLaunch, Resolution, RestoreOutcome, SaveTarget, SyncStatus,
    Transfer,
};

const V1: &[u8] = b"v1: the first save, made on the handheld";
const A2: &[u8] = b"A2: progress made on the handheld while offline";
const B2: &[u8] = b"B2: progress made on the desktop while offline";

fn server_head_bytes(w: &World) -> Vec<u8> {
    let head = w
        .server
        .slot_head(GAME, "autosave")
        .expect("server has a save");
    head.bytes
}

#[tokio::test]
async fn first_sync_uploads() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let r = a.play(V1).await;
    assert_eq!(r.transfer, Transfer::Uploaded);
    assert_eq!(r.status, SyncStatus::Synced);
    assert_eq!(r.disk, Some(DiskOutcome::Cached));
    assert_eq!(r.row, Some(Row::FirstSyncServerEmpty));
    assert_eq!(server_head_bytes(&w), V1);
    // The version is clean and the ledger agrees with the server.
    let head = a.head().unwrap();
    assert!(!head.dirty);
    let entry = a.ledger().unwrap();
    assert_eq!(entry.agreed_local_hash, hash::md5_hex(V1));
    assert_eq!(
        entry.agreed_server_hash.as_deref(),
        Some(hash::md5_hex(V1).as_str())
    );
    // The play session went up with the sync-session completion, in whole seconds.
    let sessions = w.server.play_sessions();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].entry.rom_id, GAME);
    assert_eq!(sessions[0].entry.duration_ms, 30 * 60 * 1000);
    assert_eq!(sessions[0].entry.start_time.timestamp_subsec_nanos(), 0);
    assert!(w.server.sync_sessions().iter().all(|(_, s)| s.completed));
    // Nothing left to do.
    assert!(a.engine.games_needing_sync().unwrap().is_empty());
}

#[tokio::test]
async fn second_device_pulls_before_launch() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    let r = b.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert_eq!(r.row, Some(Row::NoLocal));
    assert_eq!(b.read_save().unwrap(), V1);
    // The download was acknowledged: B's server baseline and ledger moved.
    let save = w.server.slot_head(GAME, "autosave").unwrap();
    let baseline = w.server.baseline("dev-b", save.id).unwrap();
    assert_eq!(
        baseline.last_sync_hash.as_deref(),
        Some(save.content_hash.as_str())
    );
    assert_eq!(b.ledger().unwrap().agreed_local_hash, save.content_hash);
    assert!(!b.head().unwrap().dirty);
    // A second launch has nothing to do.
    b.engine.launch_aborted(GAME);
    let r = b.launch_ok().await;
    assert_eq!((r.transfer, r.status), (Transfer::None, SyncStatus::Synced));
    assert_eq!(r.row, Some(Row::InSync));
}

/// A uploads V1, B pulls it, then both play offline. A comes back first.
async fn both_play_offline(w: &World) -> (Device, Device, i64) {
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    b.launch_ok().await;
    w.server.set_offline(true);
    let ra = a.play(A2).await;
    assert_eq!(ra.status, SyncStatus::Pending(PendingReason::Offline));
    let rb = b.play(B2).await;
    assert_eq!(rb.status, SyncStatus::Pending(PendingReason::Offline));
    // Both versions are durable and dirty in each vault.
    assert!(a.head().unwrap().dirty && b.head().unwrap().dirty);
    assert_eq!(a.engine.games_needing_sync().unwrap(), vec![GAME]);
    w.server.set_offline(false);
    // A reconnects first: its upload lands (its baseline is current).
    let ra = a.engine.reconcile(&[GAME]).await;
    assert_eq!(ra[0].transfer, Transfer::Uploaded, "{ra:?}");
    assert_eq!(server_head_bytes(w), A2);
    // B reconnects: both sides changed since they agreed on V1.
    let rb = b.engine.reconcile(&[GAME]).await;
    let SyncStatus::Conflict(id) = rb[0].status else {
        panic!("expected a conflict, got {rb:?}")
    };
    assert_eq!(rb[0].row, Some(Row::BothChanged));
    // Stored, never resolved automatically; B's disk is untouched.
    let open = b.engine.pending_conflicts(Some(GAME)).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].context, ConflictContext::Background);
    assert_eq!(
        open[0].server_hash.as_deref(),
        Some(hash::md5_hex(A2).as_str())
    );
    assert_eq!(open[0].server_device.as_deref(), Some("Handheld"));
    assert_eq!(b.read_save().unwrap(), B2);
    // Reconciling again changes nothing.
    let again = b.engine.reconcile(&[GAME]).await;
    assert_eq!(again[0].status, SyncStatus::Conflict(id));
    assert_eq!(b.read_save().unwrap(), B2);
    (a, b, id)
}

fn nothing_lost(a: &Device, b: &Device) {
    assert!(
        a.vault_has(V1) && a.vault_has(A2),
        "A's vault lost a version"
    );
    assert!(
        b.vault_has(V1) && b.vault_has(B2),
        "B's vault lost a version"
    );
}

#[tokio::test]
async fn conflict_keep_mine() {
    let w = World::v54();
    let (a, b, id) = both_play_offline(&w).await;
    let r = b
        .engine
        .resolve_conflict(id, Resolution::KeepMine)
        .await
        .unwrap();
    assert_eq!(
        (r.transfer, r.status.clone()),
        (Transfer::Uploaded, SyncStatus::Synced),
        "{r:?}"
    );
    assert_eq!(server_head_bytes(&w), B2);
    // A's version stays in the server history.
    let history: Vec<Vec<u8>> = w
        .server
        .slot_versions(GAME, "autosave")
        .into_iter()
        .map(|s| s.bytes)
        .collect();
    assert!(history.contains(&A2.to_vec()));
    assert!(b.engine.pending_conflicts(None).unwrap().is_empty());
    assert!(b.engine.games_needing_sync().unwrap().is_empty());
    // A follows: its clean copy is replaced by B's, and A2 stays in A's vault.
    let ra = a.launch_ok().await;
    assert_eq!(ra.transfer, Transfer::Downloaded);
    assert_eq!(a.read_save().unwrap(), B2);
    nothing_lost(&a, &b);
}

#[tokio::test]
async fn conflict_use_theirs() {
    let w = World::v54();
    let (a, b, id) = both_play_offline(&w).await;
    let r = b
        .engine
        .resolve_conflict(id, Resolution::UseTheirs)
        .await
        .unwrap();
    assert_eq!(
        (r.transfer, r.status.clone()),
        (Transfer::Downloaded, SyncStatus::Synced),
        "{r:?}"
    );
    assert_eq!(b.read_save().unwrap(), A2);
    assert_eq!(server_head_bytes(&w), A2);
    // B's own version stays in the vault, still marked as never uploaded.
    let b2 = b
        .vault_versions()
        .into_iter()
        .find(|v| v.content_hash == hash::md5_hex(B2))
        .unwrap();
    assert!(b2.dirty && !b2.is_head);
    let c = b.engine.pending_conflicts(None).unwrap();
    assert!(c.is_empty());
    // Both agree now.
    let rb = b.launch_ok().await;
    assert_eq!(
        (rb.transfer, rb.status),
        (Transfer::None, SyncStatus::Synced)
    );
    nothing_lost(&a, &b);
}

#[tokio::test]
async fn conflict_keep_both() {
    let w = World::v54();
    let (a, b, id) = both_play_offline(&w).await;
    let detected = b.engine.pending_conflicts(None).unwrap()[0].detected_at;
    let r = b
        .engine
        .resolve_conflict(id, Resolution::KeepBoth)
        .await
        .unwrap();
    assert_eq!(
        (r.transfer, r.status.clone()),
        (Transfer::Downloaded, SyncStatus::Synced),
        "{r:?}"
    );
    // The server's version is the head here...
    assert_eq!(b.read_save().unwrap(), A2);
    assert_eq!(server_head_bytes(&w), A2);
    // ...and ours became a playthrough of its own, on the server too.
    let slot = format!("From Desktop, {}", detected.format("%Y-%m-%d %H:%M"));
    let kept = w
        .server
        .slot_head(GAME, &slot)
        .expect("the kept playthrough is on the server");
    assert_eq!(kept.bytes, B2);
    let line = b.line().with_slot(slot.clone());
    let copy = rd_sync::vault::head(&b.db.lock().unwrap(), &line)
        .unwrap()
        .unwrap();
    assert_eq!(copy.content_hash, hash::md5_hex(B2));
    assert!(!copy.dirty, "the copy reached the server");
    assert!(b.engine.pending_conflicts(None).unwrap().is_empty());
    nothing_lost(&a, &b);
    // A's next launch is unaffected by the new playthrough.
    let ra = a.launch_ok().await;
    assert_eq!(
        (ra.transfer, ra.status),
        (Transfer::None, SyncStatus::Synced)
    );
}

#[tokio::test]
async fn conflict_before_launch_is_asked_with_play_without_syncing() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    b.launch_ok().await;
    w.server.set_offline(true);
    a.play(A2).await;
    b.play(B2).await;
    w.server.set_offline(false);
    a.engine.reconcile(&[GAME]).await;
    let PreLaunch::Conflict(prompt) = b.launch().await else {
        panic!("expected a pre-launch conflict")
    };
    assert_eq!(prompt.default_choice, Resolution::UseTheirs);
    assert!(prompt.can_play_without_sync);
    assert_eq!(prompt.conflict.context, ConflictContext::PreLaunch);
    assert_eq!(
        prompt.local.as_ref().unwrap().content_hash,
        hash::md5_hex(B2)
    );
    // Play without syncing: the game runs on the local save, the conflict stays.
    let r = b
        .engine
        .resolve_conflict(prompt.conflict.id, Resolution::PlayWithoutSync)
        .await
        .unwrap();
    assert_eq!(r.status, SyncStatus::Conflict(prompt.conflict.id));
    assert_eq!(b.read_save().unwrap(), B2);
    // Playing on keeps the conflict open (session end prefers "Keep mine").
    let rb = b.play(b"B3: more offline-ish progress").await;
    assert!(matches!(rb.status, SyncStatus::Conflict(_)), "{rb:?}");
    let prompt = b
        .engine
        .prompt(prompt.conflict.id, ConflictContext::SessionEnd)
        .unwrap();
    assert_eq!(prompt.default_choice, Resolution::KeepMine);
    // Keep mine uploads the newest local progress.
    b.engine
        .resolve_conflict(prompt.conflict.id, Resolution::KeepMine)
        .await
        .unwrap();
    assert_eq!(server_head_bytes(&w), b"B3: more offline-ish progress");
}

#[tokio::test]
async fn external_change_on_disk_is_adopted() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.engine.launch_aborted(GAME);
    // The user played in RetroArch directly.
    a.write_save(b"played outside RommDeck");
    let r = a.launch_ok().await;
    assert_eq!(r.disk, Some(DiskOutcome::Adopted));
    assert_eq!(r.transfer, Transfer::Uploaded);
    assert_eq!(server_head_bytes(&w), b"played outside RommDeck");
    assert!(a.vault_has(V1), "the previous head stays in the vault");
}

#[tokio::test]
async fn protect_mode_puts_the_head_back() {
    let w = World::v54();
    let a = w.device_with(
        "dev-a",
        "Handheld",
        Options {
            protect: true,
            ..Default::default()
        },
    );
    a.play(V1).await;
    a.engine.launch_aborted(GAME);
    a.write_save(b"something else wrote this");
    let r = a.launch_ok().await;
    assert_eq!(r.disk, Some(DiskOutcome::Protected));
    assert_eq!(r.transfer, Transfer::None);
    assert_eq!(a.read_save().unwrap(), V1);
    assert!(a.vault_has(b"something else wrote this"));
}

#[tokio::test]
async fn unreadable_save_location_blocks_server_actions() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    w.server.clear_calls();
    // The locator cannot read the folder (e.g. revoked storage access).
    a.locator.set(
        GAME,
        Located::Unreadable {
            reason: "permission denied".into(),
        },
    );
    a.engine.launch_aborted(GAME);
    let r = a.launch_ok().await;
    assert!(
        matches!(r.status, SyncStatus::Pending(PendingReason::Unreadable(_))),
        "{r:?}"
    );
    a.engine.launch_aborted(GAME);
    let r = a.engine.reconcile(&[GAME]).await;
    assert!(matches!(
        r[0].status,
        SyncStatus::Pending(PendingReason::Unreadable(_))
    ));
    assert!(
        w.server.calls().is_empty(),
        "no server call for an unreadable game"
    );
    // A location that exists but cannot be read as a save is not "absent" either.
    let blocked = a.dir.path().join("blocked.srm");
    std::fs::create_dir_all(&blocked).unwrap();
    let mut target = a.target.clone();
    target.layout = UnitLayout::File(blocked);
    a.locator.set(GAME, Located::Found(target));
    let r = a.launch_ok().await;
    assert!(
        matches!(r.status, SyncStatus::Pending(PendingReason::Unreadable(_))),
        "{r:?}"
    );
    assert!(w.server.calls().is_empty(), "unreadable is not absent");
    assert_eq!(a.engine.pending().unwrap()[0].reason, "unreadable");
}

#[tokio::test]
async fn interrupted_download_leaves_the_disk_untouched() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    b.launch_ok().await;
    b.engine.launch_aborted(GAME);
    a.play(A2).await;
    let ledger_before = b.ledger();
    // The connection drops mid-transfer.
    w.server.fault_next_download(DownloadFault::Disconnect);
    let r = b.launch_ok().await;
    assert_eq!(r.status, SyncStatus::Pending(PendingReason::Offline));
    assert_eq!(b.read_save().unwrap(), V1);
    assert_eq!(b.ledger(), ledger_before);
    // Truncated bodies: discarded, retried once, then reported.
    b.engine.launch_aborted(GAME);
    w.server.fault_next_download(DownloadFault::Truncate);
    w.server.fault_next_download(DownloadFault::Truncate);
    let r = b.launch_ok().await;
    assert!(
        matches!(
            r.status,
            SyncStatus::Pending(PendingReason::DownloadFailed(_))
        ),
        "{r:?}"
    );
    assert_eq!(b.read_save().unwrap(), V1);
    assert_eq!(b.ledger(), ledger_before);
    // One truncated body is retried and the second attempt lands.
    b.engine.launch_aborted(GAME);
    w.server.fault_next_download(DownloadFault::Truncate);
    let r = b.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert_eq!(b.read_save().unwrap(), A2);
}

/// Fails the first rename it is asked to do.
#[derive(Default)]
struct FailFirstRename(AtomicUsize);

impl FsOps for FailFirstRename {
    fn write_temp(&self, target: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
        RealFs.write_temp(target, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(io::Error::other("disk full"));
        }
        RealFs.rename(from, to)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        RealFs.remove(path)
    }
}

#[tokio::test]
async fn failed_write_rolls_back() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device_with(
        "dev-b",
        "Desktop",
        Options {
            writer: Some(SaveWriter::new(Arc::new(FailFirstRename::default()))),
            ..Default::default()
        },
    );
    a.play(V1).await;
    // B never played the game, so it takes the server copy; that write fails.
    b.write_save(b"B's old local save");
    let r = b.launch_ok().await;
    assert!(
        matches!(r.status, SyncStatus::Pending(PendingReason::WriteFailed(_))),
        "{r:?}"
    );
    assert_eq!(
        b.read_save().unwrap(),
        b"B's old local save",
        "original bytes put back"
    );
    assert!(b.vault_has(b"B's old local save"));
    assert_eq!(b.ledger(), None, "the ledger did not move");
    // The next attempt (rename works now) succeeds.
    b.engine.launch_aborted(GAME);
    let r = b.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert_eq!(b.read_save().unwrap(), V1);
}

#[tokio::test]
async fn crashed_session_is_recovered_and_pushed() {
    let w = World::v54();
    let mut a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    // A session starts; the save is written; RommDeck is killed.
    let session = a
        .engine
        .begin_session(GAME, "retroarch:snes9x", None)
        .unwrap();
    a.engine.heartbeat(session).unwrap();
    a.write_save(b"progress at the time of the crash");
    a.restart(&w);
    let reports = a.engine.recover().await.unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].disk, Some(DiskOutcome::Cached));
    assert_eq!(reports[0].transfer, Transfer::Uploaded);
    assert_eq!(server_head_bytes(&w), b"progress at the time of the crash");
    let row = rd_sync::play::get(&a.db.lock().unwrap(), session).unwrap();
    assert_eq!(row.end_reason.as_deref(), Some("recovered"));
    assert!(row.save_work_done && row.uploaded_at.is_some());
    assert_eq!(w.server.play_sessions().len(), 2);
    // Recovery is idempotent.
    assert!(a.engine.recover().await.unwrap().is_empty());
}

#[tokio::test]
async fn blank_save_on_a_device_that_never_played_takes_the_server_copy() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    // The emulator created a blank save on B before any sync.
    let blank = vec![0u8; 8192];
    b.write_save(&blank);
    let r = b.launch_ok().await;
    assert_eq!(r.row, Some(Row::FirstSyncNeverPlayed));
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert_eq!(b.read_save().unwrap(), V1);
    assert!(b.vault_has(&blank), "the local file is kept in the vault");
}

#[tokio::test]
async fn a_device_that_played_offline_first_gets_a_conflict_not_a_download() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    w.server.set_offline(true);
    b.play(b"B played offline before ever syncing").await;
    w.server.set_offline(false);
    let PreLaunch::Conflict(p) = b.launch().await else {
        panic!("expected a conflict")
    };
    assert_eq!(
        p.conflict.server_hash.as_deref(),
        Some(hash::md5_hex(V1).as_str())
    );
    assert_eq!(
        b.read_save().unwrap(),
        b"B played offline before ever syncing"
    );
}

#[tokio::test]
async fn offline_or_slow_server_never_blocks_the_launch() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.engine.launch_aborted(GAME);
    w.server.set_latency(Duration::from_secs(5));
    let budget = Budget {
        initial: Duration::from_millis(100),
        max: Duration::from_millis(400),
    };
    let start = std::time::Instant::now();
    let PreLaunch::Launch(r) = a.engine.pre_launch(GAME, None, budget).await else {
        panic!("expected launch")
    };
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "took {:?}",
        start.elapsed()
    );
    assert_eq!(r.status, SyncStatus::Pending(PendingReason::Offline));
    assert_eq!(a.engine.pending().unwrap()[0].reason, "offline");
    // A server that keeps answering extends the budget (up to its maximum).
    a.engine.launch_aborted(GAME);
    w.server.set_latency(Duration::from_millis(60));
    let budget = Budget {
        initial: Duration::from_millis(100),
        max: Duration::from_secs(2),
    };
    a.write_save(b"needs negotiate, upload and completion");
    let PreLaunch::Launch(r) = a.engine.pre_launch(GAME, None, budget).await else {
        panic!("expected launch")
    };
    assert_eq!(r.transfer, Transfer::Uploaded, "{r:?}");
    assert!(a.engine.pending().unwrap().is_empty());
}

#[tokio::test]
async fn a_busy_game_lock_does_not_block_the_launch() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let _held = a.engine.lock_game(GAME).await;
    let budget = Budget {
        initial: Duration::from_millis(50),
        max: Duration::from_millis(50),
    };
    let PreLaunch::Launch(r) = a.engine.pre_launch(GAME, None, budget).await else {
        panic!("expected launch")
    };
    assert_eq!(r.status, SyncStatus::Pending(PendingReason::Busy));
}

#[tokio::test]
async fn unknown_server_state_blocks_server_actions() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.engine.launch_aborted(GAME);
    a.write_save(b"new local progress");
    w.server.fail_next(
        FakeOp::Negotiate,
        ServerError::Http {
            status: 500,
            message: "boom".into(),
        },
    );
    w.server.clear_calls();
    let r = a.launch_ok().await;
    assert!(
        matches!(
            r.status,
            SyncStatus::Pending(PendingReason::ServerUnknown(_))
        ),
        "{r:?}"
    );
    assert_eq!(
        w.server.calls(),
        vec![FakeOp::Negotiate],
        "nothing after a failed negotiate"
    );
    assert_eq!(server_head_bytes(&w), V1);
    // 401: stop and keep the queue.
    a.engine.launch_aborted(GAME);
    w.server
        .fail_next(FakeOp::Negotiate, ServerError::Unauthorized);
    let r = a.launch_ok().await;
    assert_eq!(r.status, SyncStatus::Pending(PendingReason::Unauthorized));
    assert!(a.head().unwrap().dirty);
}

#[tokio::test]
async fn an_unacknowledged_download_does_not_move_the_ledger() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    w.server
        .fail_next(FakeOp::AckDownload, ServerError::Offline("dropped".into()));
    let r = b.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert_eq!(r.status, SyncStatus::Pending(PendingReason::Offline));
    assert_eq!(b.read_save().unwrap(), V1);
    assert_eq!(b.ledger(), None, "written but not acknowledged");
    // Next time the same bytes are on both sides: agreement, nothing moves.
    b.engine.launch_aborted(GAME);
    let r = b.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Agreed, "{r:?}");
    assert_eq!(b.ledger().unwrap().agreed_local_hash, hash::md5_hex(V1));
}

#[tokio::test]
async fn a_server_side_deletion_is_followed_into_the_vault() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.engine.launch_aborted(GAME);
    for s in w.server.slot_versions(GAME, "autosave") {
        w.server.delete_save(s.id);
    }
    let r = a.launch_ok().await;
    assert_eq!(r.transfer, Transfer::FollowedDeletion, "{r:?}");
    assert_eq!(r.row, Some(Row::ServerDeletedUnchanged));
    assert!(a.read_save().is_none());
    assert!(a.vault_has(V1));
    assert!(a.head().is_none());
    assert!(a.ledger().is_none());
}

#[tokio::test]
async fn a_missing_local_save_is_refilled_not_pushed_as_a_deletion() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.engine.launch_aborted(GAME);
    std::fs::remove_file(a.save_path()).unwrap();
    let r = a.launch_ok().await;
    assert_eq!(r.disk, Some(DiskOutcome::Absent));
    assert_eq!(r.transfer, Transfer::Downloaded, "{r:?}");
    assert_eq!(a.read_save().unwrap(), V1);
    assert_eq!(w.server.slot_versions(GAME, "autosave").len(), 1);
}

#[tokio::test]
async fn multi_file_units_travel_as_deterministic_zips() {
    let w = World::v54();
    let opts = || Options {
        multi_file: true,
        ..Default::default()
    };
    let a = w.device_with("dev-a", "Handheld", opts());
    let b = w.device_with("dev-b", "Desktop", opts());
    a.write_rtc(b"rtc clock");
    a.play(b"battery").await;
    let head = w.server.slot_head(GAME, "autosave").unwrap();
    // The server's hash of our zip is the entries hash.
    let expected = hash::combined_hash(&[
        ("Game.rtc", hash::md5_hex(b"rtc clock")),
        ("Game.srm", hash::md5_hex(b"battery")),
    ]);
    assert_eq!(head.content_hash, expected);
    assert!(head.file_name.ends_with(".zip"));
    let r = b.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert_eq!(b.read_save().unwrap(), b"battery");
    let rtc = std::fs::read(b.save_path().with_file_name("Game.rtc")).unwrap();
    assert_eq!(rtc, b"rtc clock");
}

#[tokio::test]
async fn saves_cached_during_play_count_as_progress() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    let session = a
        .engine
        .begin_session(GAME, "retroarch:snes9x", None)
        .unwrap();
    a.write_save(b"mid-session save 1");
    assert_eq!(
        a.engine.cache_during_play(session).await.unwrap(),
        DiskOutcome::Cached
    );
    a.write_save(b"mid-session save 2");
    a.engine.cache_during_play(session).await.unwrap();
    // Nothing is uploaded mid-session.
    assert_eq!(server_head_bytes(&w), V1);
    // The session's newest write is on disk: it becomes the head (progress).
    let r = a
        .engine
        .end_session(
            session,
            rd_sync::SessionEnd {
                ended_at: chrono::Utc::now(),
                active_ms: 1000,
                reason: "exited".into(),
                maybe_open: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(r.disk, Some(DiskOutcome::Progress));
    assert_eq!(r.transfer, Transfer::Uploaded);
    assert_eq!(server_head_bytes(&w), b"mid-session save 2");
    // The superseded mid-session write is confirmed through its descendant.
    assert!(a.vault_versions().iter().all(|v| !v.dirty));
}

#[tokio::test]
async fn reconcile_negotiates_in_batches_per_emulator() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let games: Vec<GameId> = (100..105).map(GameId).collect();
    for (i, g) in games.iter().enumerate() {
        let emulator = if i % 2 == 0 { "snes9x" } else { "mgba" };
        let path = a.dir.path().join(format!("saves/{}.srm", g.0));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, format!("save of {}", g.0)).unwrap();
        a.locator.set(
            *g,
            Located::Found(SaveTarget {
                slot: Slot::autosave(),
                lineage: Lineage {
                    emulator: emulator.into(),
                    ext: "srm".into(),
                },
                layout: UnitLayout::File(path),
                upload_name: format!("{}.srm", g.0),
                rom_file_id: None,
            }),
        );
    }
    w.server.clear_calls();
    let reports = a.engine.reconcile(&games).await;
    assert_eq!(reports.iter().map(|r| r.game).collect::<Vec<_>>(), games);
    assert!(
        reports.iter().all(|r| r.transfer == Transfer::Uploaded),
        "{reports:?}"
    );
    let negotiates = w
        .server
        .calls()
        .iter()
        .filter(|c| **c == FakeOp::Negotiate)
        .count();
    assert_eq!(negotiates, 2, "one negotiate per emulator");
    // A running game is left alone.
    let s = a
        .engine
        .begin_session(games[0], "retroarch:snes9x", None)
        .unwrap();
    let r = a.engine.reconcile(&games[..1]).await;
    assert_eq!(r[0].status, SyncStatus::Pending(PendingReason::Deferred));
    let _ = s;
}

#[tokio::test]
async fn play_sessions_upload_in_batches_of_100() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    {
        let db = a.db.lock().unwrap();
        let base = chrono::DateTime::parse_from_rfc3339("2026-02-01T10:00:00.750Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        for i in 0..250 {
            let start = base + chrono::Duration::minutes(i);
            let id =
                rd_sync::play::begin(&db, SERVER, GAME, "retroarch:snes9x", None, start).unwrap();
            rd_sync::play::end(
                &db,
                id,
                start + chrono::Duration::seconds(30),
                30_000,
                "exited",
            )
            .unwrap();
        }
    }
    w.server.clear_calls();
    assert_eq!(a.engine.upload_play_sessions().await.unwrap(), 250);
    let posts = w
        .server
        .calls()
        .iter()
        .filter(|c| **c == FakeOp::PostPlaySessions)
        .count();
    assert_eq!(posts, 3);
    let sessions = w.server.play_sessions();
    assert_eq!(sessions.len(), 250);
    assert!(
        sessions
            .iter()
            .all(|s| s.entry.start_time.timestamp_subsec_nanos() == 0)
    );
    // A retry sends nothing; the server would skip duplicates anyway.
    assert_eq!(a.engine.upload_play_sessions().await.unwrap(), 0);
}

const A3: &[u8] = b"A3: more progress on the handheld, not uploaded yet";

fn version_of(d: &Device, bytes: &[u8]) -> rd_sync::vault::SaveVersion {
    let h = hash::md5_hex(bytes);
    d.vault_versions()
        .into_iter()
        .find(|v| v.content_hash == h)
        .expect("the vault holds the bytes")
}

fn restored(o: RestoreOutcome) -> rd_sync::GameReport {
    match o {
        RestoreOutcome::Restored { report, .. } => report,
        other => panic!("expected a restore: {other:?}"),
    }
}

#[tokio::test]
async fn restoring_a_version_uploads_it_as_a_new_head() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    a.play(A2).await;
    let before = a.vault_versions();
    let v1 = version_of(&a, V1);
    let r = restored(a.engine.restore_version(v1.id).await.unwrap());
    assert_eq!(r.transfer, Transfer::Uploaded, "{r:?}");
    assert_eq!(r.row, Some(Row::LocalChanged));
    assert_eq!(a.read_save().unwrap(), V1);
    assert_eq!(server_head_bytes(&w), V1);
    // A new head with source `restore`, derived from the version restored,
    // confirmed by the upload; every earlier version is still there.
    let head = a.head().unwrap();
    assert_eq!(head.source, rd_model::SaveSource::Restore);
    assert_eq!(head.parent_id, Some(v1.id));
    assert!(!head.dirty);
    let after = a.vault_versions();
    assert_eq!(after.len(), before.len() + 1);
    assert!(before.iter().all(|v| after.iter().any(|x| x.id == v.id)));
    // Other devices follow.
    b.launch_ok().await;
    assert_eq!(b.read_save().unwrap(), V1);
    // Any version can be exported to a file.
    let dest = a.dir.path().join("export.srm");
    assert_eq!(
        a.engine.export_version(v1.id, &dest).unwrap(),
        V1.len() as u64
    );
    assert_eq!(std::fs::read(dest).unwrap(), V1);
    // Pinned versions survive any retention; a 5.4 save has no server pin.
    let pin = a.engine.pin(v1.id, true).await.unwrap();
    assert_eq!(pin.server, None);
    assert!(pin.changed);
    assert!(
        a.engine
            .history(GAME)
            .unwrap()
            .iter()
            .any(|v| v.id == v1.id && v.pinned)
    );
}

#[tokio::test]
async fn restore_offline_keeps_unsynced_progress_and_uploads_later() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.play(A2).await;
    w.server.set_offline(true);
    a.play(A3).await;
    assert!(a.head().unwrap().dirty, "A3 waits to upload");
    let v1 = version_of(&a, V1);
    let r = restored(a.engine.restore_version(v1.id).await.unwrap());
    assert_eq!(
        r.status,
        SyncStatus::Pending(PendingReason::Offline),
        "{r:?}"
    );
    assert_eq!(a.read_save().unwrap(), V1);
    // The replaced head is still in the vault, still unsynced, so retention
    // keeps it.
    let a3 = version_of(&a, A3);
    assert!(a3.dirty && !a3.is_head);
    assert!(a.vault_has(A3));
    // Back online, the restore is what uploads.
    w.server.set_offline(false);
    let rr = a.engine.reconcile(&[GAME]).await;
    assert_eq!(rr[0].transfer, Transfer::Uploaded, "{rr:?}");
    assert_eq!(server_head_bytes(&w), V1);
    assert!(version_of(&a, A3).dirty, "not an ancestor of the restore");
}

#[tokio::test]
async fn restoring_the_agreed_version_is_recorded_not_left_waiting() {
    // V1 is on the server; A2 was made offline and never uploaded. Restoring
    // V1 brings back exactly what the ledger agreed on: the restore counts as
    // a local change, the server already holds the bytes, so it is agreed
    // and the game is synced (not "waiting" for ever).
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    w.server.set_offline(true);
    a.play(A2).await;
    w.server.set_offline(false);
    let v1 = version_of(&a, V1);
    let r = restored(a.engine.restore_version(v1.id).await.unwrap());
    assert_eq!(r.transfer, Transfer::Agreed, "{r:?}");
    assert_eq!(r.status, SyncStatus::Synced);
    assert!(!a.head().unwrap().dirty);
    assert_eq!(a.read_save().unwrap(), V1);
    assert!(a.engine.games_needing_sync().unwrap().is_empty());
    assert!(version_of(&a, A2).dirty, "the unsynced progress is kept");
}

#[tokio::test]
async fn restoring_while_another_device_moved_on_is_a_conflict_not_a_download() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let b = w.device("dev-b", "Desktop");
    a.play(V1).await;
    w.server.set_offline(true);
    a.play(A2).await;
    w.server.set_offline(false);
    b.launch_ok().await;
    b.play(B2).await;
    assert_eq!(server_head_bytes(&w), B2);
    // A restores V1 (= what its ledger agreed on). Without the restore rule
    // the table would read "server changed" and download B2 over it.
    let v1 = version_of(&a, V1);
    let r = restored(a.engine.restore_version(v1.id).await.unwrap());
    let SyncStatus::Conflict(id) = r.status else {
        panic!("expected a conflict: {r:?}")
    };
    assert_eq!(a.read_save().unwrap(), V1, "the restore stays on disk");
    // Restoring again is refused until the conflict is answered.
    let again = a
        .engine
        .restore_version(version_of(&a, A2).id)
        .await
        .unwrap();
    assert_eq!(again, RestoreOutcome::Blocked(RestoreBlock::ConflictOpen));
    // "Keep mine" uploads the restored save over B2 (which stays in the
    // server's history).
    let k = a
        .engine
        .resolve_conflict(id, Resolution::KeepMine)
        .await
        .unwrap();
    assert_eq!(k.transfer, Transfer::Uploaded, "{k:?}");
    assert_eq!(server_head_bytes(&w), V1);
}

#[tokio::test]
async fn restore_is_refused_while_playing_and_a_no_op_for_the_current_save() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.play(A2).await;
    let count = a.vault_versions().len();
    let head = a.head().unwrap();
    assert_eq!(
        a.engine.restore_version(head.id).await.unwrap(),
        RestoreOutcome::AlreadyCurrent
    );
    let session = a
        .engine
        .begin_session(GAME, "retroarch:snes9x", None)
        .unwrap();
    let v1 = version_of(&a, V1);
    assert_eq!(
        a.engine.restore_version(v1.id).await.unwrap(),
        RestoreOutcome::Blocked(RestoreBlock::Running)
    );
    let _ = session;
    assert_eq!(a.vault_versions().len(), count, "nothing changed");
    assert_eq!(a.read_save().unwrap(), A2);
}

#[tokio::test]
async fn restore_from_another_emulator_is_refused() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.play(A2).await;
    let v1 = version_of(&a, V1);
    // The game now plays in another core: its saves are another lineage.
    let mut other = a.target.clone();
    other.lineage.emulator = "bsnes".into();
    a.locator.set(GAME, Located::Found(other));
    let RestoreOutcome::Blocked(RestoreBlock::OtherLineage { version, current }) =
        a.engine.restore_version(v1.id).await.unwrap()
    else {
        panic!("expected another lineage")
    };
    assert_eq!(
        (version.emulator.as_str(), current.emulator.as_str()),
        ("snes9x", "bsnes")
    );
    assert_eq!(a.read_save().unwrap(), A2);
}

#[tokio::test]
async fn history_view_explains_retention_and_restore() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    a.play(A2).await;
    let v1 = version_of(&a, V1);
    a.engine.pin(v1.id, true).await.unwrap();
    let view = a.engine.history_view(GAME).unwrap();
    assert_eq!(view.current, Some(a.line()));
    assert_eq!(view.retention, 10);
    let entry = |bytes: &[u8]| {
        let h = hash::md5_hex(bytes);
        view.entries
            .iter()
            .find(|e| e.version.content_hash == h)
            .unwrap()
            .clone()
    };
    use rd_sync::history::{KeepReason, Retention};
    assert_eq!(entry(A2).retention, Retention::Kept(KeepReason::Head));
    assert_eq!(entry(A2).restore, RestoreDecision::AlreadyCurrent);
    assert_eq!(entry(V1).retention, Retention::Kept(KeepReason::Pinned));
    assert!(entry(V1).restore.is_possible());
    // Newest first.
    assert_eq!(view.entries[0].version.content_hash, hash::md5_hex(A2));
    // While the game runs, nothing can be restored.
    a.engine
        .begin_session(GAME, "retroarch:snes9x", None)
        .unwrap();
    let view = a.engine.history_view(GAME).unwrap();
    assert!(
        view.entries
            .iter()
            .all(|e| e.restore == RestoreDecision::Blocked(RestoreBlock::Running))
    );
}

#[tokio::test]
async fn export_to_a_folder_names_the_file_and_never_overwrites() {
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    a.play(V1).await;
    let v1 = version_of(&a, V1);
    let out = a.dir.path().join("exports");
    let first = a
        .engine
        .export_version_to(v1.id, &out, "Sky Garden")
        .unwrap();
    let name = first.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("Sky Garden - autosave - "), "{name}");
    assert!(name.ends_with(" UTC.srm"), "{name}");
    assert_eq!(std::fs::read(&first).unwrap(), V1);
    let second = a
        .engine
        .export_version_to(v1.id, &out, "Sky Garden")
        .unwrap();
    assert_ne!(first, second);
    assert!(second.to_string_lossy().ends_with(" (2).srm"), "{second:?}");
    // A multi-file unit exports as its zip.
    let m = w.device_with(
        "dev-m",
        "Multi",
        Options {
            multi_file: true,
            ..Default::default()
        },
    );
    m.write_rtc(b"clock");
    m.play(V1).await;
    let mv = m.vault_versions().into_iter().next().unwrap();
    let path = m
        .engine
        .export_version_to(mv.id, &out, "Sky Garden")
        .unwrap();
    assert!(path.to_string_lossy().ends_with(".zip"), "{path:?}");
}

#[test]
fn engine_futures_are_send() {
    fn assert_send<T: Send>(_: &T) {}
    let w = World::v54();
    let a = w.device("dev-a", "Handheld");
    let f = a.engine.pre_launch(GAME, None, Budget::default());
    assert_send(&f);
    let g = a.engine.reconcile(&[GAME]);
    assert_send(&g);
    let h = a.engine.resolve_conflict(1, Resolution::KeepMine);
    assert_send(&h);
}
