//! Unit tests of `rd-romm` against a mock server (wiremock): error mapping,
//! device-flow polling, Range resume, the snapshot `missing` retry, the
//! timestamp quirk and the 5.4/5.5 differences.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use chrono::{TimeZone, Utc};
use rd_model::{DeviceId, FileId, GameId, PlatformId};
use rd_romm::*;
use serde_json::{Value, json};
use wiremock::matchers::{
    body_partial_json, body_string_contains, header, method, path, query_param,
};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

const TOKEN: &str = "rmm_0000000000000000000000000000000000000000000000000000000000000000";

async fn setup(version: &str) -> (MockServer, RommClient) {
    let server = MockServer::start().await;
    let client = RommClient::with_token(
        ServerUrl::parse(&server.uri()).unwrap(),
        ClientConfig::default(),
        ApiToken::new(TOKEN).unwrap(),
    )
    .unwrap();
    client.set_server_info(ServerInfo::from_json(json!({"SYSTEM": {"VERSION": version}})).unwrap());
    (server, client)
}

fn rom_json(id: i64) -> Value {
    json!({
        "id": id, "platform_id": 1, "platform_slug": "gb", "platform_fs_slug": "gb",
        "name": format!("Game {id}"), "fs_name": format!("Game {id}.gb"),
        "files": [{"id": id * 10, "rom_id": id, "file_name": format!("Game {id}.gb"), "file_size_bytes": 4}],
        "updated_at": "2026-11-30T17:43:41+00:00"
    })
}

fn snapshot_json(id: i64) -> Value {
    json!({
        "id": id, "digest": "sha256:00", "kind": "channel", "parent_snapshot_id": null,
        "channel_id": "0193a5a0-0000-7000-8000-000000000001", "device": {"id": "dev", "name": "Thor", "client": "RommDeck", "is_own": true},
        "rom_id": 1, "is_hardcore": false, "is_pinned": false, "pin_count": 0, "is_public": false,
        "created_at": "2026-11-30T17:43:41+00:00", "held_by": [],
        "save": {"id": 77, "file_name": "Game.srm", "file_size_bytes": 4, "content_hash": "abc", "identity_hash": "abc",
                 "shape": "SINGLE", "format": "native", "emulator": "snes9x", "emulator_version": null,
                 "core": null, "core_version": null, "download_path": "/api/saves/77/content", "screenshot": null},
        "states": {"snes9x": {"1": {"id": 88, "file_name": "Game.state1", "file_size_bytes": 8, "content_hash": "def",
                                    "emulator_version": null, "core_version": null, "download_path": "/x", "screenshot": null}}},
        "thumbnail": null
    })
}

// ---- error mapping ---------------------------------------------------------

