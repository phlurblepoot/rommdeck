//! `LibraryService` against the fake server: first sync, deltas and
//! watermarks, the removal rules, per-user data, details and favourites.

use std::sync::Mutex;

use chrono::{Duration, TimeZone, Utc};
use rd_model::GameId;
use rusqlite::params;
use serde_json::json;

use super::fake::{self, Fake, T0};
use super::{SERVER, db, service};
use crate::mirror;
use crate::query::{self, GameQuery};
use crate::{Db, LibraryService, SyncProgress, SyncReport};

fn at(minutes: i64) -> String {
    let t0 = rd_romm::time::parse_datetime(T0).unwrap();
    rd_romm::time::format_query(&(t0 + Duration::minutes(minutes)))
}

/// Three platforms with games (sizes 2, 3 and 1) and one empty platform.
fn seed(fake: &Fake) {
    fake.add_platform(1, "gb", "Game Boy");
    fake.add_platform(2, "snes", "Super Nintendo");
    fake.add_platform(3, "psx", "PlayStation");
    fake.add_platform(4, "nes", "NES");
    fake.add_rom(1, 1, "Alpha", &at(1));
    fake.add_rom(2, 1, "Beta", &at(2));
    fake.add_rom(3, 2, "Gamma", &at(3));
    fake.add_rom(4, 2, "Delta", &at(4));
    fake.add_rom(5, 2, "Epsilon", &at(5));
    fake.add_rom(6, 3, "Zeta", &at(6));
    fake.add_collection(50, "Best", &[1, 3], false);
    fake.add_smart(60, "Puzzles", &[2, 4]);
    fake.state().firmware.push(json!({
        "id": 1, "platform_id": 3, "file_name": "bios.bin", "file_size_bytes": 16,
        "md5_hash": "ABCDEF", "updated_at": T0
    }));
}

async fn synced(version: &str) -> (wiremock::MockServer, Fake, Db, LibraryService) {
    let (server, fake, client) = fake::start(version).await;
    seed(&fake);
    let db = db();
    let svc = service(&db, client);
    svc.full_sync(&|_| {}).await.unwrap();
    (server, fake, db, svc)
}

fn live(db: &Db) -> Vec<i64> {
    let conn = db.lock().unwrap();
    mirror::live_game_ids(&conn, SERVER)
        .unwrap()
        .into_iter()
        .collect()
}

fn install(db: &Db, game: i64, state: &str) {
    db.lock()
        .unwrap()
        .execute(
            "INSERT OR REPLACE INTO install (server_id, game_id, state, files) VALUES (1, ?1, ?2, '[]')",
            params![game, state],
        )
        .unwrap();
}

fn install_state(db: &Db, game: i64) -> String {
    db.lock()
        .unwrap()
        .query_row(
            "SELECT state FROM install WHERE server_id = 1 AND game_id = ?1",
            params![game],
            |r| r.get(0),
        )
        .unwrap()
}

