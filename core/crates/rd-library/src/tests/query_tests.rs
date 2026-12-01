//! The UI read model: filters, sorting, search and paging.

use rd_model::{GameId, InstallState};
use rd_romm::Platform;
use rusqlite::{Connection, params};
use serde_json::json;

use super::{SERVER, db, rom};
use crate::mirror;
use crate::query::{self, GameQuery, Sort, fts_query};

struct G {
    id: i64,
    platform: i64,
    name: &'static str,
    created: &'static str,
    release_ms: Option<i64>,
}

const GAMES: &[G] = &[
    G {
        id: 1,
        platform: 1,
        name: "Zelda Adventure",
        created: "2026-01-05T00:00:00Z",
        release_ms: Some(946_684_800_000),
    }, // 2000
    G {
        id: 2,
        platform: 1,
        name: "alpha Strike",
        created: "2026-01-01T00:00:00Z",
        release_ms: None,
    },
    G {
        id: 3,
        platform: 2,
        name: "Metro Racer",
        created: "2026-03-01T00:00:00Z",
        release_ms: Some(631_152_000_000),
    }, // 1990
    G {
        id: 4,
        platform: 2,
        name: "Beta Quest",
        created: "2026-02-01T00:00:00Z",
        release_ms: Some(1_262_304_000_000),
    }, // 2010
    G {
        id: 5,
        platform: 2,
        name: "Café Délice",
        created: "2026-01-02T00:00:00Z",
        release_ms: None,
    },
];

fn setup(conn: &Connection) {
    for (id, slug, name) in [(1, "gb", "Game Boy"), (2, "snes", "Super Nintendo")] {
        let p: Platform = serde_json::from_value(json!({
            "id": id, "slug": slug, "fs_slug": slug, "name": name, "rom_count": 3
        }))
        .unwrap();
        mirror::upsert_platform(conn, SERVER, &p).unwrap();
    }
    for g in GAMES {
        let slug = if g.platform == 1 { "gb" } else { "snes" };
        let r = rom(json!({
            "id": g.id, "platform_id": g.platform, "platform_slug": slug, "platform_fs_slug": slug,
            "name": g.name, "fs_name": format!("{} (USA).{slug}", g.name),
            "fs_name_no_ext": format!("{} (USA)", g.name),
            "fs_size_bytes": g.id * 1000,
            "metadatum": {"first_release_date": g.release_ms, "genres": ["Racing"],
                          "developers": [format!("Studio {}", g.id)]},
            "path_cover_small": format!("/assets/romm/resources/roms/{}/{}/cover/small.png?ts=1", g.platform, g.id),
            "url_cover": "https://images.example.com/cover.jpg",
            "files": [{"id": g.id * 10, "rom_id": g.id, "file_name": format!("{}.{slug}", g.name),
                       "file_size_bytes": g.id * 1000, "category": "game"}],
            "created_at": g.created, "updated_at": g.created,
        }));
        mirror::upsert_game(conn, SERVER, &r, true).unwrap();
    }
}

fn ids(conn: &Connection, q: &GameQuery) -> Vec<i64> {
    query::games(conn, SERVER, q, 0, 100)
        .unwrap()
        .1
        .iter()
        .map(|g| g.id)
        .collect()
}

fn sorted(sort: Sort) -> GameQuery {
    GameQuery {
        sort,
        ..GameQuery::default()
    }
}

