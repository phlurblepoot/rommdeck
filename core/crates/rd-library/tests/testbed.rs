//! Integration tests against the local RomM testbed (`./testbed/bootstrap.sh`).
//!
//! ```text
//! RD_TESTBED_54=http://localhost:8541 RD_TESTBED_55=http://localhost:8550 \
//!     cargo test -p rd-library --test testbed -- --ignored
//! ```
//!
//! The testbed is shared: these tests never assume an empty server, and they
//! put back anything they change.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use rd_library::query::{self, GameQuery};
use rd_library::{Db, LibraryService};
use rd_media::MediaCache;
use rd_model::ServerId;
use rd_romm::{ClientConfig, DEFAULT_SCOPES, RommClient, ServerUrl};

const SERVER: ServerId = ServerId(1);

/// The 13 games of the synthetic library (`testbed/seed/make_library.py`).
const SEED_GAMES: &[&str] = &[
    "Pocket Farm (USA).gb",
    "Tiny Dungeon (World).gb",
    "River Run Advance (Europe).gba",
    "Starfall Tactics (USA).gba",
    "Color Caves (USA).gbc",
    "Blast Track (USA).md",
    "Lantern Keep (Japan).nes",
    "Pixel Racer (Europe).nes",
    "Test Quest (USA).nes",
    "Twin Discs (USA)",
    "Harbor Lights (Europe).sfc",
    "Sky Garden (USA).sfc",
    "Test Quest II (USA).sfc",
];

fn testbed(var: &str) -> Option<ServerUrl> {
    match std::env::var(var) {
        Ok(url) if !url.trim().is_empty() => Some(ServerUrl::parse(&url).expect("testbed URL")),
        _ => {
            eprintln!("{var} is not set; skipping");
            None
        }
    }
}

/// A service for the testbed admin (password grant) over a fresh database.
async fn setup(server: &ServerUrl) -> (Db, LibraryService, tempfile::TempDir) {
    let client = RommClient::new(server.clone(), ClientConfig::default()).unwrap();
    let tokens = client
        .password_grant("admin", "rommdeck-test", DEFAULT_SCOPES)
        .await
        .expect("password grant");
    client.set_token(Some(tokens.access_token));
    let me = client.current_user().await.unwrap();
    let conn = rd_db::open_in_memory().unwrap();
    conn.execute(
        "INSERT INTO server (id, name, base_urls, client_device_identifier, username, user_id)
         VALUES (1, 'testbed', '[]', 'rd-library-it', ?1, ?2)",
        rusqlite::params![me.username, me.id.0],
    )
    .unwrap();
    let db: Db = Arc::new(Mutex::new(conn));
    let client = Arc::new(client);
    let dir = tempfile::tempdir().unwrap();
    let media = Arc::new(MediaCache::new(
        dir.path().join("media"),
        client.clone(),
        64 << 20,
    ));
    (
        db.clone(),
        LibraryService::new(db, client, SERVER, media),
        dir,
    )
}

