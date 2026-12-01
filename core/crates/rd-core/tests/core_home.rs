//! Home's commands on a paired core with a synthetic mirror (no server
//! needed): the first-run layout built from the library, what tiles show,
//! edits and undo, zoom, persistence across a restart, games removed from
//! RomM leaving the layout, reset, and the add picker.

#![cfg(target_os = "linux")]

mod common;

use common::*;
use rd_core::home::first_run::{self, FirstRunInput, PlatformFacts};
use rd_core::home::{
    Direction, EditOp, Grid, HomeLayoutView, ScrollMode, SizeClass, SmartFolder, TileContent,
    TileSize, TileView, WidgetKind, WidgetView,
};
use rd_core::{CoreError, LibrarySort};
use rd_db::rusqlite::Connection;

const CLASS: SizeClass = SizeClass::Handheld;

/// Three platforms and nine invented games. Played: 4 (newest), 1, 7, 3.
/// Favourite: 5. Collection 11 "Couch co-op": 2 and 8. (Installs are added
/// once the core runs: at start-up it marks installs without files missing.)
fn seed_library(conn: &Connection, synced: bool) {
    conn.execute_batch(
        "INSERT INTO platform (server_id, id, slug, fs_slug, name) VALUES
            (1, 1, 'nes', 'nes', 'NES'), (1, 2, 'snes', 'snes', 'Super Nintendo'),
            (1, 3, 'gb', 'gb', 'Game Boy');
         INSERT INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext, created_at) VALUES
            (1, 1, 1, 'Lantern Keep', 'lantern keep', 'Lantern Keep.nes', 'Lantern Keep', '2026-01-01T00:00:00.000000Z'),
            (1, 2, 1, 'Pixel Racer', 'pixel racer', 'Pixel Racer.nes', 'Pixel Racer', '2026-01-02T00:00:00.000000Z'),
            (1, 3, 2, 'Harbor Lights', 'harbor lights', 'Harbor Lights.sfc', 'Harbor Lights', '2026-01-03T00:00:00.000000Z'),
            (1, 4, 2, 'Sky Garden', 'sky garden', 'Sky Garden.sfc', 'Sky Garden', '2026-01-04T00:00:00.000000Z'),
            (1, 5, 2, 'Crystal Courier', 'crystal courier', 'Crystal Courier.sfc', 'Crystal Courier', '2026-01-05T00:00:00.000000Z'),
            (1, 6, 2, 'Ember Saga', 'ember saga', 'Ember Saga.sfc', 'Ember Saga', '2026-01-06T00:00:00.000000Z'),
            (1, 7, 3, 'Tiny Dungeon', 'tiny dungeon', 'Tiny Dungeon.gb', 'Tiny Dungeon', '2026-01-07T00:00:00.000000Z'),
            (1, 8, 3, 'Pocket Farm', 'pocket farm', 'Pocket Farm.gb', 'Pocket Farm', '2026-01-08T00:00:00.000000Z'),
            (1, 9, 3, 'Signal Lost', 'signal lost', 'Signal Lost.gb', 'Signal Lost', '2026-01-09T00:00:00.000000Z');
         INSERT INTO game_user (server_id, game_id, last_played) VALUES
            (1, 4, '2026-11-30T10:00:00.000000Z'), (1, 1, '2026-11-29T10:00:00.000000Z'),
            (1, 7, '2026-11-28T10:00:00.000000Z'), (1, 3, '2026-11-27T10:00:00.000000Z');
         INSERT INTO collection (server_id, kind, id, name, is_favorite) VALUES
            (1, 'regular', 10, 'Favourites', 1), (1, 'regular', 11, 'Couch co-op', 0);
         INSERT INTO collection_game (server_id, kind, collection_id, game_id) VALUES
            (1, 'regular', 10, 5), (1, 'regular', 11, 2), (1, 'regular', 11, 8);
         INSERT INTO game_fts (name, alternative_names, fs_name, companies, genres, platform, server_id, game_id)
            SELECT g.name, '', g.fs_name, '', '', p.name, g.server_id, g.id
            FROM game g JOIN platform p ON p.server_id = g.server_id AND p.id = g.platform_id;",
    )
    .unwrap();
    if synced {
        mark_synced(conn);
    }
}

fn mark_synced(conn: &Connection) {
    conn.execute(
        "UPDATE server SET last_full_sync_at = '2026-11-30T12:00:00Z'",
        [],
    )
    .unwrap();
}

fn stored_rows(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM home_layout", [], |r| r.get(0))
        .unwrap()
}

fn key(c: TileContent) -> String {
    c.key()
}

fn widget(w: WidgetKind) -> String {
    key(TileContent::Widget { widget: w })
}

fn game(id: i64) -> String {
    key(TileContent::Game { game_id: id })
}

