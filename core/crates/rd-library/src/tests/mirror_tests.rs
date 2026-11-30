//! Upserts, watermarks and the removal rules, straight against the database.

use std::collections::{BTreeSet, HashSet};

use chrono::{TimeZone, Utc};
use rd_model::{GameId, InstallState};
use rd_romm::{Collection, Platform};
use rusqlite::params;
use serde_json::{Value, json};

use super::{SERVER, db, rom};
use crate::mirror::{self, Change, RemovalPlan};
use crate::{install, query};

const PAGE_54: &str = include_str!("../../../rd-romm/tests/fixtures/5.4.1/roms_page.json");
const PAGE_55: &str = include_str!("../../../rd-romm/tests/fixtures/5.5.0-beta.1/roms_page.json");
const TWIN_55: &str =
    include_str!("../../../rd-romm/tests/fixtures/5.5.0-beta.1/rom_detail_multi_file.json");
const PLATFORMS_55: &str =
    include_str!("../../../rd-romm/tests/fixtures/5.5.0-beta.1/platforms.json");
const COLLECTIONS_55: &str =
    include_str!("../../../rd-romm/tests/fixtures/5.5.0-beta.1/collections.json");

fn fixture_roms(page: &str) -> Vec<rd_romm::Rom> {
    let v: Value = serde_json::from_str(page).unwrap();
    serde_json::from_value(v["items"].clone()).unwrap()
}

#[test]
fn recorded_pages_from_both_versions_load_into_the_mirror() {
    for page in [PAGE_54, PAGE_55] {
        let db = db();
        let conn = db.lock().unwrap();
        let platforms: Vec<Platform> = serde_json::from_str(PLATFORMS_55).unwrap();
        for p in &platforms {
            mirror::upsert_platform(&conn, SERVER, p).unwrap();
        }
        let roms = fixture_roms(page);
        assert_eq!(roms.len(), 13);
        for r in &roms {
            assert_eq!(
                mirror::upsert_game(&conn, SERVER, r, true).unwrap(),
                Change::Added
            );
        }
        let (total, _) = query::games(&conn, SERVER, &Default::default(), 0, 100).unwrap();
        assert_eq!(total, 13);
        let platforms = query::platforms(&conn, SERVER).unwrap();
        assert_eq!(platforms.len(), 7);
        assert_eq!(platforms.iter().map(|p| p.game_count).sum::<u32>(), 13);
        // The real per-user records came along; placeholders did not.
        let users: i64 = conn
            .query_row("SELECT COUNT(*) FROM game_user", [], |r| r.get(0))
            .unwrap();
        let real = roms
            .iter()
            .filter(|r| r.rom_user.as_ref().is_some_and(|u| !u.is_placeholder()))
            .count() as i64;
        assert_eq!(users, real);
        assert!(real > 0);
    }
}

#[test]
fn upsert_game_writes_files_user_data_and_search() {
    let db = db();
    let conn = db.lock().unwrap();
    let twin = rom(serde_json::from_str(TWIN_55).unwrap());
    assert_eq!(
        mirror::upsert_game(&conn, SERVER, &twin, true).unwrap(),
        Change::Added
    );

    let (name, sort, fs, multi, updated, created): (String, String, String, bool, String, String) =
        conn.query_row(
            "SELECT name, sort_name, fs_name_no_ext, has_multiple_files, updated_at, created_at
             FROM game WHERE id = 10",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(
        (name.as_str(), sort.as_str(), fs.as_str(), multi),
        ("Twin Discs", "twin discs", "Twin Discs (USA)", true)
    );
    assert_eq!(updated, "2026-11-30T17:43:49.000000Z");
    assert_eq!(created, updated);

    // A platform row exists even though /platforms was never stored.
    let platform: String = conn
        .query_row("SELECT slug FROM platform WHERE id = 6", [], |r| r.get(0))
        .unwrap();
    assert_eq!(platform, "psx");

    let files = query::game_files(&conn, SERVER, GameId(10)).unwrap();
    assert_eq!(
        files
            .iter()
            .map(|f| f.rel_path.as_str())
            .collect::<Vec<_>>(),
        vec![
            "Twin Discs (USA) (Disc 1).bin",
            "Twin Discs (USA) (Disc 1).cue",
            "Twin Discs (USA) (Disc 2).bin",
            "Twin Discs (USA) (Disc 2).cue",
        ]
    );
    assert!(files.iter().all(|f| f.is_game_content && f.sha1.is_some()));

    // The placeholder rom_user (id -1) is not stored.
    let users: i64 = conn
        .query_row("SELECT COUNT(*) FROM game_user", [], |r| r.get(0))
        .unwrap();
    assert_eq!(users, 0);

    // Search finds it by title prefix, file name and platform.
    for q in ["twin", "TWIN dis", "Twin Discs (USA)", "psx"] {
        let found = query::games(
            &conn,
            SERVER,
            &query::GameQuery {
                search: Some(q.into()),
                ..Default::default()
            },
            0,
            10,
        )
        .unwrap();
        assert_eq!(found.0, 1, "{q}");
    }

    // Same updated_at: unchanged. Newer: updated, and the files are replaced.
    assert_eq!(
        mirror::upsert_game(&conn, SERVER, &twin, true).unwrap(),
        Change::Unchanged
    );
    let mut newer = twin.clone();
    newer.updated_at = Some(Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap());
    newer.files.truncate(2);
    newer.name = Some("Twin Discs Remix".into());
    assert_eq!(
        mirror::upsert_game(&conn, SERVER, &newer, true).unwrap(),
        Change::Updated
    );
    assert_eq!(
        query::game_files(&conn, SERVER, GameId(10)).unwrap().len(),
        2
    );
    let fts_rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM game_fts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fts_rows, 1, "one search row per game");
    let hit = query::games(
        &conn,
        SERVER,
        &query::GameQuery {
            search: Some("remix".into()),
            ..Default::default()
        },
        0,
        10,
    )
    .unwrap();
    assert_eq!(hit.0, 1);

    // A list call without files keeps the stored files.
    assert_eq!(
        mirror::upsert_game(&conn, SERVER, &newer, false).unwrap(),
        Change::Unchanged
    );
    assert_eq!(
        query::game_files(&conn, SERVER, GameId(10)).unwrap().len(),
        2
    );
}