#[tokio::test]
async fn maps_http_errors_to_typed_variants() {
    let (server, client) = setup("5.4.1").await;
    let cases: Vec<(i64, ResponseTemplate)> = vec![
        (
            1,
            ResponseTemplate::new(401).set_body_json(json!({"detail": "Not authenticated"})),
        ),
        (
            2,
            ResponseTemplate::new(403).set_body_json(json!({"detail": "Forbidden"})),
        ),
        (
            3,
            ResponseTemplate::new(404).set_body_json(json!({"detail": "Rom with ID 3 not found"})),
        ),
        (
            4,
            ResponseTemplate::new(409).set_body_json(json!({"detail": "busy", "extra": 1})),
        ),
        (5, ResponseTemplate::new(413)),
        (
            6,
            ResponseTemplate::new(429).insert_header("retry-after", "7"),
        ),
        (
            7,
            ResponseTemplate::new(422).set_body_json(json!({"detail": [{"loc": ["path", "id"]}]})),
        ),
        (
            8,
            ResponseTemplate::new(503).set_body_string("<html>down</html>"),
        ),
        (
            9,
            ResponseTemplate::new(200).set_body_string("<!doctype html><html></html>"),
        ),
        (
            10,
            ResponseTemplate::new(200).set_body_json(json!({"id": "not a number"})),
        ),
    ];
    for (id, resp) in cases {
        Mock::given(method("GET"))
            .and(path(format!("/api/roms/{id}")))
            .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
            .respond_with(resp)
            .mount(&server)
            .await;
    }
    let err = |id| {
        let client = client.clone();
        async move { client.rom_detail(GameId(id)).await.unwrap_err() }
    };
    assert!(matches!(err(1).await, RommError::Unauthorized));
    assert!(matches!(err(2).await, RommError::Forbidden { detail: Some(d) } if d == "Forbidden"));
    let e = err(3).await;
    assert!(e.is_not_found() && e.status() == Some(404));
    match err(4).await {
        RommError::Conflict { detail, body } => {
            assert_eq!(detail.as_deref(), Some("busy"));
            assert_eq!(body.unwrap()["extra"], 1);
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(err(5).await, RommError::TooLarge));
    assert!(matches!(
        err(6).await,
        RommError::RateLimited { retry_after: Some(d) } if d == Duration::from_secs(7)
    ));
    assert!(matches!(
        err(7).await,
        RommError::BadRequest { status: 422, .. }
    ));
    let e = err(8).await;
    assert!(
        matches!(
            e,
            RommError::Server {
                status: 503,
                detail: None
            }
        ) && e.is_retryable()
    );
    assert!(matches!(err(9).await, RommError::NotRomm));
    assert!(matches!(err(10).await, RommError::Decode { .. }));
}

#[tokio::test]
async fn heartbeat_reads_capabilities_and_rejects_non_romm() {
    let (server, client) = setup("5.4.1").await;
    Mock::given(method("GET"))
        .and(path("/api/heartbeat"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "SYSTEM": {"VERSION": "5.5.0-beta.1"},
            "FILESYSTEM": {"TITLE_ID_EXTRACTION_ENABLED": true},
            "SAVE_SYNC": {"SNAPSHOT_RETENTION": 10, "SNAPSHOT_BRANCH_LIFETIME_DAYS": 30}
        })))
        .mount(&server)
        .await;
    let info = client.heartbeat().await.unwrap();
    assert!(info.save_sync_v2 && info.title_id_extraction && info.supports_rom_ids_filter());
    assert_eq!(
        client.cached_server_info().unwrap().version_string,
        "5.5.0-beta.1"
    );

    let html = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>router login</html>"))
        .mount(&html)
        .await;
    let other = RommClient::new(
        ServerUrl::parse(&html.uri()).unwrap(),
        ClientConfig::default(),
    )
    .unwrap();
    assert!(matches!(other.heartbeat().await, Err(RommError::NotRomm)));
}

#[tokio::test]
async fn unreachable_server_is_offline() {
    let config = ClientConfig {
        connect_timeout: Duration::from_secs(2),
        ..ClientConfig::default()
    };
    let client = RommClient::new(ServerUrl::parse("http://127.0.0.1:9").unwrap(), config).unwrap();
    let err = client.heartbeat().await.unwrap_err();
    assert!(err.is_offline(), "{err:?}");
    assert!(
        !err.to_string().contains("127.0.0.1"),
        "errors must not carry the URL: {err}"
    );
}

#[tokio::test]
async fn tokens_stay_out_of_debug_output() {
    let (_server, client) = setup("5.4.1").await;
    let shown = format!("{client:?} {:?}", ApiToken::new(TOKEN).unwrap());
    assert!(!shown.contains("rmm_0"), "{shown}");
}

// ---- device flow -------------------------------------------------------------

async fn mount_init(server: &MockServer, interval: i64, expires_in: i64) {
    Mock::given(method("POST"))
        .and(path("/api/auth/device/init"))
        .and(body_partial_json(json!({"client_device_identifier": "install-1", "client": "RommDeck"})))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "device_code": "d".repeat(64), "user_code": "ABCD2345",
            "verification_path": "/pair/device", "verification_path_complete": "/pair/device?user_code=ABCD2345",
            "expires_in": expires_in, "interval": interval
        })))
        .mount(server)
        .await;
}

fn poll_answer(detail: &str) -> ResponseTemplate {
    ResponseTemplate::new(400).set_body_json(json!({ "detail": detail }))
}