#[test]
fn sorts() {
    let db = db();
    let conn = db.lock().unwrap();
    setup(&conn);
    // Played: 3 on the server, 4 on the server earlier but later on this device.
    conn.execute_batch(
        "INSERT INTO game_user (server_id, game_id, last_played) VALUES
            (1, 3, '2026-11-20T10:00:00.000000Z'), (1, 4, '2026-11-10T10:00:00.000000Z');
         INSERT INTO install (server_id, game_id, state, last_played_local) VALUES
            (1, 4, 'installed', '2026-11-25T10:00:00.000000Z'),
            (1, 1, 'installed', '2026-11-01T10:00:00.000000Z');",
    )
    .unwrap();
    let cases = [
        (Sort::Name, vec![2, 4, 5, 3, 1]),
        (Sort::LastPlayed, vec![4, 3, 1, 2, 5]),
        (Sort::RecentlyAdded, vec![3, 4, 1, 5, 2]),
        (Sort::ReleaseDate, vec![3, 1, 4, 2, 5]),
    ];
    for (sort, want) in cases {
        assert_eq!(ids(&conn, &sorted(sort)), want, "{sort:?}");
    }
    // Reversed: the other way round, but games without a value stay last.
    let reversed = [
        (Sort::Name, vec![1, 3, 5, 4, 2]),
        (Sort::LastPlayed, vec![1, 3, 4, 2, 5]),
        (Sort::RecentlyAdded, vec![2, 5, 1, 4, 3]),
        (Sort::ReleaseDate, vec![4, 1, 3, 2, 5]),
    ];
    for (sort, want) in reversed {
        let q = GameQuery {
            reverse: true,
            ..sorted(sort)
        };
        assert_eq!(ids(&conn, &q), want, "{sort:?} reversed");
    }
    // Each sort's jump keys, in list order.
    let keys = [
        (Sort::Name, false, vec!["A", "B", "C", "M", "Z"]),
        (Sort::Name, true, vec!["Z", "M", "C", "B", "A"]),
        (
            Sort::ReleaseDate,
            false,
            vec!["1990", "2000", "2010", "", ""],
        ),
        (
            Sort::LastPlayed,
            false,
            vec!["2026-11", "2026-11", "2026-11", "", ""],
        ),
        (
            Sort::RecentlyAdded,
            false,
            vec!["2026-03", "2026-02", "2026-01", "2026-01", "2026-01"],
        ),
    ];
    for (sort, reverse, want) in keys {
        let q = GameQuery {
            reverse,
            ..sorted(sort)
        };
        assert_eq!(
            query::jump_keys(&conn, SERVER, &q).unwrap(),
            want,
            "{sort:?} reversed: {reverse}"
        );
    }
    let recent: Vec<i64> = query::recently_played(&conn, SERVER, 10)
        .unwrap()
        .iter()
        .map(|g| g.id)
        .collect();
    assert_eq!(recent, vec![4, 3, 1]);
    // Played on any device, or never (Home's smart folders).
    let played = |p: bool| {
        ids(
            &conn,
            &GameQuery {
                played: Some(p),
                sort: Sort::LastPlayed,
                ..GameQuery::default()
            },
        )
    };
    assert_eq!(played(true), vec![4, 3, 1]);
    assert_eq!(played(false), vec![2, 5]);
    let added: Vec<i64> = query::recently_added(&conn, SERVER, 2)
        .unwrap()
        .iter()
        .map(|g| g.id)
        .collect();
    assert_eq!(added, vec![3, 4]);
    let four = query::game(&conn, SERVER, GameId(4)).unwrap().unwrap();
    assert_eq!(
        four.last_played.as_deref(),
        Some("2026-11-25T10:00:00.000000Z")
    );
    assert_eq!(four.release_year, Some(2010));
    assert_eq!(four.install_state, InstallState::Installed);
    assert_eq!(four.platform_name, "Super Nintendo");
    assert_eq!(four.size_bytes, 4000);
    assert_eq!(
        four.cover_small.as_deref(),
        Some("/assets/romm/resources/roms/2/4/cover/small.png?ts=1")
    );
    assert_eq!(
        four.cover_large.as_deref(),
        four.cover_small.as_deref(),
        "no large cover: the small one"
    );
}

#[test]
fn filters_combine_and_page() {
    let db = db();
    let conn = db.lock().unwrap();
    setup(&conn);
    conn.execute_batch(
        "INSERT INTO install (server_id, game_id, state) VALUES (1, 1, 'installed'), (1, 3, 'orphaned'),
                                                                (1, 4, 'downloading');
         INSERT INTO collection (server_id, kind, id, name, is_favorite) VALUES (1, 'regular', 7, 'Favourites', 1),
                                                                               (1, 'regular', 8, 'Racing', 0),
                                                                               (1, 'smart', 8, 'Smart', 0);
         INSERT INTO collection_game (server_id, kind, collection_id, game_id) VALUES
            (1, 'regular', 7, 2), (1, 'regular', 7, 3), (1, 'regular', 8, 4), (1, 'smart', 8, 5);",
    )
    .unwrap();
    let q = |f: &dyn Fn(&mut GameQuery)| {
        let mut q = GameQuery::default();
        f(&mut q);
        ids(&conn, &q)
    };
    assert_eq!(q(&|q| q.platform_id = Some(1)), vec![2, 1]);
    assert_eq!(
        q(&|q| q.installed_only = true),
        vec![3, 1],
        "orphaned counts as installed"
    );
    assert_eq!(q(&|q| q.favorites_only = true), vec![2, 3]);
    assert_eq!(q(&|q| q.collection_id = Some(8)), vec![4]);
    assert_eq!(
        q(&|q| q.collection_id = Some(-8)),
        vec![5],
        "negative ids are smart"
    );
    assert_eq!(
        q(&|q| {
            q.platform_id = Some(2);
            q.favorites_only = true;
        }),
        vec![3]
    );
    assert!(q(&|q| q.platform_id = Some(99)).is_empty());

    let (total, page) = query::games(&conn, SERVER, &GameQuery::default(), 1, 2).unwrap();
    assert_eq!(total, 5);
    assert_eq!(page.iter().map(|g| g.id).collect::<Vec<_>>(), vec![4, 5]);
    let (total, page) = query::games(&conn, SERVER, &GameQuery::default(), 10, 2).unwrap();
    assert_eq!((total, page.len()), (5, 0));

    let platforms = query::platforms(&conn, SERVER).unwrap();
    assert_eq!(
        platforms
            .iter()
            .map(|p| (p.slug.as_str(), p.game_count, p.installed_count))
            .collect::<Vec<_>>(),
        vec![("gb", 2, 1), ("snes", 3, 1)]
    );
}

