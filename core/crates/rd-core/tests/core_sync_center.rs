//! The Sync center and the status bar's sync state (design 05 §5.1, §5.5)
//! with the server unreachable (no testbed needed): a save made offline
//! waits, the status says so, and the Sync center lists it with its reason.

#![cfg(target_os = "linux")]

mod common;

use common::*;
use rd_core::PlayResult;
use rd_core::sync_center::{SyncState, WaitReason};
use rd_db::rusqlite::params;

#[test]
fn an_offline_save_waits_and_the_sync_center_says_why() {
    let tmp = tempfile::tempdir().unwrap();
    let rom = fake_rom();
    let game = rom.id;
    let mut d = Device::new(tmp.path(), "d", "offline device", "rdtsynccenter");
    d.seed_paired(OFFLINE_URL, "5.4.1");
    d.start();
    d.seed_install(&rom);

    let status = d.core().status();
    assert_eq!(status.sync, SyncState::Offline, "{status:?}");
    assert_eq!((status.sync_waiting, status.sync_conflicts), (0, 0));
    let overview = d.core().sync_overview().unwrap();
    assert!(overview.waiting.is_empty() && overview.conflicts.is_empty());
    assert!(!overview.can_sync_now, "offline: nothing to sync with");
    assert!(!overview.syncing);

    // A session ends offline: its save waits for the server.
    assert!(matches!(d.play(game, "X1"), PlayResult::Launched { .. }));
    let status = d.core().status();
    assert_eq!(status.sync, SyncState::Offline);
    assert_eq!(status.sync_waiting, 1);
    let overview = d.core().sync_overview().unwrap();
    assert_eq!(overview.state, SyncState::Offline);
    assert_eq!(overview.waiting.len(), 1, "{overview:?}");
    let w = &overview.waiting[0];
    assert_eq!(w.game_id, game);
    assert_eq!(w.reason, WaitReason::Offline);
    assert!(w.since.is_some());
    assert!(!w.game_name.is_empty());

    // A ledger agreement shows as the game's last sync, and as the last
    // sync overall.
    d.open_db()
        .execute(
            "INSERT INTO sync_ledger (server_id, game_id, slot, emulator, ext, kind, server_kind,
                                      agreed_local_hash, agreed_at)
             VALUES (1, ?1, 'autosave', 'rdtsynccenter', 'srm', 'save', 'slot', 'abc',
                     '2026-11-30T10:00:00.000Z')",
            params![game.0],
        )
        .unwrap();
    let overview = d.core().sync_overview().unwrap();
    assert_eq!(overview.recent.len(), 1);
    assert_eq!(overview.recent[0].game_id, game);
    assert_eq!(
        overview.last_sync.map(|t| t.to_rfc3339()),
        Some("2026-11-30T10:00:00+00:00".to_owned())
    );
}
