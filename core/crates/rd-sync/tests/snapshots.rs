//! Two simulated devices on an in-memory RomM 5.5 (channels and snapshots).

mod common;

use std::time::Duration;

use common::{Device, GAME, Options, World};
use rd_sync::fake::FakeOp;
use rd_sync::hash;
use rd_sync::ledger::ServerKind;
use rd_sync::pending::PendingReason;
use rd_sync::server::SnapshotKind;
use rd_sync::{Resolution, RestoreOutcome, SyncStatus, Transfer};

const ROM_FILE: i64 = 77;
const V1: &[u8] = b"v1 on the handheld";
const A2: &[u8] = b"A2 on the handheld";
const B2: &[u8] = b"B2 on the desktop";

fn device(w: &World, id: &str, name: &str) -> Device {
    w.device_with(
        id,
        name,
        Options {
            rom_file_id: Some(ROM_FILE),
            ..Default::default()
        },
    )
}

fn current_bytes(w: &World) -> Vec<u8> {
    let ch = w
        .server
        .channels_of(ROM_FILE)
        .into_iter()
        .find(|c| c.label == "default")
        .expect("default channel");
    let save = ch.current.expect("current snapshot").save.expect("a save");
    w.server.save_bytes(save.id).unwrap()
}

#[tokio::test]
async fn first_push_creates_the_channel_and_sends_missing_parts() {
    let w = World::v55();
    let a = device(&w, "dev-a", "Handheld");
    let r = a.play(V1).await;
    assert_eq!(
        (r.transfer, r.status.clone()),
        (Transfer::Uploaded, SyncStatus::Synced),
        "{r:?}"
    );
    let calls = w.server.calls();
    assert!(
        !calls.contains(&FakeOp::Negotiate),
        "5.5 does not negotiate"
    );
    // Manifest first; the server lacks the save, so it is re-sent with the part.
    assert_eq!(
        calls.iter().filter(|c| **c == FakeOp::PushSnapshot).count(),
        2
    );
    let channels = w.server.channels_of(ROM_FILE);
    assert_eq!(channels.len(), 1);
    assert_eq!(channels[0].label, "default");
    uuid::Uuid::parse_str(&channels[0].id).expect("a client-chosen UUID");
    assert_eq!(current_bytes(&w), V1);
    let entry = a.ledger().unwrap();
    assert_eq!(entry.server_kind, ServerKind::Channel);
    assert_eq!(entry.server_ref.as_deref(), Some(channels[0].id.as_str()));
    assert_eq!(
        entry.held_snapshot_id,
        channels[0].current_snapshot_id.map(|i| i.to_string())
    );
    assert!(!a.head().unwrap().dirty);
    // Pushing again after more play needs no part re-send for known content.
    let r = a.play(A2).await;
    assert_eq!(r.transfer, Transfer::Uploaded);
    assert_eq!(current_bytes(&w), A2);
}

#[tokio::test]
async fn second_device_pulls_and_holds_the_snapshot() {
    let w = World::v55();
    let a = device(&w, "dev-a", "Handheld");
    let b = device(&w, "dev-b", "Desktop");
    a.play(V1).await;
    let r = b.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded, "{r:?}");
    assert_eq!(b.read_save().unwrap(), V1);
    let current = w.server.channels_of(ROM_FILE)[0]
        .current_snapshot_id
        .unwrap();
    assert_eq!(
        b.ledger().unwrap().held_snapshot_id,
        Some(current.to_string())
    );
    // B plays and pushes on top of what it holds.
    let r = b.play(B2).await;
    assert_eq!(r.transfer, Transfer::Uploaded, "{r:?}");
    assert_eq!(current_bytes(&w), B2);
    // A follows.
    let r = a.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert_eq!(a.read_save().unwrap(), B2);
}

/// V1 everywhere, then both play offline; A pushes first.
async fn offline_conflict(w: &World) -> (Device, Device, i64) {
    let a = device(w, "dev-a", "Handheld");
    let b = device(w, "dev-b", "Desktop");
    a.play(V1).await;
    b.launch_ok().await;
    w.server.set_offline(true);
    a.play(A2).await;
    b.play(B2).await;
    w.server.set_offline(false);
    let ra = a.engine.reconcile(&[GAME]).await;
    assert_eq!(ra[0].transfer, Transfer::Uploaded, "{ra:?}");
    let rb = b.engine.reconcile(&[GAME]).await;
    let SyncStatus::Conflict(id) = rb[0].status else {
        panic!("expected a conflict: {rb:?}")
    };
    assert_eq!(b.read_save().unwrap(), B2);
    (a, b, id)
}

#[tokio::test]
async fn conflict_keep_mine_pushes_on_top_of_current() {
    let w = World::v55();
    let (a, b, id) = offline_conflict(&w).await;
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
    assert_eq!(current_bytes(&w), B2);
    // A's snapshot is still in the channel's history.
    let ch = &w.server.channels_of(ROM_FILE)[0];
    let history = w.server.snapshots_of(&ch.id);
    assert!(
        history
            .iter()
            .any(|s| s.save.as_ref().unwrap().content_hash == hash::md5_hex(A2))
    );
    let r = a.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert!(a.vault_has(A2) && b.vault_has(B2));
}

#[tokio::test]
async fn conflict_use_theirs_pulls_current() {
    let w = World::v55();
    let (a, b, id) = offline_conflict(&w).await;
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
    assert!(b.vault_has(B2));
    assert!(a.vault_has(A2));
    let r = b.launch_ok().await;
    assert_eq!((r.transfer, r.status), (Transfer::None, SyncStatus::Synced));
}