#[test]
fn search_matches_word_prefixes_anywhere() {
    let db = db();
    let conn = db.lock().unwrap();
    setup(&conn);
    let search = |text: &str| {
        ids(
            &conn,
            &GameQuery {
                search: Some(text.into()),
                ..GameQuery::default()
            },
        )
    };
    let cases: &[(&str, &[i64])] = &[
        ("zel", &[1]),
        ("ZELDA adv", &[1]),
        ("adv zel", &[1]),
        ("quest", &[4]),
        ("cafe", &[5]), // diacritics are folded
        ("délice", &[5]),
        ("studio 3", &[3]),             // developer
        ("racing", &[2, 4, 5, 3, 1]),   // genre
        ("super nintendo", &[4, 5, 3]), // platform
        ("snes", &[4, 5, 3]),
        ("(USA).gb", &[2, 1]), // file name
        ("nothing like this", &[]),
        ("\"unbalanced", &[]),
        ("NEAR(a b) OR zel*", &[]),
        ("   ", &[2, 4, 5, 3, 1]), // blank: no search
    ];
    for (text, want) in cases {
        assert_eq!(search(text), *want, "{text:?}");
    }
}

#[test]
fn fts_queries_are_always_well_formed() {
    assert_eq!(fts_query(""), None);
    assert_eq!(fts_query(" -*\" "), None);
    assert_eq!(fts_query("zel twi"), Some("\"zel\"* \"twi\"*".into()));
    assert_eq!(
        fts_query("a\"b OR c*"),
        Some("\"a\"* \"b\"* \"OR\"* \"c\"*".into())
    );
}

#[test]
fn hidden_and_missing_games_are_not_listed() {
    let db = db();
    let conn = db.lock().unwrap();
    setup(&conn);
    conn.execute_batch(
        "UPDATE game SET missing_from_fs = 1 WHERE id = 1;
         INSERT INTO game_user (server_id, game_id, hidden) VALUES (1, 2, 1);",
    )
    .unwrap();
    assert_eq!(ids(&conn, &GameQuery::default()), vec![4, 5, 3]);
    assert!(
        query::platforms(&conn, SERVER)
            .unwrap()
            .iter()
            .all(|p| p.slug != "gb")
    );
    assert!(query::game(&conn, SERVER, GameId(1)).unwrap().is_some());
    assert!(query::game(&conn, SERVER, GameId(42)).unwrap().is_none());
}

#[test]
fn progress_comes_from_the_download_rows() {
    let db = db();
    let conn = db.lock().unwrap();
    setup(&conn);
    conn.execute(
        "INSERT INTO install (server_id, game_id, state) VALUES (1, 3, 'downloading')",
        [],
    )
    .unwrap();
    for (file, size, received, state) in [(1, 1000, 1000, "done"), (2, 3000, 1000, "downloading")] {
        conn.execute(
            "INSERT INTO download (server_id, game_id, file_id, file_name, target_path, size, received, state,
                                   created_at, updated_at)
             VALUES (1, 3, ?1, 'f', '/x', ?2, ?3, ?4, 'now', 'now')",
            params![file, size, received, state],
        )
        .unwrap();
    }
    let g = query::game(&conn, SERVER, GameId(3)).unwrap().unwrap();
    assert_eq!(g.install_state, InstallState::Downloading);
    assert_eq!(g.install_progress, Some(0.5));
    let other = query::game(&conn, SERVER, GameId(4)).unwrap().unwrap();
    assert_eq!(
        (other.install_state, other.install_progress),
        (InstallState::NotInstalled, None)
    );
}

