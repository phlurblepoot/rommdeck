//! The game page's Saves and Activity tabs through the whole core (design
//! 05 §5.4, 03 §3.6) with the server unreachable (no testbed needed):
//! the history lists every version, a restore writes an older save back as
//! a new current version that waits to upload, nothing is deleted, pins and
//! exports work, and the Activity tab counts the sessions.

#![cfg(target_os = "linux")]

mod common;

use common::*;
use rd_core::PlayResult;
use rd_core::game_page::{KeepReason, RestoreDecision, RestoreResult, Retention};
use rd_model::SaveSource;

#[test]
fn restore_pin_export_and_activity_offline() {
    let tmp = tempfile::tempdir().unwrap();
    let rom = fake_rom();
    let game = rom.id;
    let mut d = Device::new(tmp.path(), "d", "game page device", "rdtgamepage");
    d.seed_paired(OFFLINE_URL, "5.4.1");
    d.start();
    d.seed_install(&rom);

    // Nothing played yet: an empty history and no sessions.
    let h = d.core().save_history(game).unwrap();
    assert!(h.slots.is_empty() && h.conflicts.is_empty(), "{h:?}");
    let a = d.core().game_activity(game, 60, 12).unwrap();
    assert_eq!((a.session_count, a.weeks.len()), (0, 12));

    assert!(matches!(d.play(game, "X1"), PlayResult::Launched { .. }));
    assert!(matches!(d.play(game, "X2"), PlayResult::Launched { .. }));
    let first = content(&["X1"]);
    let second = content(&["X1", "X2"]);
    assert_eq!(d.save(&rom).as_deref(), Some(second.as_str()));

    let h = d.core().save_history(game).unwrap();
    assert_eq!(h.slots.len(), 1, "{h:?}");
    let slot = &h.slots[0];
    assert!(slot.current);
    assert_eq!(slot.slot, "autosave");
    assert_eq!(h.retention, 10);
    let head = slot.versions.iter().find(|v| v.is_head).unwrap();
    assert_eq!(head.retention, Retention::Kept(KeepReason::Head));
    assert_eq!(head.restore, RestoreDecision::AlreadyCurrent);
    assert!(
        head.waiting && head.this_device,
        "made offline: not on RomM"
    );
    let older = slot.versions.iter().find(|v| !v.is_head).unwrap();
    assert!(older.restore.is_possible(), "{:?}", older.restore);
    let before = d.vault_hashes(game).len();

    // Restore the first save: it is written back as a new current version
    // and waits to upload (offline); the replaced save is still there.
    let r = d.wait(d.core().restore_save(older.id)).unwrap();
    assert_eq!(r, RestoreResult::Waiting);
    assert_eq!(d.save(&rom).as_deref(), Some(first.as_str()));
    let hashes = d.vault_hashes(game);
    assert_eq!(hashes.len(), before + 1, "a restore adds a version");
    assert!(hashes.contains(&hash(&second)), "nothing is deleted");
    let h = d.core().save_history(game).unwrap();
    let head = h.slots[0].versions.iter().find(|v| v.is_head).unwrap();
    assert_eq!(head.source, SaveSource::Restore);
    assert!(head.waiting);
    // Restoring the current save again changes nothing.
    assert_eq!(
        d.wait(d.core().restore_save(head.id)).unwrap(),
        RestoreResult::AlreadyCurrent
    );

    // Pin: kept whatever the retention; RomM 5.4 has no pin of its own.
    let replaced = h.slots[0]
        .versions
        .iter()
        .find(|v| v.source == SaveSource::Session && !v.is_head)
        .unwrap()
        .id;
    let pin = d.wait(d.core().pin_save(replaced, true)).unwrap();
    assert!(pin.changed && pin.server.is_none(), "{pin:?}");
    let h = d.core().save_history(game).unwrap();
    let pinned = h.slots[0]
        .versions
        .iter()
        .find(|v| v.id == replaced)
        .unwrap();
    assert!(pinned.pinned);
    assert_eq!(pinned.retention, Retention::Kept(KeepReason::Pinned));

    // Export: a file named after the game and slot, with the save's bytes.
    let out = tmp.path().join("exports");
    let path = d.wait(d.core().export_save(replaced, out.clone())).unwrap();
    assert!(path.starts_with(&out));
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.contains(" - autosave - "), "{name}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), second);

    // Activity: both sessions, in this week's bucket.
    let a = d.core().game_activity(game, 60, 12).unwrap();
    assert_eq!(a.session_count, 2, "{a:?}");
    assert_eq!(a.sessions.len(), 2);
    assert!(
        a.sessions[0].started_at >= a.sessions[1].started_at,
        "newest first"
    );
    assert!(!a.sessions[0].player_name.is_empty());
    assert_eq!(a.minutes_all_devices, None, "the server never answered");
    let in_weeks: u32 = a.weeks.iter().map(|w| w.minutes).sum();
    assert_eq!(in_weeks, a.minutes_here);

    // Facts come from the mirror: the file name, and no server total.
    let f = d.core().game_facts(game).unwrap();
    assert_eq!(f.file_name, rom.fs_name);
    assert_eq!(f.playtime_total_minutes, None);
}