#[tokio::test]
async fn conflict_keep_both_creates_a_new_channel() {
    let w = World::v55();
    let (_a, b, id) = offline_conflict(&w).await;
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
    assert_eq!(b.read_save().unwrap(), A2);
    let channels = w.server.channels_of(ROM_FILE);
    assert_eq!(channels.len(), 2);
    let kept = channels
        .iter()
        .find(|c| c.label.starts_with("From Desktop, "))
        .unwrap();
    let save = kept.current.as_ref().unwrap().save.as_ref().unwrap();
    assert_eq!(w.server.save_bytes(save.id).unwrap(), B2);
    assert_eq!(current_bytes(&w), A2);
    assert!(b.engine.pending_conflicts(None).unwrap().is_empty());
}

#[tokio::test]
async fn a_push_racing_another_device_is_kept_as_a_branch_and_becomes_a_conflict() {
    let w = World::v55();
    let a = device(&w, "dev-a", "Handheld");
    let b = device(&w, "dev-b", "Desktop");
    a.play(V1).await;
    b.launch_ok().await;
    b.engine.launch_aborted(GAME);
    a.write_save(A2);
    b.write_save(B2);
    // Both see the same current snapshot, decide to push, and race.
    w.server.set_latency(Duration::from_millis(30));
    let (ra, rb) = tokio::join!(a.engine.reconcile(&[GAME]), b.engine.reconcile(&[GAME]));
    w.server.set_latency(Duration::ZERO);
    let reports = [&ra[0], &rb[0]];
    let winners = reports
        .iter()
        .filter(|r| r.transfer == Transfer::Uploaded)
        .count();
    let losers: Vec<_> = reports
        .iter()
        .filter_map(|r| match r.status {
            SyncStatus::Conflict(id) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!((winners, losers.len()), (1, 1), "{ra:?} {rb:?}");
    // The losing push was not lost: the server kept it as a branch.
    let ch = &w.server.channels_of(ROM_FILE)[0];
    assert!(
        w.server
            .snapshots_of(&ch.id)
            .iter()
            .any(|s| s.kind == SnapshotKind::Branch)
    );
    // The loser keeps its own version.
    let (loser, loser_bytes) = if rb[0].transfer == Transfer::Uploaded {
        (&a, A2)
    } else {
        (&b, B2)
    };
    let r = loser
        .engine
        .resolve_conflict(losers[0], Resolution::KeepMine)
        .await
        .unwrap();
    assert_eq!(r.transfer, Transfer::Uploaded, "{r:?}");
    assert_eq!(current_bytes(&w), loser_bytes);
}

#[tokio::test]
async fn without_a_rom_file_id_the_54_path_is_used() {
    let w = World::v55();
    let a = w.device("dev-a", "Handheld");
    let r = a.play(V1).await;
    assert_eq!(r.transfer, Transfer::Uploaded);
    let calls = w.server.calls();
    assert!(calls.contains(&FakeOp::Negotiate));
    assert!(!calls.contains(&FakeOp::ListChannels));
}

#[tokio::test]
async fn offline_55_server_leaves_the_game_pending() {
    let w = World::v55();
    let a = device(&w, "dev-a", "Handheld");
    a.play(V1).await;
    a.engine.launch_aborted(GAME);
    w.server.set_offline(true);
    a.write_save(A2);
    let r = a.launch_ok().await;
    assert_eq!(r.status, SyncStatus::Pending(PendingReason::Offline));
    assert!(a.head().unwrap().dirty);
    w.server.set_offline(false);
    a.engine.launch_aborted(GAME);
    let r = a
        .engine
        .reconcile(&a.engine.games_needing_sync().unwrap())
        .await;
    assert_eq!(r[0].transfer, Transfer::Uploaded);
    assert_eq!(current_bytes(&w), A2);
}

#[tokio::test]
async fn pinning_a_version_pins_its_snapshot_on_the_server() {
    let w = World::v55();
    let a = device(&w, "dev-a", "Handheld");
    a.play(V1).await;
    let head = a.head().unwrap();
    let snapshot: i64 = head.server_ref.as_deref().unwrap().parse().unwrap();
    let pin = a.engine.pin(head.id, true).await.unwrap();
    assert_eq!((pin.changed, pin.server), (true, Some(true)));
    assert!(w.server.snapshot_pinned(snapshot));
    // Offline, the pin still applies here and says the server missed it;
    // pinning again later sends it again.
    a.engine.pin(head.id, false).await.unwrap();
    assert!(!w.server.snapshot_pinned(snapshot));
    w.server.set_offline(true);
    let pin = a.engine.pin(head.id, true).await.unwrap();
    assert_eq!((pin.changed, pin.server), (true, Some(false)));
    assert!(a.head().unwrap().pinned);
    w.server.set_offline(false);
    let pin = a.engine.pin(head.id, true).await.unwrap();
    assert_eq!((pin.changed, pin.server), (false, Some(true)));
    assert!(w.server.snapshot_pinned(snapshot));
}

#[tokio::test]
async fn restoring_on_55_pushes_a_new_snapshot() {
    let w = World::v55();
    let a = device(&w, "dev-a", "Handheld");
    let b = device(&w, "dev-b", "Desktop");
    a.play(V1).await;
    a.play(A2).await;
    let v1 = a
        .vault_versions()
        .into_iter()
        .find(|v| v.content_hash == rd_sync::hash::md5_hex(V1))
        .unwrap();
    let RestoreOutcome::Restored { report, .. } = a.engine.restore_version(v1.id).await.unwrap()
    else {
        panic!("expected a restore")
    };
    assert_eq!(report.transfer, Transfer::Uploaded, "{report:?}");
    assert_eq!(current_bytes(&w), V1);
    let r = b.launch_ok().await;
    assert_eq!(r.transfer, Transfer::Downloaded);
    assert_eq!(b.read_save().unwrap(), V1);
}
