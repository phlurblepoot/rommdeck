//! End to end against the testbed (`RD_TESTBED_54`, `RD_TESTBED_55`): two
//! devices, each a whole `Core` with its own data folder, share saves of one
//! game through RomM.
//!
//! 1. Device A pairs through the device flow (approved by the admin), which
//!    syncs the library; it downloads the game through the queue, plays (the
//!    dummy emulator writes a save), and the session end uploads it.
//! 2. Device B pairs and uses "Download and play": once installed, the core
//!    launches the game, and pre-launch sync pulls A's save, which is on disk
//!    before the dummy runs (its log proves it); B's change uploads. A's
//!    background sync then downloads it.
//! 3. Three rounds where both play offline (the server address is made
//!    unreachable across a restart), then reconnect: a conflict is detected
//!    and resolved with **Keep mine** (background), **Use theirs** (from the
//!    pre-launch prompt, then the game launches) and **Keep both**.
//! 4. Every version either device produced or received is in its vault.

#![cfg(target_os = "linux")]

mod common;

use std::time::Duration;

use common::*;
use rd_core::{ConflictAnswer, PlayResult, SyncBadge};
use rd_model::{ConflictContext, GameId, InstallState};

/// RomM timestamps have one-second resolution: let a second pass between
/// one device's sync and the other's.
fn tick() {
    std::thread::sleep(Duration::from_millis(1100));
}

fn assert_launched(r: PlayResult, who: &str) {
    assert!(
        matches!(r, PlayResult::Launched { .. }),
        "{who}: expected a launch, got {r:?}"
    );
}

/// The head of the game's save line on a device.
fn head_badge(d: &Device, game: GameId, slot: &str) -> SyncBadge {
    let badge = d
        .core()
        .game_saves(game)
        .unwrap()
        .into_iter()
        .find(|l| l.slot == slot)
        .map(|l| l.status)
        .unwrap_or(SyncBadge::None);
    if badge != SyncBadge::Synced {
        eprintln!("{}: {badge:?}, pending: {:?}", d.label, d.pending());
    }
    badge
}

fn one_conflict(d: &Device) -> rd_core::ConflictView {
    let open = d.core().pending_conflicts().unwrap();
    assert_eq!(open.len(), 1, "{}: {open:?}", d.label);
    open.into_iter().next().unwrap()
}

