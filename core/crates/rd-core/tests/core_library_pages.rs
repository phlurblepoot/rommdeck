//! The Library pages' queries on a paired core with a synthetic mirror (no
//! server needed): folders with counts, collections (regular and smart)
//! with their games, the jump index of a list, the rows layout's rows, and
//! the details pane's summary.

#![cfg(target_os = "linux")]

mod common;

use common::*;
use rd_core::LibrarySort;
use rd_core::home::SmartFolder;
use rd_core::library_pages::{FolderKind, JumpKind, RowKind};
use rd_core::{GameQuery, SyncBadge};
use rd_db::rusqlite::Connection;
use rd_model::GameId;

/// Two platforms and seven invented games with genres. Played: 3, 1.
/// Favourite: 2. Collection 11 "Couch co-op" (regular): 2 and 5; smart
/// collection 11 "Short games": 4, 6 and 7 (the ids overlap on purpose).
fn seed(conn: &Connection) {
    conn.execute_batch(
        r#"INSERT INTO platform (server_id, id, slug, fs_slug, name) VALUES
            (1, 1, 'nes', 'nes', 'NES'), (1, 2, 'snes', 'snes', 'Super Nintendo');
         INSERT INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext, created_at,
                           genres, summary, release_date) VALUES
            (1, 1, 1, 'Lantern Keep', 'lantern keep', 'a.nes', 'a', '2026-01-01T00:00:00.000000Z',
             '["Adventure","RPG"]', 'Light the lanterns.', 631152000000),
            (1, 2, 1, 'Pixel Racer', 'pixel racer', 'b.nes', 'b', '2026-02-02T00:00:00.000000Z',
             '["Racing"]', NULL, NULL),
            (1, 3, 2, 'Harbor Lights', 'harbor lights', 'c.sfc', 'c', '2026-03-03T00:00:00.000000Z',
             '["Adventure"]', NULL, NULL),
            (1, 4, 2, 'Arcade Night', 'arcade night', 'd.sfc', 'd', '2026-03-04T00:00:00.000000Z',
             '["Racing","Action"]', NULL, NULL),
            (1, 5, 2, 'Ember Saga', 'ember saga', 'e.sfc', 'e', '2026-03-05T00:00:00.000000Z',
             '["RPG"]', NULL, NULL),
            (1, 6, 2, '1942 Skies', '1942 skies', 'f.sfc', 'f', '2026-03-06T00:00:00.000000Z',
             '["Action"]', NULL, NULL),
            (1, 7, 2, 'Aqua Run', 'aqua run', 'g.sfc', 'g', '2026-03-07T00:00:00.000000Z',
             '["Action","Racing"]', NULL, NULL);
         INSERT INTO game_user (server_id, game_id, last_played) VALUES
            (1, 3, '2026-11-30T10:00:00.000000Z'), (1, 1, '2026-10-29T10:00:00.000000Z');
         INSERT INTO collection (server_id, kind, id, name, description, is_favorite) VALUES
            (1, 'regular', 10, 'Favourites', NULL, 1),
            (1, 'regular', 11, 'Couch co-op', 'Two players, one sofa.', 0),
            (1, 'regular', 12, 'Empty shelf', NULL, 0),
            (1, 'smart', 11, 'Short games', NULL, 0);
         INSERT INTO collection_game (server_id, kind, collection_id, game_id) VALUES
            (1, 'regular', 10, 2), (1, 'regular', 11, 2), (1, 'regular', 11, 5),
            (1, 'smart', 11, 4), (1, 'smart', 11, 6), (1, 'smart', 11, 7);
         UPDATE server SET last_full_sync_at = '2026-11-30T12:00:00Z';"#,
    )
    .unwrap();
}

fn started(tmp: &std::path::Path) -> Device {
    let mut d = Device::new(tmp, "d", "library device", "rdtlib");
    d.seed_paired(OFFLINE_URL, "5.4.1");
    seed(&d.open_db());
    d.start();
    d.open_db()
        .execute_batch(
            "INSERT OR REPLACE INTO install (server_id, game_id, state) VALUES
                (1, 3, 'installed'), (1, 5, 'installed');",
        )
        .unwrap();
    d
}

fn ids(d: &Device, q: &GameQuery) -> Vec<i64> {
    d.core()
        .games(q, 0, 100)
        .unwrap()
        .1
        .iter()
        .map(|t| t.game.id)
        .collect()
}