fn tile<'a>(home: &'a HomeLayoutView, key: &str) -> &'a rd_core::home::HomeTileView {
    home.tiles
        .iter()
        .find(|t| t.tile.key() == key)
        .unwrap_or_else(|| panic!("{key} is not on Home"))
}

fn keys(home: &HomeLayoutView) -> Vec<String> {
    home.tiles.iter().map(|t| t.tile.key()).collect()
}

fn started(tmp: &std::path::Path, synced: bool) -> Device {
    let mut d = Device::new(tmp, "d", "home device", "rdthome");
    d.seed_paired(OFFLINE_URL, "5.4.1");
    seed_library(&d.open_db(), synced);
    d.start();
    d.open_db()
        .execute_batch(
            "INSERT OR REPLACE INTO install (server_id, game_id, state) VALUES
                (1, 4, 'installed'), (1, 1, 'installed');",
        )
        .unwrap();
    d
}

#[test]
fn first_run_is_built_from_the_library_and_shows_it() {
    let tmp = tempfile::tempdir().unwrap();
    let d = started(tmp.path(), true);
    let core = d.core();
    let home = core.home_layout(CLASS).unwrap();

    // The handheld default: zoom 4, three rows, scrolling continuously.
    assert_eq!(
        (home.zoom, home.rows, home.scroll),
        (4, 3, ScrollMode::Continuous)
    );
    assert_eq!(home.page_columns, 6);
    assert!(!home.edited && !home.can_undo);
    let expected = first_run::first_run(
        &FirstRunInput {
            recently_played: vec![4, 1, 7, 3],
            platforms: vec![
                PlatformFacts {
                    id: 1,
                    name: "NES".into(),
                    game_count: 2,
                },
                PlatformFacts {
                    id: 2,
                    name: "Super Nintendo".into(),
                    game_count: 4,
                },
                PlatformFacts {
                    id: 3,
                    name: "Game Boy".into(),
                    game_count: 3,
                },
            ],
        },
        Grid::continuous(3),
    );
    assert_eq!(
        home.tiles
            .iter()
            .map(|t| t.tile.clone())
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        stored_rows(&d.open_db()),
        1,
        "saved once the library synced"
    );

    // Widgets.
    let cp = tile(&home, &widget(WidgetKind::ContinuePlaying));
    assert_eq!(
        (cp.tile.col, cp.tile.row, cp.tile.size),
        (0, 0, TileSize::S2x2)
    );
    assert_eq!(cp.next_size, Some(TileSize::S2x1));
    match &cp.view {
        TileView::Widget(WidgetView::ContinuePlaying { game: Some(g) }) => {
            assert_eq!(g.game.name, "Sky Garden")
        }
        other => panic!("{other:?}"),
    }
    match &tile(&home, &widget(WidgetKind::RecentlyPlayed)).view {
        TileView::Widget(WidgetView::RecentlyPlayed { query, .. }) => assert_eq!(
            (query.played, query.sort),
            (Some(true), LibrarySort::LastPlayed)
        ),
        other => panic!("{other:?}"),
    }
    match &tile(&home, &widget(WidgetKind::RecentlyPlayed)).view {
        TileView::Widget(WidgetView::RecentlyPlayed { games, .. }) => assert_eq!(
            games.iter().map(|g| g.game.id).collect::<Vec<_>>(),
            [1, 7, 3],
            "without the game Continue playing shows"
        ),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        tile(&home, &widget(WidgetKind::Downloads)).view,
        TileView::Widget(WidgetView::Downloads {
            active: 0,
            current: None
        })
    ));

    // Games, after the one Continue playing shows, with their badges.
    let g1 = tile(&home, &game(1));
    match &g1.view {
        TileView::Game(t) => {
            assert_eq!(t.game.name, "Lantern Keep");
            assert_eq!(t.game.install_state, rd_model::InstallState::Installed);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(g1.next_size, Some(TileSize::S2x1));
    match &tile(&home, &game(3)).view {
        TileView::Game(t) => assert_eq!(t.game.install_state, rd_model::InstallState::NotInstalled),
        other => panic!("{other:?}"),
    }

    // Folders: the largest platform first along the bottom row.
    let snes = tile(&home, &key(TileContent::Platform { platform_id: 2 }));
    assert_eq!((snes.tile.col, snes.tile.row), (0, 2));
    match &snes.view {
        TileView::Folder(f) => {
            assert_eq!(f.name.as_deref(), Some("Super Nintendo"));
            assert_eq!(f.count, 4);
            assert_eq!(f.color, Some(rd_core::art::platform_color("snes")));
            assert_eq!(f.query.platform_id, Some(2));
        }
        other => panic!("{other:?}"),
    }
    let smart = |folder| match &tile(&home, &key(TileContent::SmartFolder { folder })).view {
        TileView::Folder(f) => f.clone(),
        other => panic!("{other:?}"),
    };
    let fav = smart(SmartFolder::Favorites);
    assert_eq!((fav.name, fav.color, fav.count), (None, None, 1));
    assert!(fav.query.favorites_only);
    let added = smart(SmartFolder::RecentlyAdded);
    assert_eq!(added.count, 9);
    assert_eq!(added.query.sort, LibrarySort::RecentlyAdded);
}

#[test]
fn before_the_first_sync_the_first_run_is_not_saved() {
    let tmp = tempfile::tempdir().unwrap();
    let mut d = started(tmp.path(), false);
    let home = d.core().home_layout(CLASS).unwrap();
    assert!(home.tiles.iter().any(|t| t.tile.key() == game(1)));
    assert_eq!(stored_rows(&d.open_db()), 0);

    // Games the mirror does not have yet are hidden, not dropped.
    d.stop();
    d.open_db()
        .execute(
            "INSERT INTO home_layout (server_id, size_class, version, zoom, scroll_mode, edited, tiles, updated_at)
             VALUES (1, 'handheld', 1, 4, 'continuous', 1,
                     '[{\"content\":{\"type\":\"game\",\"game_id\":99},\"col\":0,\"row\":0,\"size\":\"1x1\"},
                       {\"content\":{\"type\":\"game\",\"game_id\":1},\"col\":1,\"row\":0,\"size\":\"1x1\"}]', 'now')",
            [],
        )
        .unwrap();
    d.start();
    let home = d.core().home_layout(CLASS).unwrap();
    assert_eq!(keys(&home), [game(1)]);
    let tiles: String = d
        .open_db()
        .query_row("SELECT tiles FROM home_layout", [], |r| r.get(0))
        .unwrap();
    assert!(tiles.contains("\"game_id\":99"), "{tiles}");

    // Once the library has synced, it leaves the layout.
    d.stop();
    mark_synced(&d.open_db());
    d.start();
    let home = d.core().home_layout(CLASS).unwrap();
    assert_eq!(keys(&home), [game(1)]);
    assert_eq!((home.tiles[0].tile.col, home.tiles[0].tile.row), (0, 0));
    let tiles: String = d
        .open_db()
        .query_row("SELECT tiles FROM home_layout", [], |r| r.get(0))
        .unwrap();
    assert!(!tiles.contains("\"game_id\":99"), "{tiles}");
}

#[test]
fn edits_undo_zoom_and_reset_survive_a_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let mut d = started(tmp.path(), true);
    let core = d.core();
    let first = core.home_layout(CLASS).unwrap();

    // Add a collection folder after the last tile.
    let couch = TileContent::Collection {
        collection_id: 11,
        smart: false,
    };
    let home = core
        .home_edit(
            CLASS,
            EditOp::Add {
                content: couch.clone(),
                size: None,
                near: None,
            },
            false,
        )
        .unwrap();
    assert!(home.edited && home.can_undo);
    match &tile(&home, &couch.key()).view {
        TileView::Folder(f) => {
            assert_eq!((f.name.as_deref(), f.count), (Some("Couch co-op"), 2));
            assert_eq!(f.query.collection_id, Some(11));
        }
        other => panic!("{other:?}"),
    }
    // Adding it again is refused.
    let err = core
        .home_edit(
            CLASS,
            EditOp::Add {
                content: couch.clone(),
                size: None,
                near: None,
            },
            false,
        )
        .unwrap_err();
    assert!(matches!(err, CoreError::Invalid(_)), "{err}");

    // A nudge is undone in one step, the add in the next.
    let before = tile(&home, &game(1)).tile.clone();
    let moved = core
        .home_edit(
            CLASS,
            EditOp::Nudge {
                key: game(1),
                dir: Direction::Down,
            },
            false,
        )
        .unwrap();
    assert_eq!(tile(&moved, &game(1)).tile.row, before.row + 1);
    let undone = core.home_undo(CLASS).unwrap();
    assert_eq!(tile(&undone, &game(1)).tile, before);
    let undone = core.home_undo(CLASS).unwrap();
    assert_eq!(keys(&undone), keys(&first));
    assert!(!undone.can_undo);

    // Edit, zoom in to two rows and switch to pages; then restart.
    core.home_edit(
        CLASS,
        EditOp::Remove {
            key: widget(WidgetKind::Downloads),
        },
        false,
    )
    .unwrap();
    let zoomed = core.home_set_zoom(CLASS, 5).unwrap();
    assert_eq!((zoomed.zoom, zoomed.rows), (5, 2));
    let paged = core.home_set_scroll_mode(CLASS, ScrollMode::Paged).unwrap();
    assert_eq!((paged.scroll, paged.page_columns), (ScrollMode::Paged, 4));
    assert_eq!(paged.columns % 4, 0, "whole pages");
    d.stop();
    d.start();
    let core = d.core();
    let again = core.home_layout(CLASS).unwrap();
    assert_eq!(
        (again.zoom, again.rows, again.scroll, again.edited),
        (5, 2, ScrollMode::Paged, true)
    );
    assert_eq!(keys(&again), keys(&paged));
    assert!(!again.can_undo, "undo steps live in memory only");
    assert!(!keys(&again).contains(&widget(WidgetKind::Downloads)));

    // A game removed from RomM leaves the layout, and the layout is saved.
    d.open_db()
        .execute(
            "UPDATE game SET removed_at = '2026-11-30T13:00:00.000000Z' WHERE id = 7",
            [],
        )
        .unwrap();
    let pruned = core.home_layout(CLASS).unwrap();
    assert!(!keys(&pruned).contains(&game(7)));
    let tiles: String = d
        .open_db()
        .query_row(
            "SELECT tiles FROM home_layout WHERE size_class = 'handheld'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!tiles.contains("\"game_id\":7}"), "{tiles}");

    // Reset: the first-run layout for today's library, at the same zoom.
    let reset = core.home_reset(CLASS).unwrap();
    assert!(!reset.edited && reset.can_undo);
    assert_eq!((reset.zoom, reset.scroll), (5, ScrollMode::Paged));
    assert!(keys(&reset).contains(&widget(WidgetKind::Downloads)));
    assert!(
        !keys(&reset).contains(&game(7)),
        "7 is no longer in the library"
    );
    let back = core.home_undo(CLASS).unwrap();
    assert_eq!(keys(&back), keys(&pruned));

    // Other size classes have their own layout.
    let desktop = core.home_layout(SizeClass::Desktop).unwrap();
    assert_eq!((desktop.rows, desktop.scroll), (4, ScrollMode::Continuous));
}

#[test]
fn the_add_picker_offers_everything_and_marks_what_is_on_home() {
    let tmp = tempfile::tempdir().unwrap();
    let d = started(tmp.path(), true);
    let core = d.core();
    let options = core.home_add_options(CLASS, None).unwrap();
    assert_eq!(options.widgets.len(), 6);
    let on_home = |list: &[rd_core::home::AddOption]| -> Vec<String> {
        list.iter()
            .filter(|o| o.on_home)
            .map(|o| o.content.key())
            .collect()
    };
    assert_eq!(
        on_home(&options.widgets),
        [
            widget(WidgetKind::ContinuePlaying),
            widget(WidgetKind::RecentlyPlayed),
            widget(WidgetKind::Downloads)
        ]
    );
    match &options
        .widgets
        .iter()
        .find(|o| o.content.key() == widget(WidgetKind::RommStats))
        .unwrap()
        .view
    {
        TileView::Widget(WidgetView::RommStats {
            games,
            platforms,
            collections,
            installed,
            server_version,
        }) => {
            assert_eq!((*games, *platforms, *collections, *installed), (9, 3, 2, 2));
            assert_eq!(server_version.as_deref(), Some("5.4.1"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(options.smart_folders.len(), 5);
    let counts: Vec<(String, u32)> = options
        .smart_folders
        .iter()
        .map(|o| match &o.view {
            TileView::Folder(f) => (o.content.key(), f.count),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        counts,
        [
            ("smart/favorites".into(), 1),
            ("smart/continue_playing".into(), 4),
            ("smart/recently_added".into(), 9),
            ("smart/installed".into(), 2),
            ("smart/never_played".into(), 5),
        ]
    );
    assert_eq!(options.platforms.len(), 3);
    assert!(options.platforms.iter().all(|o| o.on_home));
    assert_eq!(options.collections.len(), 2);
    assert!(options.collections.iter().all(|o| !o.on_home));
    // Without a search: the most recently played first.
    assert_eq!(options.games.len(), 9);
    assert_eq!(options.games[0].content.key(), game(4));
    assert!(
        options
            .games
            .iter()
            .find(|o| o.content.key() == game(1))
            .unwrap()
            .on_home
    );

    let found = core.home_add_options(CLASS, Some("  sky gar ")).unwrap();
    assert_eq!(
        found
            .games
            .iter()
            .map(|o| o.content.key())
            .collect::<Vec<_>>(),
        [game(4)]
    );
}

#[test]
fn home_needs_a_paired_server() {
    let tmp = tempfile::tempdir().unwrap();
    let mut d = Device::new(tmp.path(), "d", "unpaired", "rdtunpaired");
    d.start();
    assert!(matches!(
        d.core().home_layout(CLASS),
        Err(CoreError::NotPaired)
    ));
}