#[tokio::test]
async fn device_flow_polls_through_pending_and_slow_down() {
    let (server, client) = setup("5.4.1").await;
    mount_init(&server, 0, 600).await;
    Mock::given(method("POST"))
        .and(path("/api/auth/device/token"))
        .respond_with(poll_answer("authorization_pending"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/auth/device/token"))
        .respond_with(poll_answer("slow_down"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/auth/device/token"))
        .and(body_partial_json(json!({"device_code": "d".repeat(64)})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": TOKEN, "device_id": "5f0c-device", "scopes": ["roms.read"], "expires_at": null
        })))
        .mount(&server)
        .await;

    let request = DeviceAuthRequest::new("install-1", "Test Deck");
    assert!(
        request
            .requested_scopes
            .iter()
            .any(|s| s == "devices.write")
    );
    let auth = client.start_device_authorization(&request).await.unwrap();
    assert_eq!(auth.user_code, "ABCD2345");
    assert!(
        auth.verification_url_complete(client.server())
            .as_str()
            .ends_with("/pair/device?user_code=ABCD2345")
    );
    let options = DevicePollOptions {
        slow_down_step: Duration::from_millis(150),
        min_interval: Duration::from_millis(10),
    };
    let started = Instant::now();
    let token = client
        .wait_for_device_token_with(&auth, &options)
        .await
        .unwrap();
    assert!(
        started.elapsed() >= Duration::from_millis(150),
        "slow_down must widen the interval"
    );
    assert_eq!(token.device_id, DeviceId("5f0c-device".into()));
    assert_eq!(token.token.expose(), TOKEN);
    assert_eq!(token.token_id, None, "5.4.1 sends no token id");
    let polls = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == "/api/auth/device/token")
        .count();
    assert_eq!(polls, 3);
}

#[tokio::test]
async fn device_flow_reports_denial_and_expiry() {
    for (detail, expect_denied) in [("access_denied", true), ("expired_token", false)] {
        let (server, client) = setup("5.4.1").await;
        mount_init(&server, 0, 600).await;
        Mock::given(method("POST"))
            .and(path("/api/auth/device/token"))
            .respond_with(poll_answer(detail))
            .mount(&server)
            .await;
        let auth = client
            .start_device_authorization(&DeviceAuthRequest::new("install-1", "Deck"))
            .await
            .unwrap();
        let polled = client.poll_device_token(&auth).await.unwrap();
        let err = client.wait_for_device_token(&auth).await.unwrap_err();
        if expect_denied {
            assert!(matches!(polled, DevicePoll::Denied));
            assert!(matches!(err, RommError::AccessDenied));
        } else {
            assert!(matches!(polled, DevicePoll::Expired));
            assert!(matches!(err, RommError::ExpiredToken));
        }
    }
    // A code whose lifetime is over is not polled at all.
    let (server, client) = setup("5.4.1").await;
    mount_init(&server, 5, 0).await;
    let auth = client
        .start_device_authorization(&DeviceAuthRequest::new("install-1", "Deck"))
        .await
        .unwrap();
    assert!(matches!(
        client.wait_for_device_token(&auth).await,
        Err(RommError::ExpiredToken)
    ));
}

// ---- downloads ----------------------------------------------------------------

#[tokio::test]
async fn download_resumes_with_range_and_if_range() {
    let (server, client) = setup("5.4.1").await;
    let body: Vec<u8> = (0..200u32).map(|i| (i % 251) as u8).collect();
    // The awkward name is percent-encoded segment by segment.
    let file_path = "/api/roms/5/files/content/Game%20%231%20%5BUSA%5D%20%28Disc%201%29.bin";
    Mock::given(method("GET"))
        .and(path(file_path))
        .and(header("range", "bytes=100-"))
        .and(header("if-range", "\"etag-1\""))
        .and(header("accept-encoding", "identity"))
        .respond_with(
            ResponseTemplate::new(206)
                .insert_header("content-range", "bytes 100-199/200")
                .insert_header("etag", "\"etag-1\"")
                .set_body_bytes(body[100..].to_vec()),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(file_path))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("etag", "\"etag-2\"")
                .insert_header("last-modified", "Mon, 30 Nov 2026 17:43:02 GMT")
                .set_body_bytes(body.clone()),
        )
        .mount(&server)
        .await;
    let name = "Game #1 [USA] (Disc 1).bin";

    let full = client
        .download_rom_file(FileId(5), name, &DownloadRequest::full())
        .await
        .unwrap();
    assert_eq!(
        (full.kind, full.offset, full.total_length),
        (DownloadKind::Full, 0, Some(200))
    );
    assert_eq!(full.validator(), Some(Validator::ETag("\"etag-2\"".into())));
    assert_eq!(full.bytes().await.unwrap().as_ref(), &body[..]);

    let resume = DownloadRequest::resume(100, Some(Validator::ETag("\"etag-1\"".into())));
    let part = client
        .download_rom_file(FileId(5), name, &resume)
        .await
        .unwrap();
    assert_eq!(part.kind, DownloadKind::Partial);
    assert_eq!(
        (part.offset, part.total_length, part.content_length),
        (100, Some(200), Some(100))
    );
    assert_eq!(part.bytes().await.unwrap().as_ref(), &body[100..]);

    // The file changed: If-Range no longer matches and the server sends it whole.
    let stale = DownloadRequest::resume(100, Some(Validator::ETag("\"etag-old\"".into())));
    let again = client
        .download_rom_file(FileId(5), name, &stale)
        .await
        .unwrap();
    assert_eq!((again.kind, again.offset), (DownloadKind::Full, 0));
}