#[test]
fn folders_list_smart_folders_and_collections_with_counts() {
    let tmp = tempfile::tempdir().unwrap();
    let d = started(tmp.path());
    let folders = d.core().library_folders().unwrap();
    let smart: Vec<(FolderKind, u32)> = folders.smart.iter().map(|f| (f.kind, f.count)).collect();
    assert_eq!(
        smart,
        vec![
            (FolderKind::AllGames, 7),
            (FolderKind::Smart(SmartFolder::ContinuePlaying), 2),
            (FolderKind::Smart(SmartFolder::Favorites), 1),
            (FolderKind::Smart(SmartFolder::RecentlyAdded), 7),
            (FolderKind::Smart(SmartFolder::Installed), 2),
            (FolderKind::Smart(SmartFolder::NeverPlayed), 5),
        ]
    );
    assert!(
        folders
            .smart
            .iter()
            .all(|f| f.name.is_none() && f.color.is_none())
    );

    // Regular first, then smart; the empty one and the favourites
    // collection (shown as the Favourites smart folder) are left out.
    let collections: Vec<(FolderKind, Option<&str>, u32)> = folders
        .collections
        .iter()
        .map(|c| (c.kind, c.name.as_deref(), c.count))
        .collect();
    assert_eq!(
        collections,
        vec![
            (
                FolderKind::Collection {
                    id: 11,
                    smart: false
                },
                Some("Couch co-op"),
                2
            ),
            (
                FolderKind::Collection {
                    id: 11,
                    smart: true
                },
                Some("Short games"),
                3
            ),
        ]
    );
    let couch = &folders.collections[0];
    assert_eq!(couch.description.as_deref(), Some("Two players, one sofa."));
    assert!(couch.color.is_some());
    // Each opens its own games: the ids overlap, the kinds do not.
    assert_eq!(ids(&d, &couch.query), vec![5, 2]);
    assert_eq!(ids(&d, &folders.collections[1].query), vec![6, 7, 4]);
}

#[test]
fn jump_index_follows_the_sort() {
    let tmp = tempfile::tempdir().unwrap();
    let d = started(tmp.path());
    let core = d.core();
    let by_name = core.library_jump_index(&GameQuery::default()).unwrap();
    assert_eq!(by_name.kind, JumpKind::Letter);
    assert_eq!(by_name.total, 7);
    let runs: Vec<(&str, u32, u32)> = by_name
        .jumps
        .iter()
        .map(|j| (j.key.as_str(), j.offset, j.count))
        .collect();
    // 1942 Skies, Aqua Run, Arcade Night, Ember Saga, Harbor Lights,
    // Lantern Keep, Pixel Racer.
    assert_eq!(
        runs,
        vec![
            ("#", 0, 1),
            ("A", 1, 2),
            ("E", 3, 1),
            ("H", 4, 1),
            ("L", 5, 1),
            ("P", 6, 1)
        ]
    );
    let reversed = core
        .library_jump_index(&GameQuery {
            reverse: true,
            ..GameQuery::default()
        })
        .unwrap();
    assert_eq!(reversed.jumps.first().map(|j| j.key.as_str()), Some("P"));

    let played = core
        .library_jump_index(&GameQuery {
            sort: LibrarySort::LastPlayed,
            ..GameQuery::default()
        })
        .unwrap();
    assert_eq!(played.kind, JumpKind::Month);
    let months: Vec<(&str, u32)> = played
        .jumps
        .iter()
        .map(|j| (j.key.as_str(), j.count))
        .collect();
    assert_eq!(months, vec![("2026-11", 1), ("2026-10", 1), ("", 5)]);

    let years = core
        .library_jump_index(&GameQuery {
            sort: LibrarySort::ReleaseDate,
            platform_id: Some(1),
            ..GameQuery::default()
        })
        .unwrap();
    assert_eq!(years.kind, JumpKind::Year);
    assert_eq!(
        years
            .jumps
            .iter()
            .map(|j| j.key.as_str())
            .collect::<Vec<_>>(),
        vec!["1990", ""]
    );
}

#[test]
fn rows_come_from_the_page_and_list_their_games() {
    let tmp = tempfile::tempdir().unwrap();
    let d = started(tmp.path());
    let core = d.core();
    let snes = GameQuery {
        platform_id: Some(2),
        ..GameQuery::default()
    };
    let rows = core.library_rows(&snes).unwrap();
    let shape: Vec<(RowKind, u32)> = rows.iter().map(|r| (r.kind.clone(), r.total)).collect();
    assert_eq!(
        shape,
        vec![
            (RowKind::ContinuePlaying, 1),
            (RowKind::Installed, 2),
            (RowKind::Genre("Action".into()), 3),
            (RowKind::Genre("Racing".into()), 2),
            (RowKind::RecentlyAdded, 5),
            (RowKind::All, 5),
        ],
        "Adventure and RPG have one SNES game each: no rows"
    );
    for r in &rows {
        assert_eq!(ids(&d, &r.query).len() as u32, r.total, "{:?}", r.kind);
    }
    let action = rows
        .iter()
        .find(|r| r.kind == RowKind::Genre("Action".into()))
        .unwrap();
    assert_eq!(ids(&d, &action.query), vec![6, 7, 4]);
    let added = rows
        .iter()
        .find(|r| r.kind == RowKind::RecentlyAdded)
        .unwrap();
    assert_eq!(ids(&d, &added.query), vec![7, 6, 5, 4, 3]);
}

#[test]
fn summaries_come_from_the_mirror() {
    let tmp = tempfile::tempdir().unwrap();
    let d = started(tmp.path());
    let core = d.core();
    let s = core.game_summary(GameId(1)).unwrap();
    assert_eq!(s.tile.game.name, "Lantern Keep");
    assert_eq!(s.summary.as_deref(), Some("Light the lanterns."));
    assert_eq!(s.genres, vec!["Adventure", "RPG"]);
    assert_eq!(s.release_year, Some(1990));
    assert_eq!((s.playtime_minutes, s.save_slots), (0, 0));
    assert_eq!(s.save, SyncBadge::None);
    assert_eq!(s.last_synced, None);
    let none = core.game_summary(GameId(2)).unwrap();
    assert_eq!(none.summary, None);
    assert!(core.game_summary(GameId(99)).is_err());
}