async fn full_sync_mirrors_everything(version: &str) {
    let (_server, fake, client) = fake::start(version).await;
    seed(&fake);
    let db = db();
    let svc = service(&db, client);
    assert!(svc.needs_full_sync().unwrap());

    let seen = Mutex::new(Vec::<SyncProgress>::new());
    let report = svc
        .full_sync(&|p| seen.lock().unwrap().push(p))
        .await
        .unwrap();
    assert_eq!(
        report,
        SyncReport {
            platforms: 3,
            games_added: 6,
            full: true,
            ..SyncReport::default()
        }
    );
    assert!(!svc.needs_full_sync().unwrap());

    // Smallest platform first, with a running count.
    let seen = seen.into_inner().unwrap();
    let mut labels: Vec<&str> = Vec::new();
    for p in &seen {
        if labels.last() != Some(&p.label.as_str()) {
            labels.push(&p.label);
        }
    }
    assert_eq!(
        labels,
        vec![
            "Platforms",
            "PlayStation",
            "Game Boy",
            "Super Nintendo",
            "Collections",
            "Removals",
            "Firmware",
            "Done"
        ]
    );
    assert!(
        seen.windows(2)
            .all(|w| w[0].done <= w[1].done || w[1].label == "Platforms")
    );
    assert_eq!(seen.last().unwrap().done, 6);

    let conn = db.lock().unwrap();
    // Watermarks are the newest server times.
    assert_eq!(
        mirror::watermark(&conn, SERVER, mirror::WM_ROMS).unwrap(),
        rd_romm::time::parse_datetime(&at(6))
    );
    assert_eq!(
        mirror::watermark(&conn, SERVER, mirror::WM_PLATFORMS).unwrap(),
        rd_romm::time::parse_datetime(T0)
    );
    assert!(
        mirror::watermark(&conn, SERVER, mirror::WM_COLLECTIONS)
            .unwrap()
            .is_some()
    );

    let platforms = query::platforms(&conn, SERVER).unwrap();
    assert_eq!(
        platforms
            .iter()
            .map(|p| (p.name.as_str(), p.game_count))
            .collect::<Vec<_>>(),
        vec![("Game Boy", 2), ("PlayStation", 1), ("Super Nintendo", 3)],
        "the empty NES platform is hidden"
    );
    let cols = query::collections(&conn, SERVER).unwrap();
    assert_eq!(
        cols.iter()
            .map(|c| (c.name.as_str(), c.query_id, c.game_count))
            .collect::<Vec<_>>(),
        vec![("Best", 50, 2), ("Puzzles", -60, 2)]
    );
    let in_smart = query::games(
        &conn,
        SERVER,
        &GameQuery {
            collection_id: Some(-60),
            ..GameQuery::default()
        },
        0,
        10,
    )
    .unwrap();
    assert_eq!(
        in_smart.1.iter().map(|g| g.id).collect::<Vec<_>>(),
        vec![2, 4]
    );
    assert_eq!(query::firmware(&conn, SERVER, Some(3)).unwrap().len(), 1);
    assert_eq!(
        query::firmware(&conn, SERVER, None).unwrap()[0]
            .md5
            .as_deref(),
        Some("abcdef")
    );
    let version_stored: String = conn
        .query_row("SELECT version FROM server WHERE id = 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version_stored, version);
    drop(conn);

    // 5.5 hydrates by id; 5.4 pages by id.
    let log = fake.log();
    assert_eq!(
        log.iter().any(|l| l.contains("rom_ids=")),
        version.starts_with("5.5"),
        "{log:#?}"
    );
}

#[tokio::test]
async fn full_sync_mirrors_everything_55() {
    full_sync_mirrors_everything("5.5.0-beta.1").await;
}

#[tokio::test]
async fn full_sync_mirrors_everything_54() {
    full_sync_mirrors_everything("5.4.1").await;
}

#[tokio::test]
async fn refresh_fetches_changes_since_the_watermark_minus_an_hour() {
    for version in ["5.5.0-beta.1", "5.4.1"] {
        let (_server, fake, db, svc) = synced(version).await;
        fake.set_rom(3, |r| {
            r["name"] = json!("Gamma Prime");
            r["updated_at"] = json!(at(30));
        });
        fake.add_rom(7, 1, "Eta", &at(31));
        fake.clear_log();

        let report = svc.refresh(&|_| {}).await.unwrap();
        assert_eq!(
            report,
            SyncReport {
                games_added: 1,
                games_updated: 1,
                ..SyncReport::default()
            },
            "{version}"
        );
        // The watermark was at(6); the delta asks from one hour earlier.
        let wanted = format!(
            "updated_after={}",
            rd_romm::time::format_query(
                &(rd_romm::time::parse_datetime(&at(6)).unwrap() - Duration::hours(1))
            )
            .replace(':', "%3A")
        );
        let log = fake.log();
        assert!(
            log.iter()
                .any(|l| l.starts_with("GET /api/roms?") && l.contains(&wanted)),
            "{wanted} in {log:#?}"
        );
        assert!(
            log.iter()
                .any(|l| l.starts_with("GET /api/platforms?updated_after="))
        );
        assert!(
            log.iter()
                .any(|l| l.starts_with("GET /api/collections?updated_after="))
        );
        {
            let conn = db.lock().unwrap();
            assert_eq!(
                mirror::watermark(&conn, SERVER, mirror::WM_ROMS).unwrap(),
                rd_romm::time::parse_datetime(&at(31))
            );
            let g = query::game(&conn, SERVER, GameId(3)).unwrap().unwrap();
            assert_eq!(g.name, "Gamma Prime");
        }

        // Nothing changed since: an empty report.
        let again = svc.refresh(&|_| {}).await.unwrap();
        assert_eq!(again, SyncReport::default(), "{version}");
    }
}

#[tokio::test]
async fn removals_follow_the_safety_rules() {
    let (_server, fake, db, svc) = synced("5.5.0-beta.1").await;
    install(&db, 6, "installed");

    // One of six (17%) disappears: applied, and its install is orphaned.
    fake.state().roms.remove(&6);
    let report = svc.refresh(&|_| {}).await.unwrap();
    assert_eq!((report.games_removed, report.removals_held), (1, 0));
    assert_eq!(install_state(&db, 6), "orphaned");
    assert_eq!(live(&db), vec![1, 2, 3, 4, 5]);

    // An identifiers call fails: nothing is removed this round.
    fake.state().roms.remove(&5);
    fake.fail("/api/collections/smart/identifiers", 500);
    let report = svc.refresh(&|_| {}).await.unwrap();
    assert!(report.removals_skipped);
    assert_eq!(report.games_removed, 0);
    assert_eq!(live(&db), vec![1, 2, 3, 4, 5]);
    fake.heal();

    // Three of five (60%) would vanish: held for the user.
    fake.state().roms.remove(&4);
    fake.state().roms.remove(&3);
    let report = svc.refresh(&|_| {}).await.unwrap();
    assert_eq!((report.games_removed, report.removals_held), (0, 3));
    assert!(!report.removals_skipped);
    assert_eq!(live(&db), vec![1, 2, 3, 4, 5]);

    // The user agrees.
    let report = svc.confirm_removals().await.unwrap();
    assert_eq!(report.games_removed, 3);
    assert_eq!(live(&db), vec![1, 2]);
    // The platform without games left goes too.
    {
        let conn = db.lock().unwrap();
        let names: Vec<String> = query::platforms(&conn, SERVER)
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(
            names,
            vec!["Game Boy", "PlayStation"],
            "Zeta is orphaned, so still shown"
        );
        let removed: Option<String> = conn
            .query_row("SELECT removed_at FROM platform WHERE id = 2", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(removed.is_none(), "snes is still listed by the server");
    }

    // A game the server lists again with an old updated_at is fetched back
    // (the delta alone would never see it).
    fake.add_rom(4, 2, "Delta", "2020-01-01T00:00:00+00:00");
    let report = svc.refresh(&|_| {}).await.unwrap();
    assert_eq!(report.games_added, 1);
    assert_eq!(live(&db), vec![1, 2, 4]);

    // Never deletes files: the orphaned install record is untouched.
    assert_eq!(install_state(&db, 6), "orphaned");
}

#[tokio::test]
async fn per_user_data_is_refreshed_separately() {
    let (_server, fake, db, svc) = synced("5.5.0-beta.1").await;
    // Move the watermark well past every game, so the catalog delta (which
    // also carries user data) returns nothing and only the user passes run.
    db.lock()
        .unwrap()
        .execute(
            "UPDATE sync_watermark SET value = '2026-11-01T20:00:00.000000Z' WHERE entity = 'roms'",
            [],
        )
        .unwrap();
    // Played elsewhere: RomM does not bump the game's updated_at.
    fake.set_rom(2, |r| {
        r["rom_user"] =
            json!({"id": 9, "rom_id": 2, "last_played": "2026-11-20T08:00:00+00:00", "rating": 8});
    });
    // An installed game's rating changes.
    install(&db, 5, "installed");
    fake.set_rom(5, |r| {
        r["rom_user"] = json!({"id": 10, "rom_id": 5, "rating": 4})
    });
    let report = svc.refresh(&|_| {}).await.unwrap();
    assert_eq!(report, SyncReport::default(), "no catalog change");
    {
        let conn = db.lock().unwrap();
        let recent = query::recently_played(&conn, SERVER, 10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].id, 2);
        assert_eq!(
            recent[0].last_played.as_deref(),
            Some("2026-11-20T08:00:00.000000Z")
        );
        let rating: i64 = conn
            .query_row("SELECT rating FROM game_user WHERE game_id = 5", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(rating, 4);
    }

    // The daily pass covers everything else, once a day.
    fake.set_rom(1, |r| {
        r["rom_user"] = json!({"id": 11, "rom_id": 1, "hidden": true})
    });
    svc.refresh(&|_| {}).await.unwrap();
    assert_eq!(
        db.lock()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM game_user WHERE game_id = 1",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        0,
        "the daily pass already ran with the full sync"
    );
    db.lock()
        .unwrap()
        .execute(
            "UPDATE library_job SET last_run_at = '2000-01-01T00:00:00.000000Z' WHERE job = 'user_data'",
            [],
        )
        .unwrap();
    svc.refresh(&|_| {}).await.unwrap();
    let conn = db.lock().unwrap();
    let (total, games) = query::games(&conn, SERVER, &GameQuery::default(), 0, 10).unwrap();
    assert_eq!(total, 5, "the game hidden in RomM is not listed");
    assert!(games.iter().all(|g| g.id != 1));
    assert!(query::game(&conn, SERVER, GameId(1)).unwrap().is_some());
}

#[tokio::test]
async fn refresh_without_a_full_sync_runs_one() {
    let (_server, fake, client) = fake::start("5.4.1").await;
    seed(&fake);
    let db = db();
    let svc = service(&db, client);
    let report = svc.refresh(&|_| {}).await.unwrap();
    assert!(report.full);
    assert_eq!(report.games_added, 6);
}

#[tokio::test]
async fn an_offline_server_fails_the_sync_and_keeps_the_mirror() {
    let (_server, _fake, db, _svc) = synced("5.5.0-beta.1").await;
    // A client for an address that refuses connections.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let dead = rd_romm::RommClient::with_token(
        rd_romm::ServerUrl::parse(&format!("http://127.0.0.1:{port}")).unwrap(),
        rd_romm::ClientConfig::default(),
        rd_romm::ApiToken::new("rmm_test").unwrap(),
    )
    .unwrap();
    let svc = service(&db, dead);
    let err = svc.refresh(&|_| {}).await.unwrap_err();
    let romm = err
        .downcast_ref::<rd_romm::RommError>()
        .expect("a RomM error");
    assert!(romm.is_offline(), "{romm:?}");
    assert_eq!(live(&db).len(), 6);

    // Favourites still work offline: they wait as intents.
    svc.set_favorite(GameId(1), true).await.unwrap();
    assert!(favorite(&db, 1));
    assert_eq!(pending(&db), 1);
    assert_eq!(svc.flush_intents().await.unwrap(), 0);
    assert_eq!(pending(&db), 1);
}

#[tokio::test]
async fn fetch_detail_caches_the_response() {
    let (_server, fake, db, svc) = synced("5.5.0-beta.1").await;
    fake.set_rom(3, |r| r["summary"] = json!("A detailed summary"));
    let raw = svc.fetch_detail(GameId(3)).await.unwrap();
    assert_eq!(raw["summary"], "A detailed summary");
    assert!(raw.get("user_saves").is_some());
    {
        let conn = db.lock().unwrap();
        let cached = query::detail_json(&conn, SERVER, GameId(3))
            .unwrap()
            .unwrap();
        assert_eq!(cached, raw);
        assert!(
            query::detail_json(&conn, SERVER, GameId(4))
                .unwrap()
                .is_none()
        );
    }
    let err = svc.fetch_detail(GameId(999)).await.unwrap_err();
    assert!(
        err.downcast_ref::<rd_romm::RommError>()
            .is_some_and(|e| e.is_not_found())
    );
}

fn favorite(db: &Db, game: i64) -> bool {
    query::game(&db.lock().unwrap(), SERVER, GameId(game))
        .unwrap()
        .unwrap()
        .favorite
}

fn pending(db: &Db) -> i64 {
    db.lock()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM pending_intent", [], |r| r.get(0))
        .unwrap()
}

fn server_favorites(fake: &Fake) -> Vec<i64> {
    let s = fake.state();
    let fav = s
        .collections
        .values()
        .find(|c| c["is_favorite"] == true)
        .expect("a favourites collection on the server");
    fav["rom_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn favourites_go_to_the_server_or_wait_offline() {
    let (_server, fake, db, svc) = synced("5.5.0-beta.1").await;

    // Online, with no favourites collection yet: it is created.
    svc.set_favorite(GameId(1), true).await.unwrap();
    assert_eq!(server_favorites(&fake), vec![1]);
    assert!(favorite(&db, 1));
    assert_eq!(pending(&db), 0);
    svc.set_favorite(GameId(1), false).await.unwrap();
    assert!(server_favorites(&fake).is_empty());
    assert!(!favorite(&db, 1));

    // Offline: the mirror changes at once and the change waits.
    fake.fail("/api/collections", 503);
    svc.set_favorite(GameId(2), true).await.unwrap();
    svc.set_favorite(GameId(3), true).await.unwrap();
    svc.set_favorite(GameId(3), false).await.unwrap();
    svc.set_favorite(GameId(4), true).await.unwrap();
    assert!(favorite(&db, 2) && !favorite(&db, 3) && favorite(&db, 4));
    assert_eq!(pending(&db), 3, "the two changes to game 3 coalesce");
    assert_eq!(svc.flush_intents().await.unwrap(), 0);
    let favs = GameQuery {
        favorites_only: true,
        ..GameQuery::default()
    };
    assert_eq!(
        query::games(&db.lock().unwrap(), SERVER, &favs, 0, 10)
            .unwrap()
            .0,
        2
    );

    // Back online: a refresh brings the server's (older) membership, but the
    // unsent changes stay visible; then they are replayed in order.
    fake.heal();
    svc.refresh(&|_| {}).await.unwrap();
    assert!(favorite(&db, 2) && favorite(&db, 4));
    assert_eq!(svc.flush_intents().await.unwrap(), 3);
    assert_eq!(pending(&db), 0);
    assert_eq!(server_favorites(&fake), vec![2, 4]);
    assert!(favorite(&db, 2) && !favorite(&db, 3) && favorite(&db, 4));

    // A change the server refuses for good is undone locally.
    let fav_id = fake
        .state()
        .collections
        .values()
        .find(|c| c["is_favorite"] == true)
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    fake.fail(&format!("/api/collections/{fav_id}/roms"), 403);
    let err = svc.set_favorite(GameId(5), true).await.unwrap_err();
    assert!(err.to_string().contains("refused"), "{err}");
    assert!(!favorite(&db, 5));
    assert_eq!(pending(&db), 0);
}

#[tokio::test]
async fn an_existing_favourites_collection_is_reused() {
    let (_server, fake, db, svc) = synced("5.4.1").await;
    // Someone else's public favourites must not be used.
    fake.state().collections.insert(
        70,
        json!({"id": 70, "name": "Favourites", "rom_ids": [6], "is_favorite": true, "is_public": true,
               "owner_username": "bob", "user_id": 2, "updated_at": T0}),
    );
    fake.add_collection(71, "Favourites", &[5], true);
    svc.set_favorite(GameId(1), true).await.unwrap();
    let s = fake.state();
    assert_eq!(s.collections[&71]["rom_ids"], json!([5, 1]));
    assert_eq!(s.collections[&70]["rom_ids"], json!([6]));
    assert_eq!(s.collections.len(), 3, "no new collection");
    drop(s);
    assert!(favorite(&db, 1) && favorite(&db, 5) && !favorite(&db, 6));
}

#[test]
fn timestamps_sort_as_text() {
    let a = crate::ts(&Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap());
    assert_eq!(a, "2026-01-02T03:04:05.000000Z");
    assert!(a < crate::ts(&Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 6).unwrap()));
}