fn run(var: &str, server_kind: &str) {
    let Some(url) = testbed(var) else { return };
    let rt = tokio::runtime::Runtime::new().unwrap();
    let admin = rt.block_on(Admin::new(&url));
    let rom = rt.block_on(admin.rom(GAME_FILE));
    let game = rom.id;
    let tmp = tempfile::tempdir().unwrap();
    // Unique per run: the emulator's core id (the save label) and the slot.
    let core_id = unique("rdt");
    let slot = unique("rd-core-it-");
    eprintln!("{var}: game {} slot {slot} label {core_id}", game.0);
    let _revoke = RevokeTokens {
        url: url.clone(),
        tag: core_id.clone(),
    };

    let mut a = Device::new(
        tmp.path(),
        "a",
        &format!("rd-core-it A {core_id}"),
        &core_id,
    );
    let mut b = Device::new(
        tmp.path(),
        "b",
        &format!("rd-core-it B {core_id}"),
        &core_id,
    );

    // ---- 1. Device A: pair, sync the library, download, play, upload ------
    a.start();
    assert!(!a.core().status().paired);
    a.pair(&admin, &rt, &url);
    a.use_test_emulator();
    assert_eq!(a.library_game(GAME_FILE), game);
    let tile = a.core().game(game).unwrap().unwrap();
    assert_eq!(tile.game.install_state, InstallState::NotInstalled);
    assert!(!a.core().home().unwrap().platforms.is_empty());
    a.install(game);
    let roots = a.core().library_roots().unwrap();
    assert_eq!(roots.len(), 1);
    assert!(roots[0].used_by_games > 0, "{roots:?}");
    a.core().set_save_slot(game, Some(&slot)).unwrap();
    assert_eq!(
        a.core().game_player(game).unwrap().unwrap().player_id,
        format!("custom.rdtest:{core_id}")
    );
    assert_launched(a.play(game, "A1"), "A first play");
    assert_eq!(a.starts(), vec!["none"]);
    assert_eq!(a.save(&rom).as_deref(), Some(content(&["A1"]).as_str()));
    assert_eq!(
        head_badge(&a, game, &slot),
        SyncBadge::Synced,
        "A1 uploaded"
    );
    tick();

    // ---- 2. Device B: pair, "Download and play": pull before launch, upload --
    b.start();
    b.pair(&admin, &rt, &url);
    b.use_test_emulator();
    assert_eq!(b.library_game(GAME_FILE), game);
    b.core().set_save_slot(game, Some(&slot)).unwrap();
    assert_ne!(a.core().device_id(), b.core().device_id());
    b.download_and_play(game, "B1");
    assert_eq!(
        b.starts(),
        vec!["A1|"],
        "A's save was on disk before B's emulator started"
    );
    let ab1 = content(&["A1", "B1"]);
    assert_eq!(b.save(&rom).as_deref(), Some(ab1.as_str()));
    assert_eq!(
        head_badge(&b, game, &slot),
        SyncBadge::Synced,
        "B1 uploaded"
    );
    tick();
    // A's background sync follows.
    let reports = a.core().block_on(a.core().sync_now()).unwrap();
    assert!(
        reports
            .iter()
            .any(|r| r.game == game && r.transfer == rd_sync::Transfer::Downloaded),
        "{reports:?}"
    );
    assert_eq!(a.save(&rom).as_deref(), Some(ab1.as_str()));
    tick();

    // ---- 3a. Both offline; B reconnects first; A keeps its own ------------
    a.restart_at(OFFLINE_URL);
    assert!(!a.core().status().online);
    assert_launched(a.play(game, "A2"), "A offline");
    b.restart_at(OFFLINE_URL);
    assert_launched(b.play(game, "B2"), "B offline");
    assert_eq!(head_badge(&a, game, &slot), SyncBadge::Offline);
    assert_eq!(head_badge(&b, game, &slot), SyncBadge::Offline);
    b.restart_at(&url);
    assert!(b.core().status().online);
    assert_eq!(
        head_badge(&b, game, &slot),
        SyncBadge::Synced,
        "B2 uploaded"
    );
    tick();
    a.restart_at(&url);
    let conflict = one_conflict(&a);
    assert_eq!(conflict.context, ConflictContext::Background);
    assert_eq!(
        (conflict.game_id, conflict.slot.as_str()),
        (game, slot.as_str())
    );
    assert_eq!(head_badge(&a, game, &slot), SyncBadge::Conflict);
    let badge = a
        .core()
        .block_on(
            a.core()
                .resolve_conflict(conflict.id, ConflictAnswer::KeepMine),
        )
        .unwrap();
    assert_eq!(badge, SyncBadge::Synced);
    assert!(a.core().pending_conflicts().unwrap().is_empty());
    let a2 = content(&["A1", "B1", "A2"]);
    assert_eq!(a.save(&rom).as_deref(), Some(a2.as_str()));
    tick();
    b.core().block_on(b.core().sync_now()).unwrap();
    assert_eq!(
        b.save(&rom).as_deref(),
        Some(a2.as_str()),
        "B follows A's choice"
    );
    tick();

    // ---- 3b. Both offline; A reconnects first; B uses theirs at launch -----
    a.restart_at(OFFLINE_URL);
    assert_launched(a.play(game, "A3"), "A offline");
    b.restart_at(OFFLINE_URL);
    assert_launched(b.play(game, "B3"), "B offline");
    a.restart_at(&url);
    assert_eq!(
        head_badge(&a, game, &slot),
        SyncBadge::Synced,
        "A3 uploaded"
    );
    tick();
    b.restart_at(&url);
    // The conflict was found in the background; pressing Play asks about it.
    let PlayResult::Conflict { conflict } = b.play(game, "B4") else {
        panic!("B: expected the pre-launch conflict prompt")
    };
    assert_eq!(conflict.slot, slot);
    assert_eq!(conflict.local.device.as_deref(), Some(b.label.as_str()));
    assert!(conflict.server.device.is_some(), "{conflict:?}");
    b.next_line("B4");
    let r = b
        .core()
        .block_on(
            b.core()
                .resolve_and_play(conflict.id, ConflictAnswer::UseTheirs),
        )
        .unwrap();
    assert_launched(r, "B after Use theirs");
    assert!(b.core().block_on(b.core().wait_until_idle(WAIT)));
    assert_eq!(
        b.starts().last().map(String::as_str),
        Some("A1|B1|A2|A3|"),
        "A's save was on disk when B's game started"
    );
    let b4 = content(&["A1", "B1", "A2", "A3", "B4"]);
    assert_eq!(b.save(&rom).as_deref(), Some(b4.as_str()));
    assert_eq!(
        head_badge(&b, game, &slot),
        SyncBadge::Synced,
        "B4 uploaded"
    );
    assert!(b.core().pending_conflicts().unwrap().is_empty());
    tick();
    a.core().block_on(a.core().sync_now()).unwrap();
    assert_eq!(a.save(&rom).as_deref(), Some(b4.as_str()));
    tick();

    // ---- 3c. Both offline; B reconnects first; A keeps both ----------------
    b.restart_at(OFFLINE_URL);
    assert_launched(b.play(game, "B5"), "B offline");
    a.restart_at(OFFLINE_URL);
    assert_launched(a.play(game, "A4"), "A offline");
    b.restart_at(&url);
    assert_eq!(
        head_badge(&b, game, &slot),
        SyncBadge::Synced,
        "B5 uploaded"
    );
    tick();
    a.restart_at(&url);
    let conflict = one_conflict(&a);
    a.core()
        .block_on(
            a.core()
                .resolve_conflict(conflict.id, ConflictAnswer::KeepBoth),
        )
        .unwrap();
    assert!(a.core().pending_conflicts().unwrap().is_empty());
    let b5 = content(&["A1", "B1", "A2", "A3", "B4", "B5"]);
    let a4 = content(&["A1", "B1", "A2", "A3", "B4", "A4"]);
    assert_eq!(
        a.save(&rom).as_deref(),
        Some(b5.as_str()),
        "the server's version is the head here"
    );
    let slots = a.vault_slots(game);
    assert_eq!(
        slots.len(),
        2,
        "A's version moved to its own playthrough: {slots:?}"
    );
    assert!(slots.contains(&slot));
    let other = slots.iter().find(|s| **s != slot).unwrap();
    let lines = a.core().game_saves(game).unwrap();
    let kept = lines.iter().find(|l| &l.slot == other).unwrap();
    assert!(
        kept.versions.iter().any(|v| v.is_head && v.on_server),
        "the kept playthrough is on the server: {kept:?}"
    );
    tick();
    b.core().block_on(b.core().sync_now()).unwrap();
    assert_eq!(b.save(&rom).as_deref(), Some(b5.as_str()));
    assert!(b.core().pending_conflicts().unwrap().is_empty());

    // ---- 4. Every version is kept --------------------------------------------
    let a_vault = a.vault_hashes(game);
    for (what, text) in [
        ("A1", content(&["A1"])),
        ("A1+B1", ab1.clone()),
        ("A2", a2.clone()),
        ("A3", content(&["A1", "B1", "A2", "A3"])),
        ("B4", b4.clone()),
        ("A4 (kept as its own playthrough)", a4.clone()),
        ("B5", b5.clone()),
    ] {
        assert!(a_vault.contains(&hash(&text)), "A's vault lacks {what}");
    }
    let b_vault = b.vault_hashes(game);
    for (what, text) in [
        ("A1", content(&["A1"])),
        ("B1", ab1),
        ("B2 (lost to Keep mine)", content(&["A1", "B1", "B2"])),
        ("A2", a2),
        (
            "B3 (lost to Use theirs)",
            content(&["A1", "B1", "A2", "B3"]),
        ),
        ("A3", content(&["A1", "B1", "A2", "A3"])),
        ("B4", b4),
        ("B5", b5),
    ] {
        assert!(b_vault.contains(&hash(&text)), "B's vault lacks {what}");
    }

    // The 5.4 path (slots and negotiate) or the 5.5 one (channels and snapshots).
    assert_eq!(a.ledger_kinds(game), vec![server_kind.to_owned()]);
    assert_eq!(b.ledger_kinds(game), vec![server_kind.to_owned()]);
    // Play time went up for every kept session.
    for d in [&a, &b] {
        let (kept, uploaded) = d.play_sessions();
        assert!(kept >= 4, "{}: {kept} sessions", d.label);
        assert_eq!(
            kept, uploaded,
            "{}: play sessions left in the outbox",
            d.label
        );
    }

    a.stop();
    b.stop();
}

#[test]
#[ignore = "needs testbed"]
fn two_devices_share_saves_54() {
    run("RD_TESTBED_54", "slot");
}

#[test]
#[ignore = "needs testbed"]
fn two_devices_share_saves_55() {
    run("RD_TESTBED_55", "channel");
}
