//! The core with its server unreachable (no testbed needed): the launch
//! pipeline's outcomes, the session events the UI relies on, the session-end
//! save work, and crash recovery at start-up.

#![cfg(target_os = "linux")]

mod common;

use std::time::Duration;

use common::*;
use rd_core::{CoreEvent, LaunchError, Notice, NoticeLevel, PlayResult, SyncBadge};
use rd_db::rusqlite::params;
use tokio::sync::broadcast::Receiver;

fn drain(rx: &mut Receiver<CoreEvent>) -> Vec<CoreEvent> {
    let mut out = Vec::new();
    while let Ok(e) = rx.try_recv() {
        out.push(e);
    }
    out
}

/// The session events in `events`, in order.
fn sessions(events: &[CoreEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            CoreEvent::SessionStarted { game } => Some(format!("started {}", game.0)),
            CoreEvent::SessionEnded { game } => Some(format!("ended {}", game.0)),
            _ => None,
        })
        .collect()
}

fn badge(d: &Device, game: rd_model::GameId) -> SyncBadge {
    d.core().game_saves(game).unwrap()[0].status
}

#[test]
fn offline_launches_end_sessions_and_keep_saves() {
    let tmp = tempfile::tempdir().unwrap();
    let rom = fake_rom();
    let game = rom.id;
    let mut d = Device::new(tmp.path(), "d", "offline device", "rdtoffline");
    d.seed_paired(OFFLINE_URL, "5.4.1");
    d.start();
    let status = d.core().status();
    assert!(status.paired && !status.online, "{status:?}");
    assert_eq!(status.server_version.as_deref(), Some("5.4.1"));
    d.seed_install(&rom);
    assert_eq!(
        d.core().game_player(game).unwrap().unwrap().player_id,
        "custom.rdtest:rdtoffline"
    );

    // Plays on the local save; the session's save is kept, waiting to sync.
    let mut rx = d.core().subscribe();
    assert!(matches!(d.play(game, "X1"), PlayResult::Launched { .. }));
    assert_eq!(d.save(&rom).as_deref(), Some("X1\n"));
    assert_eq!(d.starts(), vec!["none"]);
    let events = drain(&mut rx);
    assert_eq!(sessions(&events), vec!["started 12", "ended 12"]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            CoreEvent::Notice {
                level: NoticeLevel::Info,
                notice: Notice::SavedOffline
            }
        )),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, CoreEvent::SyncChanged { game: Some(g) } if *g == game))
    );
    assert_eq!(badge(&d, game), SyncBadge::Offline);
    assert!(d.vault_hashes(game).contains(&hash("X1\n")));
    assert!(d.core().running_games().is_empty());
    let reason = |d: &Device| -> String {
        d.open_db()
            .query_row(
                "SELECT end_reason FROM play_session ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap()
    };
    assert_eq!(reason(&d), "exited", "short, but it wrote a save: kept");

    // A short session that wrote nothing is discarded (design 04 §4.7).
    assert!(matches!(d.play(game, ""), PlayResult::Launched { .. }));
    assert_eq!(d.save(&rom).as_deref(), Some("X1\n"));
    assert_eq!(reason(&d), "discarded");
    assert_eq!(sessions(&drain(&mut rx)), vec!["started 12", "ended 12"]);

    // A launch that fails after the session started still ends it.
    let broken = d.dir.join("emu/not-executable");
    std::fs::write(&broken, "#!/bin/sh\n").unwrap();
    d.core()
        .set_emulator_location("custom.rdtest", broken.to_str().unwrap())
        .unwrap();
    let r = d.play(game, "never");
    assert!(
        matches!(
            r,
            PlayResult::Error {
                error: LaunchError::StartFailed { .. }
            }
        ),
        "{r:?}"
    );
    assert_eq!(sessions(&drain(&mut rx)), vec!["started 12", "ended 12"]);

    // No player installed.
    d.core().set_emulator_location("custom.rdtest", "").unwrap();
    assert_eq!(
        d.play(game, "never"),
        PlayResult::NeedsEmulator {
            platform_name: "Super Nintendo (test)".into()
        }
    );
    // The emulator is back, but the game's file is gone.
    d.core()
        .set_emulator_location("custom.rdtest", d.script().to_str().unwrap())
        .unwrap();
    let rom_file = d.dir.join("library/snes").join(&rom.fs_name);
    std::fs::rename(&rom_file, rom_file.with_extension("moved")).unwrap();
    assert_eq!(d.play(game, "never"), PlayResult::NeedsDownload);
    std::fs::rename(rom_file.with_extension("moved"), &rom_file).unwrap();
    assert!(sessions(&drain(&mut rx)).is_empty());
    assert_eq!(d.save(&rom).as_deref(), Some("X1\n"), "nothing else ran");

    // RommDeck is killed while a game runs: the game wrote its save, and the
    // session row is still open. The next start recovers it.
    d.stop();
    std::fs::write(d.save_path(&rom), "X1\nX2\n").unwrap();
    let conn = d.open_db();
    let now = chrono::Utc::now();
    let ts =
        |t: chrono::DateTime<chrono::Utc>| t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    conn.execute(
        "INSERT INTO play_session (server_id, game_id, player_id, process_ref, started_at, last_seen_at)
         VALUES (1, ?1, 'custom.rdtest:rdtoffline', '999999', ?2, ?3)",
        params![
            game.0,
            ts(now - chrono::Duration::minutes(5)),
            ts(now - chrono::Duration::minutes(1))
        ],
    )
    .unwrap();
    let crashed = conn.last_insert_rowid();
    drop(conn);
    d.start();
    let (reason, done, duration): (String, bool, i64) = d
        .open_db()
        .query_row(
            "SELECT end_reason, save_work_done, duration_ms FROM play_session WHERE id = ?1",
            [crashed],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!((reason.as_str(), done), ("recovered", true));
    assert!(
        (Duration::from_secs(230).as_millis() as i64..=Duration::from_secs(250).as_millis() as i64)
            .contains(&duration),
        "timed from the last heartbeat: {duration} ms"
    );
    let source: String = d
        .open_db()
        .query_row(
            "SELECT source FROM save_version WHERE content_hash = ?1",
            [hash("X1\nX2\n")],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(source, "session", "the crashed session's save was cached");
    assert_eq!(badge(&d, game), SyncBadge::Offline);
    d.stop();
}