#[test]
fn visible_games_by_id_keep_the_order_asked_for() {
    let db = db();
    let conn = db.lock().unwrap();
    setup(&conn);
    // 2 is hidden, 3 removed (and not installed), 4 removed but installed
    // (orphaned: still shown), 5 missing on the server's disk.
    conn.execute_batch(
        "INSERT INTO game_user (server_id, game_id, hidden) VALUES (1, 2, 1);
         UPDATE game SET removed_at = '2026-11-01T00:00:00.000000Z' WHERE id IN (3, 4);
         INSERT INTO install (server_id, game_id, state) VALUES (1, 4, 'orphaned');
         UPDATE game SET missing_from_fs = 1 WHERE id = 5;",
    )
    .unwrap();
    let found: Vec<i64> = query::visible_games(&conn, SERVER, &[4, 99, 5, 3, 2, 1])
        .unwrap()
        .iter()
        .map(|g| g.id)
        .collect();
    assert_eq!(found, vec![4, 1]);
    assert!(query::visible_games(&conn, SERVER, &[]).unwrap().is_empty());
}

#[test]
fn letters_file_names_under_their_first_letter() {
    let cases = [
        ("alpha strike", "A"),
        ("Zelda", "Z"),
        ("  beta", "B"),
        ("3d racer", "#"),
        ("[bonus]", "#"),
        ("", "#"),
        ("épée", "É"),
        ("ōkami", "Ō"),
    ];
    for (name, want) in cases {
        assert_eq!(query::letter_of(name), want, "{name:?}");
    }
    assert_eq!(query::jump_kind(Sort::Name), query::JumpKind::Letter);
    assert_eq!(query::jump_kind(Sort::ReleaseDate), query::JumpKind::Year);
    assert_eq!(query::jump_kind(Sort::LastPlayed), query::JumpKind::Month);
    assert_eq!(
        query::jump_kind(Sort::RecentlyAdded),
        query::JumpKind::Month
    );
}

#[test]
fn genres_filter_and_count() {
    let db = db();
    let conn = db.lock().unwrap();
    setup(&conn);
    conn.execute_batch(
        "UPDATE game SET genres = '[\"Racing\",\"Action\"]' WHERE id IN (3, 4);
         UPDATE game SET genres = '[\"Puzzle\", \"\"]' WHERE id = 5;
         UPDATE game SET summary = 'A long quest.' WHERE id = 4;
         UPDATE game SET summary = '   ' WHERE id = 3;",
    )
    .unwrap();
    let genre = |g: &str| {
        ids(
            &conn,
            &GameQuery {
                genre: Some(g.into()),
                ..GameQuery::default()
            },
        )
    };
    assert_eq!(genre("Action"), vec![4, 3]);
    assert_eq!(genre("Racing"), vec![2, 4, 3, 1]);
    assert_eq!(genre("Puzzle"), vec![5]);
    assert!(genre("Sports").is_empty());
    assert_eq!(
        genre(""),
        vec![2, 4, 5, 3, 1],
        "an empty genre is no filter"
    );

    let counts = query::genre_counts(&conn, SERVER, &GameQuery::default(), 10).unwrap();
    assert_eq!(
        counts,
        vec![
            ("Racing".to_owned(), 4),
            ("Action".to_owned(), 2),
            ("Puzzle".to_owned(), 1)
        ],
        "most games first; blank genres are left out"
    );
    let gb = GameQuery {
        platform_id: Some(1),
        ..GameQuery::default()
    };
    assert_eq!(
        query::genre_counts(&conn, SERVER, &gb, 10).unwrap(),
        vec![("Racing".to_owned(), 2)]
    );
    assert_eq!(
        query::genre_counts(&conn, SERVER, &GameQuery::default(), 1)
            .unwrap()
            .len(),
        1
    );

    let text = query::game_text(&conn, SERVER, GameId(4)).unwrap().unwrap();
    assert_eq!(text.summary.as_deref(), Some("A long quest."));
    assert_eq!(text.genres, vec!["Racing", "Action"]);
    let blank = query::game_text(&conn, SERVER, GameId(3)).unwrap().unwrap();
    assert_eq!(blank.summary, None, "a blank summary is none");
    assert!(
        query::game_text(&conn, SERVER, GameId(42))
            .unwrap()
            .is_none()
    );
}