async fn full_sync_then_quiet_refresh(server: ServerUrl) {
    let (db, svc, _dir) = setup(&server).await;
    assert!(svc.needs_full_sync().unwrap());
    let labels = Mutex::new(Vec::<String>::new());
    let report = svc
        .full_sync(&|p| labels.lock().unwrap().push(p.label))
        .await
        .unwrap();
    assert!(report.full);
    assert!(report.games_added >= 13, "{report:?}");
    assert!(report.platforms >= 7, "{report:?}");
    assert_eq!(report.games_removed, 0);
    assert!(!svc.needs_full_sync().unwrap());
    assert!(labels.lock().unwrap().iter().any(|l| l == "PlayStation"));

    {
        let conn = db.lock().unwrap();
        let (total, games) = query::games(&conn, SERVER, &GameQuery::default(), 0, 10_000).unwrap();
        assert_eq!(total as usize, games.len());
        let seed: Vec<_> = games
            .iter()
            .filter(|g| SEED_GAMES.contains(&g.fs_name.as_str()))
            .collect();
        assert_eq!(seed.len(), 13, "every seed game is listed");
        let platforms: HashSet<i64> = seed.iter().map(|g| g.platform_id).collect();
        assert_eq!(platforms.len(), 7, "across 7 platforms");
        let listed: HashSet<i64> = query::platforms(&conn, SERVER)
            .unwrap()
            .iter()
            .map(|p| p.id)
            .collect();
        assert!(platforms.is_subset(&listed));

        let twin = seed
            .iter()
            .find(|g| g.fs_name == "Twin Discs (USA)")
            .unwrap();
        assert!(twin.has_multiple_files);
        let files = query::game_files(&conn, SERVER, rd_model::GameId(twin.id)).unwrap();
        assert_eq!(files.len(), 4);
        assert!(files.iter().all(|f| f.sha1.is_some() && f.is_game_content));
        assert_eq!(
            files[0].rel_path, "Twin Discs (USA) (Disc 1).bin",
            "natural order"
        );

        // Local search finds a seed game.
        let found = query::games(
            &conn,
            SERVER,
            &GameQuery {
                search: Some("sky gard".into()),
                ..GameQuery::default()
            },
            0,
            10,
        )
        .unwrap();
        assert!(found.1.iter().any(|g| g.fs_name == "Sky Garden (USA).sfc"));
    }

    // Nothing changed since: a refresh reports no changes.
    let again = svc.refresh(&|_| {}).await.unwrap();
    assert!(!again.full);
    assert_eq!(
        (
            again.games_added,
            again.games_updated,
            again.games_removed,
            again.removals_held,
            again.removals_skipped
        ),
        (0, 0, 0, 0, false),
        "{again:?}"
    );

    // The detail of a game is cached for offline use.
    let twin_id = {
        let conn = db.lock().unwrap();
        query::games(
            &conn,
            SERVER,
            &GameQuery {
                search: Some("Twin Discs".into()),
                ..GameQuery::default()
            },
            0,
            1,
        )
        .unwrap()
        .1[0]
            .id
    };
    let raw = svc.fetch_detail(rd_model::GameId(twin_id)).await.unwrap();
    assert_eq!(raw["id"], twin_id);
    let conn = db.lock().unwrap();
    assert_eq!(
        query::detail_json(&conn, SERVER, rd_model::GameId(twin_id)).unwrap(),
        Some(raw)
    );
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn full_sync_then_quiet_refresh_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        full_sync_then_quiet_refresh(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn full_sync_then_quiet_refresh_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        full_sync_then_quiet_refresh(s).await;
    }
}

async fn favourite_round_trip(server: ServerUrl) {
    let (db, svc, _dir) = setup(&server).await;
    svc.full_sync(&|_| {}).await.unwrap();
    let client = svc.client().clone();
    let me = client.current_user().await.unwrap();
    let own_favorites = |cols: &[rd_romm::Collection]| {
        cols.iter()
            .find(|c| c.is_favorite && c.owner_id() == Some(me.id))
            .cloned()
    };
    let existed = own_favorites(&client.collections(None).await.unwrap()).is_some();
    let game = {
        let conn = db.lock().unwrap();
        query::games(
            &conn,
            SERVER,
            &GameQuery {
                search: Some("Harbor Lights".into()),
                ..GameQuery::default()
            },
            0,
            1,
        )
        .unwrap()
        .1[0]
            .clone()
    };
    let id = rd_model::GameId(game.id);

    svc.set_favorite(id, !game.favorite).await.unwrap();
    let fav = own_favorites(&client.collections(None).await.unwrap()).expect("favourites exist");
    assert_eq!(fav.rom_ids.contains(&id), !game.favorite);
    assert_eq!(
        query::game(&db.lock().unwrap(), SERVER, id)
            .unwrap()
            .unwrap()
            .favorite,
        !game.favorite
    );

    // Put it back as it was.
    svc.set_favorite(id, game.favorite).await.unwrap();
    let fav = own_favorites(&client.collections(None).await.unwrap()).unwrap();
    assert_eq!(fav.rom_ids.contains(&id), game.favorite);
    if !existed && fav.rom_ids.is_empty() {
        client.delete_collection(fav.id).await.unwrap();
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn favourite_round_trip_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        favourite_round_trip(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn favourite_round_trip_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        favourite_round_trip(s).await;
    }
}