#[tokio::test]
async fn download_reports_unsatisfiable_range_and_errors() {
    let (server, client) = setup("5.4.1").await;
    Mock::given(method("GET"))
        .and(path("/api/roms/6/files/content/done.bin"))
        .and(header("range", "bytes=200-"))
        .respond_with(ResponseTemplate::new(416).insert_header("content-range", "bytes */200"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/roms/7/files/content/hidden.bin"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"detail": "File not found"})))
        .mount(&server)
        .await;
    let d = client
        .download_rom_file(FileId(6), "done.bin", &DownloadRequest::resume(200, None))
        .await
        .unwrap();
    assert_eq!(
        (d.kind, d.total_length),
        (DownloadKind::RangeNotSatisfiable, Some(200))
    );
    assert!(d.bytes().await.unwrap().is_empty());
    let err = client
        .download_rom_file(FileId(7), "hidden.bin", &DownloadRequest::full())
        .await
        .unwrap_err();
    assert!(err.is_not_found());
}

// ---- snapshots (5.5) -----------------------------------------------------------

/// Matches requests whose body does NOT contain a string.
struct BodyLacks(&'static str);

impl Match for BodyLacks {
    fn matches(&self, request: &Request) -> bool {
        !String::from_utf8_lossy(&request.body).contains(self.0)
    }
}

fn push_with_save_and_state() -> SnapshotPush {
    let mut manifest = SnapshotManifest::new(FileId(5));
    manifest.channel_id = Some(ChannelId(uuid::Uuid::nil()));
    manifest.expected_current_id = Tri::Null;
    manifest.save = ManifestSave::Hash {
        hash: "0".repeat(32),
        shape: SaveShape::Single,
        format: SaveFormat::Native,
    };
    manifest.states = BTreeMap::from([(
        "snes9x".to_owned(),
        BTreeMap::from([("1".to_owned(), "1".repeat(32))]),
    )]);
    let mut push = SnapshotPush::new(manifest);
    push.device_id = Some(DeviceId("dev-a".into()));
    push.save = Some(UploadFile::new("Game (USA).srm", b"SAVE-BYTES".to_vec()));
    push.states.insert(
        ("snes9x".into(), "1".into()),
        UploadFile::new("Game (USA).state1", b"STATE-BYTES".to_vec()),
    );
    push
}

#[tokio::test]
async fn snapshot_push_resends_only_the_missing_parts() {
    let (server, client) = setup("5.5.0-beta.1").await;
    Mock::given(method("POST"))
        .and(path("/api/snapshots"))
        .and(BodyLacks("name=\"save\""))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"missing": ["save"]})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/snapshots"))
        .and(query_param("device_id", "dev-a"))
        .and(body_string_contains(
            "name=\"save\"; filename=\"Game (USA).srm\"",
        ))
        .respond_with(ResponseTemplate::new(201).set_body_json(snapshot_json(42)))
        .mount(&server)
        .await;

    let outcome = client
        .push_snapshot(&push_with_save_and_state())
        .await
        .unwrap();
    let PushOutcome::Created(snap) = outcome else {
        panic!("expected Created, got {outcome:?}")
    };
    assert_eq!(snap.id, SnapshotId(42));
    assert_eq!(snap.states["snes9x"]["1"].id, StateId(88));

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    let first = String::from_utf8_lossy(&requests[0].body).into_owned();
    let second = String::from_utf8_lossy(&requests[1].body).into_owned();
    assert!(
        first.contains("name=\"manifest\"")
            && !first.contains("SAVE-BYTES")
            && !first.contains("STATE-BYTES")
    );
    assert!(second.contains("SAVE-BYTES"), "the missing save is re-sent");
    assert!(
        !second.contains("STATE-BYTES"),
        "content the server has is not re-sent"
    );
    let manifest_json = second
        .split("name=\"manifest\"\r\n\r\n")
        .nth(1)
        .unwrap()
        .split("\r\n--")
        .next()
        .unwrap();
    let manifest: Value = serde_json::from_str(manifest_json).unwrap();
    assert!(manifest["expected_current_id"].is_null());
    assert_eq!(manifest["save"]["hash"], "0".repeat(32));
}

#[tokio::test]
async fn snapshot_push_maps_200_and_409_answers() {
    let (server, client) = setup("5.5.0-beta.1").await;
    Mock::given(method("POST"))
        .and(path("/api/snapshots"))
        .and(query_param("device_id", "branch"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({
            "current": snapshot_json(50), "branch": snapshot_json(51), "reason": "moved"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/snapshots"))
        .and(query_param("device_id", "hardcore"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({"hardcore_downgrade": true})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/snapshots"))
        .and(query_param("device_id", "same"))
        .respond_with(ResponseTemplate::new(200).set_body_json(snapshot_json(50)))
        .mount(&server)
        .await;
    let push_as = |device: &str| {
        let mut p = push_with_save_and_state();
        p.device_id = Some(DeviceId(device.into()));
        p.upload_eagerly = true;
        p
    };
    match client.push_snapshot(&push_as("branch")).await.unwrap() {
        PushOutcome::Branched {
            current,
            branch,
            reason,
        } => {
            assert_eq!(current.unwrap().id, SnapshotId(50));
            assert_eq!(branch.id, SnapshotId(51));
            assert_eq!(reason, ConflictReason::Moved);
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        client.push_snapshot(&push_as("hardcore")).await.unwrap(),
        PushOutcome::HardcoreDowngradeRefused
    ));
    let unchanged = client.push_snapshot(&push_as("same")).await.unwrap();
    assert!(matches!(unchanged, PushOutcome::Unchanged(ref s) if s.id == SnapshotId(50)));
    assert_eq!(
        unchanged.snapshot().unwrap().save.as_ref().unwrap().shape,
        Some(SaveShape::Single)
    );
}

// ---- saves -------------------------------------------------------------------

#[tokio::test]
async fn save_upload_maps_409_to_a_conflict() {
    let (server, client) = setup("5.4.1").await;
    Mock::given(method("POST"))
        .and(path("/api/saves"))
        .and(query_param("rom_id", "3"))
        .and(query_param("slot", "autosave"))
        .and(query_param("overwrite", "false"))
        .and(query_param("device_id", "dev-a"))
        .and(query_param("content_hash", "a".repeat(32).as_str()))
        .and(body_string_contains(
            "name=\"saveFile\"; filename=\"Pocket Farm (USA).srm\"",
        ))
        .respond_with(
            ResponseTemplate::new(409)
                .set_body_json(json!({"detail": "Slot has a newer save since your last sync"})),
        )
        .mount(&server)
        .await;
    let mut upload = SaveUpload::new(
        GameId(3),
        UploadFile::new("Pocket Farm (USA).srm", b"SRAM".to_vec()),
    );
    upload.device_id = Some(DeviceId("dev-a".into()));
    upload.content_hash = Some("a".repeat(32));
    match client.upload_save(&upload).await.unwrap_err() {
        RommError::Conflict { detail, .. } => assert!(detail.unwrap().contains("newer save")),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn play_sessions_go_in_whole_seconds_and_batches_of_100() {
    let (server, client) = setup("5.4.1").await;
    Mock::given(method("POST"))
        .and(path("/api/play-sessions"))
        .respond_with(|req: &Request| {
            let body: Value = serde_json::from_slice(&req.body).unwrap();
            let n = body["sessions"].as_array().unwrap().len();
            let results: Vec<Value> = (0..n)
                .map(|i| json!({"index": i, "status": "created", "id": i}))
                .collect();
            ResponseTemplate::new(201)
                .set_body_json(json!({"results": results, "created_count": n, "skipped_count": 0}))
        })
        .mount(&server)
        .await;
    let start =
        Utc.with_ymd_and_hms(2026, 11, 30, 12, 0, 0).unwrap() + chrono::Duration::milliseconds(750);
    let sessions: Vec<PlaySessionEntry> = (0..150)
        .map(|i| PlaySessionEntry {
            rom_id: Some(GameId(1)),
            save_slot: None,
            start_time: start + chrono::Duration::minutes(i),
            end_time: start + chrono::Duration::minutes(i) + chrono::Duration::seconds(30),
            duration_ms: 30_000,
        })
        .collect();
    let ingest = client
        .record_play_sessions(Some(&DeviceId("dev".into())), &sessions)
        .await
        .unwrap();
    assert_eq!(ingest.created_count, 150);
    assert_eq!(ingest.results.last().unwrap().index, 149);
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    let first: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(first["sessions"].as_array().unwrap().len(), 100);
    assert_eq!(first["device_id"], "dev");
    assert_eq!(first["sessions"][0]["start_time"], "2026-11-30T12:00:00Z");
}

// ---- timestamps --------------------------------------------------------------

#[tokio::test]
async fn zone_less_timestamps_are_read_as_utc() {
    let (server, client) = setup("5.4.1").await;
    Mock::given(method("GET"))
        .and(path("/api/platforms"))
        .and(query_param("updated_after", "2026-11-01T00:00:00Z"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {"id": 1, "slug": "gb", "fs_slug": "gb", "name": "Game Boy", "rom_count": 2,
             "updated_at": "2026-11-30 17:43:41", "created_at": "2026-11-30T17:43:41.123456"},
            {"id": 2, "slug": "nes", "fs_slug": "nes", "name": "NES", "rom_count": null,
             "updated_at": "2026-11-30T18:43:41+01:00", "created_at": "garbage", "new_field": [1, 2]}
        ])))
        .mount(&server)
        .await;
    let since = Utc.with_ymd_and_hms(2026, 11, 1, 0, 0, 0).unwrap();
    let platforms = client.platforms(Some(since)).await.unwrap();
    let want = Utc.with_ymd_and_hms(2026, 11, 30, 17, 43, 41).unwrap();
    assert_eq!(platforms[0].updated_at, Some(want));
    assert_eq!(
        platforms[0].created_at.unwrap().timestamp_subsec_micros(),
        123_456
    );
    assert_eq!(platforms[1].updated_at, Some(want));
    assert_eq!(
        platforms[1].created_at, None,
        "garbage is dropped, not fatal"
    );
    assert_eq!(platforms[1].rom_count, 0);
}

// ---- 5.4 versus 5.5 hydration --------------------------------------------------

#[tokio::test]
async fn roms_by_ids_uses_rom_ids_on_55() {
    let (server, client) = setup("5.5.0-beta.1").await;
    Mock::given(method("GET"))
        .and(path("/api/roms"))
        .and(query_param("with_files", "true"))
        .and(query_param("with_provider_metadata", "false"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [rom_json(3), rom_json(1)], "total": null, "limit": 2, "offset": 0
        })))
        .mount(&server)
        .await;
    let roms = client.roms_by_ids(&[GameId(3), GameId(1)]).await.unwrap();
    assert_eq!(roms.iter().map(|r| r.id.0).collect::<Vec<_>>(), [3, 1]);
    assert_eq!(roms[0].files[0].id, FileId(30));
    let req = &server.received_requests().await.unwrap()[0];
    assert!(req.url.query().unwrap().contains("rom_ids=3&rom_ids=1"));
    assert!(client.roms_by_ids(&vec![GameId(1); 501]).await.is_err());
}

#[tokio::test]
async fn roms_by_ids_splits_a_batch_a_proxy_rejects_as_too_long() {
    let (server, client) = setup("5.5.0-beta.1").await;
    Mock::given(method("GET"))
        .and(path("/api/roms"))
        .respond_with(|req: &Request| {
            let ids: Vec<i64> = req
                .url
                .query_pairs()
                .filter(|(k, _)| k == "rom_ids")
                .map(|(_, v)| v.parse().unwrap())
                .collect();
            if ids.len() > 2 {
                return ResponseTemplate::new(414)
                    .set_body_string("<html>414 Request-URI Too Large</html>");
            }
            let items: Vec<Value> = ids.into_iter().map(rom_json).collect();
            ResponseTemplate::new(200).set_body_json(json!({"items": items, "total": null}))
        })
        .mount(&server)
        .await;
    let ids: Vec<GameId> = (1..=7).map(GameId).collect();
    let roms = client.roms_by_ids(&ids).await.unwrap();
    assert_eq!(
        roms.iter().map(|r| r.id).collect::<Vec<_>>(),
        ids,
        "order is kept"
    );
}

#[tokio::test]
async fn roms_by_ids_falls_back_per_id_on_54() {
    let (server, client) = setup("5.4.1").await;
    for id in [1, 2] {
        Mock::given(method("GET"))
            .and(path(format!("/api/roms/{id}/simple")))
            .respond_with(ResponseTemplate::new(200).set_body_json(rom_json(id)))
            .mount(&server)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/api/roms/3/simple"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({"detail": "not found"})))
        .mount(&server)
        .await;
    let roms = client
        .roms_by_ids(&[GameId(2), GameId(3), GameId(1)])
        .await
        .unwrap();
    assert_eq!(
        roms.iter().map(|r| r.id.0).collect::<Vec<_>>(),
        [2, 1],
        "hidden ROM 3 is skipped"
    );
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .all(|r| r.url.path() != "/api/roms"),
        "5.4 ignores rom_ids, so it must not be used"
    );
}

#[tokio::test]
async fn fetch_roms_pages_by_id_on_54_and_catches_up() {
    let (server, client) = setup("5.4.1").await;
    // The id snapshot (name order).
    Mock::given(method("GET"))
        .and(path("/api/roms"))
        .and(query_param("with_rom_id_index", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [rom_json(3)], "total": 3, "limit": 1, "offset": 0, "rom_id_index": [3, 1, 2]
        })))
        .mount(&server)
        .await;
    // Stable paging by id; ROM 2 moved out of the page (renamed mid-sync), and
    // ROM 9 is new since the snapshot.
    Mock::given(method("GET"))
        .and(path("/api/roms"))
        .and(query_param("order_by", "id"))
        .and(query_param("offset", "0"))
        .and(query_param("platform_ids", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [rom_json(1), rom_json(3), rom_json(9)], "total": null, "limit": 500, "offset": 0
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/roms/2/simple"))
        .respond_with(ResponseTemplate::new(200).set_body_json(rom_json(2)))
        .mount(&server)
        .await;
    let mut fetcher = client.fetch_roms(RomFilter::platform(PlatformId(1)));
    let first = fetcher.next_batch().await.unwrap().unwrap();
    assert_eq!(fetcher.total(), Some(3));
    assert_eq!(first.iter().map(|r| r.id.0).collect::<Vec<_>>(), [1, 3]);
    let second = fetcher.next_batch().await.unwrap().unwrap();
    assert_eq!(second.iter().map(|r| r.id.0).collect::<Vec<_>>(), [2]);
    assert!(fetcher.next_batch().await.unwrap().is_none());
    assert_eq!(fetcher.fetched(), 3);
}

// ---- concurrency -------------------------------------------------------------

#[tokio::test]
async fn at_most_four_api_calls_run_at_once() {
    let (server, client) = setup("5.4.1").await;
    Mock::given(method("GET"))
        .and(path("/api/roms/identifiers"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!([1]))
                .set_delay(Duration::from_millis(300)),
        )
        .mount(&server)
        .await;
    let started = Instant::now();
    let calls: Vec<_> = (0..8).map(|_| client.rom_identifiers()).collect();
    for r in futures::future::join_all(calls).await {
        assert_eq!(r.unwrap(), vec![GameId(1)]);
    }
    // 8 calls of 300 ms, 4 at a time: two waves.
    assert!(
        started.elapsed() >= Duration::from_millis(590),
        "{:?}",
        started.elapsed()
    );
}