#[test]
fn watermarks_only_move_forward() {
    let db = db();
    let conn = db.lock().unwrap();
    let t1 = Utc.with_ymd_and_hms(2026, 11, 30, 17, 43, 41).unwrap();
    let t2 = t1 + chrono::Duration::seconds(5);
    assert_eq!(
        mirror::watermark(&conn, SERVER, mirror::WM_ROMS).unwrap(),
        None
    );
    mirror::bump_watermark(&conn, SERVER, mirror::WM_ROMS, None).unwrap();
    assert_eq!(
        mirror::watermark(&conn, SERVER, mirror::WM_ROMS).unwrap(),
        None
    );
    mirror::bump_watermark(&conn, SERVER, mirror::WM_ROMS, Some(t2)).unwrap();
    mirror::bump_watermark(&conn, SERVER, mirror::WM_ROMS, Some(t1)).unwrap();
    assert_eq!(
        mirror::watermark(&conn, SERVER, mirror::WM_ROMS).unwrap(),
        Some(t2)
    );
    assert_eq!(
        mirror::watermark(&conn, SERVER, mirror::WM_PLATFORMS).unwrap(),
        None
    );
    assert_eq!(
        mirror::max_ts([&Some(t1), &None, &Some(t2)]),
        Some(t2),
        "the newest server time"
    );
}

#[test]
fn removal_plan_follows_the_safety_rules() {
    let set = |ids: &[i64]| ids.iter().copied().collect::<BTreeSet<_>>();
    let remote = |ids: &[i64]| ids.iter().copied().collect::<HashSet<_>>();
    let ten: Vec<i64> = (1..=10).collect();
    type Case = (&'static str, BTreeSet<i64>, HashSet<i64>, bool, RemovalPlan);
    let cases: Vec<Case> = vec![
        (
            "nothing gone",
            set(&ten),
            remote(&ten),
            false,
            RemovalPlan::Nothing,
        ),
        (
            "new on server only",
            set(&[1]),
            remote(&[1, 2]),
            false,
            RemovalPlan::Nothing,
        ),
        (
            "empty mirror",
            set(&[]),
            remote(&[]),
            false,
            RemovalPlan::Nothing,
        ),
        (
            "20% exactly is fine",
            set(&ten),
            remote(&ten[2..]),
            false,
            RemovalPlan::Apply(vec![1, 2]),
        ),
        (
            "over 20% is held",
            set(&ten),
            remote(&ten[3..]),
            false,
            RemovalPlan::Hold(vec![1, 2, 3]),
        ),
        (
            "everything gone is held",
            set(&ten),
            remote(&[]),
            false,
            RemovalPlan::Hold(ten.clone()),
        ),
        (
            "confirmed",
            set(&ten),
            remote(&[]),
            true,
            RemovalPlan::Apply(ten.clone()),
        ),
        (
            "one of one is held",
            set(&[7]),
            remote(&[]),
            false,
            RemovalPlan::Hold(vec![7]),
        ),
    ];
    for (name, local, server, allow, want) in cases {
        assert_eq!(
            mirror::plan_removals(&local, &server, allow),
            want,
            "{name}"
        );
    }
}

#[test]
fn removed_installed_games_become_orphaned_and_come_back() {
    let db = db();
    let conn = db.lock().unwrap();
    let roms = fixture_roms(PAGE_55);
    for r in &roms {
        mirror::upsert_game(&conn, SERVER, r, true).unwrap();
    }
    conn.execute(
        "INSERT INTO install (server_id, game_id, state, files) VALUES (1, 1, 'installed', '[]'),
                                                                     (1, 2, 'queued', '[]')",
        [],
    )
    .unwrap();
    assert_eq!(
        mirror::mark_games_removed(&conn, SERVER, &[1, 2]).unwrap(),
        2
    );
    assert_eq!(
        mirror::mark_games_removed(&conn, SERVER, &[1]).unwrap(),
        0,
        "already removed"
    );
    let state = |game: i64| {
        install::get(&conn, SERVER, GameId(game))
            .unwrap()
            .unwrap()
            .state
    };
    assert_eq!(state(1), InstallState::Orphaned);
    assert_eq!(state(2), InstallState::Queued);
    assert!(!mirror::live_game_ids(&conn, SERVER).unwrap().contains(&1));

    // Orphaned games stay visible ("No longer on the server"); removed ones do not.
    let shown: Vec<i64> = query::games(&conn, SERVER, &Default::default(), 0, 100)
        .unwrap()
        .1
        .iter()
        .map(|g| g.id)
        .collect();
    assert!(shown.contains(&1) && !shown.contains(&2));

    // The server lists it again: back to installed.
    let again = roms.iter().find(|r| r.id.0 == 1).unwrap();
    assert_eq!(
        mirror::upsert_game(&conn, SERVER, again, true).unwrap(),
        Change::Added
    );
    assert_eq!(state(1), InstallState::Installed);
}

#[test]
fn collections_replace_membership_and_stand_in_favourites_give_way() {
    let db = db();
    let conn = db.lock().unwrap();
    let cols: Vec<Collection> = serde_json::from_str(COLLECTIONS_55).unwrap();
    assert_eq!(
        mirror::upsert_collection(&conn, SERVER, &cols[0]).unwrap(),
        Change::Added
    );
    let members = |kind: &str, id: i64| -> Vec<i64> {
        let mut stmt = conn
            .prepare(
                "SELECT game_id FROM collection_game WHERE server_id = 1 AND kind = ?1 AND collection_id = ?2 ORDER BY 1",
            )
            .unwrap();
        stmt.query_map(params![kind, id], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    assert_eq!(members("regular", 3), vec![1, 10]);
    let mut changed = cols[0].clone();
    changed.rom_ids = vec![GameId(10)];
    changed.updated_at = Some(Utc::now());
    assert_eq!(
        mirror::upsert_collection(&conn, SERVER, &changed).unwrap(),
        Change::Updated
    );
    assert_eq!(members("regular", 3), vec![10]);

    // Favouriting without a known favourites collection uses the stand-in…
    mirror::set_local_favorite(&conn, SERVER, 5, true).unwrap();
    assert_eq!(members("regular", mirror::LOCAL_FAVORITES_ID), vec![5]);
    // …which disappears once the server's own favourites collection is stored.
    let fav: Collection = serde_json::from_value(json!({
        "id": 9, "name": "Favourites", "is_favorite": true, "rom_ids": [7],
        "owner_username": "admin", "user_id": 1
    }))
    .unwrap();
    mirror::upsert_collection(&conn, SERVER, &fav).unwrap();
    assert!(members("regular", mirror::LOCAL_FAVORITES_ID).is_empty());
    assert_eq!(
        mirror::favorite_collection_ids(&conn, SERVER).unwrap(),
        vec![9]
    );
    // Someone else's public favourites are not ours.
    let theirs: Collection = serde_json::from_value(json!({
        "id": 11, "name": "Favourites", "is_favorite": true, "is_public": true, "rom_ids": [1],
        "owner_username": "bob", "user_id": 2
    }))
    .unwrap();
    mirror::upsert_collection(&conn, SERVER, &theirs).unwrap();
    assert_eq!(
        mirror::favorite_collection_ids(&conn, SERVER).unwrap(),
        vec![9]
    );

    // Removal marks skip the stand-in and keep listed collections.
    let removed = mirror::mark_collections_removed(
        &conn,
        SERVER,
        mirror::KIND_REGULAR,
        &HashSet::from([3, 11]),
    )
    .unwrap();
    assert_eq!(removed, 1, "collection 9 is gone from the server");
}
