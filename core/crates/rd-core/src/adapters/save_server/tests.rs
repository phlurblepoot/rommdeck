//! [`RommSaveServer`] against a mock RomM (wiremock): the rules in the module
//! docs, request by request.

use chrono::{TimeZone, Utc};
use rd_romm::{ApiToken, ClientConfig, RommClient, ServerInfo, ServerUrl};
use serde_json::{Value, json};
use wiremock::matchers::{body_partial_json, body_string_contains, method, path, query_param};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

use super::*;
use rd_sync::server::ManifestSave;

const TOKEN: &str = "rmm_test_token";
const GAME: GameId = GameId(7);

async fn setup(version: &str, v2: bool) -> (MockServer, RommSaveServer) {
    let server = MockServer::start().await;
    let client = RommClient::with_token(
        ServerUrl::parse(&server.uri()).unwrap(),
        ClientConfig::default(),
        ApiToken::new(TOKEN).unwrap(),
    )
    .unwrap();
    let mut hb = json!({"SYSTEM": {"VERSION": version}});
    if v2 {
        hb["SAVE_SYNC"] = json!({"SNAPSHOT_RETENTION": 10});
    }
    client.set_server_info(ServerInfo::from_json(hb).unwrap());
    (server, RommSaveServer::new(client))
}

fn save_json(id: i64, hash: &str) -> Value {
    json!({
        "id": id, "rom_id": GAME.0, "user_id": 1,
        "file_name": "Game [2026-11-30_17-43-41-000].srm", "file_name_no_tags": "Game.srm",
        "file_name_no_ext": "Game", "file_extension": "srm", "file_size_bytes": 4,
        "emulator": "snes9x", "slot": "autosave", "content_hash": hash,
        "origin_device_id": "dev-a", "channel_id": null,
        "device_syncs": [{"device_id": "dev-a", "device_name": "Thor",
                          "last_synced_at": "2026-11-30T17:43:41+00:00", "is_untracked": false, "is_current": true}],
        "created_at": "2026-11-30T17:43:41+00:00", "updated_at": "2026-11-30T17:43:42+00:00"
    })
}

fn snapshot_json(id: i64) -> Value {
    json!({
        "id": id, "digest": "sha256:00", "kind": "channel", "parent_snapshot_id": 3,
        "channel_id": "0193a5a0-0000-7000-8000-000000000001",
        "device": {"id": "dev-a", "name": "Thor", "client": "RommDeck", "is_own": true},
        "rom_id": GAME.0, "is_hardcore": false, "created_at": "2026-11-30T17:43:41+00:00", "held_by": [],
        "save": {"id": 77, "file_name": "save.sav", "file_size_bytes": 4, "content_hash": "abc",
                 "identity_hash": "abc", "shape": "SINGLE", "format": "native"},
        "states": {}
    })
}

fn upload(overwrite: bool, limit: Option<u32>) -> UploadSave {
    UploadSave {
        rom_id: GAME,
        slot: "autosave".into(),
        emulator: "snes9x".into(),
        file_name: "Game.srm".into(),
        device_id: "dev-a".into(),
        content_hash: "abc".into(),
        overwrite,
        autocleanup_limit: limit,
        session_id: Some(12),
        bytes: b"SAVE".to_vec(),
    }
}

/// Matches requests that do not have a query parameter.
struct NoQueryParam(&'static str);

impl Match for NoQueryParam {
    fn matches(&self, request: &Request) -> bool {
        !request.url.query_pairs().any(|(k, _)| k == self.0)
    }
}

/// Matches multipart bodies that do not contain a text.
struct BodyLacks(&'static str);

impl Match for BodyLacks {
    fn matches(&self, request: &Request) -> bool {
        !String::from_utf8_lossy(&request.body).contains(self.0)
    }
}

#[test]
fn errors_map_to_the_engine_rules() {
    assert!(matches!(
        map_error(RommError::Timeout),
        ServerError::Offline(_)
    ));
    assert_eq!(
        map_error(RommError::Unauthorized),
        ServerError::Unauthorized
    );
    assert!(matches!(
        map_error(RommError::Conflict {
            detail: Some("moved".into()),
            body: None
        }),
        ServerError::Conflict(d) if d == "moved"
    ));
    assert!(matches!(
        map_error(RommError::Server {
            status: 503,
            detail: None
        }),
        ServerError::Offline(_)
    ));
    assert!(matches!(
        map_error(RommError::Server {
            status: 500,
            detail: None
        }),
        ServerError::Http { status: 500, .. }
    ));
    assert!(matches!(
        map_error(RommError::NotFound { detail: None }),
        ServerError::NotFound(_)
    ));
    assert!(matches!(
        map_error(RommError::Forbidden { detail: None }),
        ServerError::Http { status: 403, .. }
    ));
    assert!(matches!(
        map_error(RommError::NotRomm),
        ServerError::Protocol(_)
    ));
}

#[tokio::test]
async fn capabilities_follow_the_heartbeat() {
    let (_s, v54) = setup("5.4.1", false).await;
    assert!(!v54.capabilities().snapshots);
    let (_s, v55) = setup("5.5.0-beta.1", true).await;
    assert!(v55.capabilities().snapshots);
}

#[tokio::test]
async fn unreachable_server_is_offline() {
    // Port 9 (discard) on localhost: nothing listens there.
    let client = RommClient::with_token(
        ServerUrl::parse("http://127.0.0.1:9").unwrap(),
        ClientConfig::default(),
        ApiToken::new(TOKEN).unwrap(),
    )
    .unwrap();
    let server = RommSaveServer::new(client);
    let err = server.list_saves(GAME, "dev-a".into()).await.unwrap_err();
    assert!(matches!(err, ServerError::Offline(_)), "{err:?}");
}

#[tokio::test]
async fn uploads_send_the_guard_and_autocleanup() {
    let (server, s) = setup("5.4.1", false).await;
    Mock::given(method("POST"))
        .and(path("/api/saves"))
        .and(query_param("rom_id", "7"))
        .and(query_param("slot", "autosave"))
        .and(query_param("emulator", "snes9x"))
        .and(query_param("device_id", "dev-a"))
        .and(query_param("content_hash", "abc"))
        .and(query_param("session_id", "12"))
        .and(query_param("overwrite", "false"))
        .and(query_param("autocleanup", "true"))
        .and(query_param("autocleanup_limit", "50"))
        .and(body_string_contains("filename=\"Game.srm\""))
        .respond_with(ResponseTemplate::new(201).set_body_json(save_json(41, "abc")))
        .expect(1)
        .mount(&server)
        .await;
    let saved = s.upload_save(upload(false, Some(50))).await.unwrap();
    assert_eq!(saved.id, 41);
    assert_eq!(saved.rom_id, GAME);
    assert_eq!(saved.content_hash.as_deref(), Some("abc"));
    assert_eq!(saved.file_size_bytes, 4);
    assert_eq!(
        saved.updated_at,
        Utc.with_ymd_and_hms(2026, 11, 30, 17, 43, 42).unwrap()
    );
    assert_eq!(saved.device_syncs[0].device_name.as_deref(), Some("Thor"));
    assert!(saved.device_syncs[0].is_current);
}

#[tokio::test]
async fn upload_409_is_a_conflict_and_keep_mine_overwrites() {
    let (server, s) = setup("5.4.1", false).await;
    Mock::given(method("POST"))
        .and(path("/api/saves"))
        .and(query_param("overwrite", "false"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({"detail": "slot moved"})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/saves"))
        .and(query_param("overwrite", "true"))
        .and(NoQueryParam("autocleanup"))
        .respond_with(ResponseTemplate::new(200).set_body_json(save_json(42, "abc")))
        .mount(&server)
        .await;
    assert_eq!(
        s.upload_save(upload(false, None)).await.unwrap_err(),
        ServerError::Conflict("slot moved".into())
    );
    assert_eq!(s.upload_save(upload(true, None)).await.unwrap().id, 42);
}

#[tokio::test]
async fn downloads_are_never_optimistic_and_acks_carry_the_hash() {
    let (server, s) = setup("5.4.1", false).await;
    Mock::given(method("GET"))
        .and(path("/api/saves/41/content"))
        .and(query_param("device_id", "dev-b"))
        .and(query_param("optimistic", "false"))
        .and(query_param("session_id", "5"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"SAVE".to_vec()))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/saves/41/downloaded"))
        .and(body_partial_json(
            json!({"device_id": "dev-b", "content_hash": "abc"}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(save_json(41, "abc")))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(
        s.download_save(41, "dev-b".into(), Some(5)).await.unwrap(),
        b"SAVE"
    );
    s.ack_download(41, "dev-b".into(), "abc".into())
        .await
        .unwrap();
}

#[tokio::test]
async fn negotiate_round_trip() {
    let (server, s) = setup("5.4.1", false).await;
    Mock::given(method("POST"))
        .and(path("/api/sync/negotiate"))
        .and(body_partial_json(json!({
            "device_id": "dev-a", "rom_ids": [7], "emulators": ["snes9x"], "restore_unlisted": true,
            "saves": [{"rom_id": 7, "file_name": "Game.srm", "slot": "autosave", "emulator": "snes9x",
                       "content_hash": "abc", "file_size_bytes": 4}]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "session_id": 9,
            "operations": [
                {"action": "download", "rom_id": 7, "save_id": 41, "file_name": "Game.srm", "slot": "autosave",
                 "emulator": "snes9x", "reason": "server newer", "server_updated_at": "2026-11-30T17:43:41+00:00",
                 "server_content_hash": "def"},
                {"action": "teleport", "rom_id": 7, "file_name": "x", "reason": "from the future"}
            ],
            "total_upload": 0, "total_download": 1, "total_conflict": 0, "total_no_op": 0, "total_delete": 0
        })))
        .expect(1)
        .mount(&server)
        .await;
    let resp = s
        .negotiate(NegotiateRequest {
            device_id: "dev-a".into(),
            saves: vec![ClientSave {
                rom_id: GAME,
                file_name: "Game.srm".into(),
                slot: "autosave".into(),
                emulator: "snes9x".into(),
                content_hash: "abc".into(),
                updated_at: Utc.with_ymd_and_hms(2026, 11, 30, 17, 0, 0).unwrap(),
                file_size_bytes: 4,
            }],
            rom_ids: Some(vec![GAME]),
            emulators: Some(vec!["snes9x".into()]),
            restore_unlisted: true,
        })
        .await
        .unwrap();
    assert_eq!(resp.session_id, 9);
    assert_eq!(resp.operations[0].action, NegotiateAction::Download);
    assert_eq!(resp.operations[0].save_id, Some(41));
    assert_eq!(
        resp.operations[0].server_content_hash.as_deref(),
        Some("def")
    );
    // An unknown action carries no verdict.
    assert_eq!(resp.operations[1].action, NegotiateAction::NoOp);
}

#[tokio::test]
async fn session_completion_carries_play_sessions() {
    let (server, s) = setup("5.4.1", false).await;
    Mock::given(method("POST"))
        .and(path("/api/sync/sessions/9/complete"))
        .and(body_partial_json(json!({
            "operations_completed": 1, "operations_failed": 0,
            "play_sessions": [{"rom_id": 7, "start_time": "2026-11-30T17:00:00Z", "duration_ms": 60000}]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "session": {"id": 9, "device_id": "dev-a", "status": "COMPLETED"},
            "play_session_ingest": {"results": [{"index": 0, "status": "duplicate", "id": null}],
                                    "created_count": 0, "skipped_count": 1}
        })))
        .expect(1)
        .mount(&server)
        .await;
    let start = Utc.with_ymd_and_hms(2026, 11, 30, 17, 0, 0).unwrap();
    let ingest = s
        .complete_session(
            9,
            CompleteSession {
                operations_completed: 1,
                operations_failed: 0,
                play_sessions: vec![PlaySessionEntry {
                    rom_id: GAME,
                    save_slot: None,
                    start_time: start,
                    end_time: start + chrono::Duration::minutes(1),
                    duration_ms: 60_000,
                }],
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ingest.skipped_count, 1);
    assert_eq!(ingest.results[0].status, IngestStatus::Skipped);
}

fn manifest(expected: ExpectedCurrent) -> SnapshotManifest {
    SnapshotManifest {
        rom_file_id: 70,
        channel_id: Some("0193a5a0-0000-7000-8000-000000000001".into()),
        label: Some("default".into()),
        expected_current_id: expected,
        parent_snapshot_id: None,
        save: Some(ManifestSave {
            hash: "abc".into(),
            shape: "SINGLE".into(),
            format: "native".into(),
        }),
        states: Default::default(),
        is_hardcore: false,
        approve_hardcore_downgrade: false,
        emulator: Some("snes9x".into()),
        core: None,
    }
}

/// The `manifest` part of a recorded multipart push.
fn manifest_of(request: &Request) -> Value {
    let body = String::from_utf8_lossy(&request.body).into_owned();
    let json = body
        .split("name=\"manifest\"\r\n\r\n")
        .nth(1)
        .unwrap()
        .split("\r\n--")
        .next()
        .unwrap()
        .to_owned();
    serde_json::from_str(&json).unwrap()
}

#[tokio::test]
async fn snapshot_push_reports_missing_then_sends_the_part() {
    let (server, s) = setup("5.5.0-beta.1", true).await;
    Mock::given(method("POST"))
        .and(path("/api/snapshots"))
        .and(BodyLacks("name=\"save\""))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"missing": ["save"]})))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/snapshots"))
        .and(query_param("device_id", "dev-a"))
        .and(body_string_contains("name=\"save\"; filename=\"save.sav\""))
        .respond_with(ResponseTemplate::new(201).set_body_json(snapshot_json(42)))
        .mount(&server)
        .await;

    // First the manifest alone: the server asks for the save.
    let out = s
        .push_snapshot("dev-a".into(), manifest(ExpectedCurrent::Empty), vec![])
        .await
        .unwrap();
    assert_eq!(out, PushOutcome::Missing(vec!["save".into()]));
    // Then with the part, sent with the first request.
    let out = s
        .push_snapshot(
            "dev-a".into(),
            manifest(ExpectedCurrent::Id(3)),
            vec![SnapshotPart {
                name: "save".into(),
                bytes: b"SAVE-BYTES".to_vec(),
            }],
        )
        .await
        .unwrap();
    let PushOutcome::Created(snap) = out else {
        panic!("expected Created, got {out:?}")
    };
    assert_eq!(snap.id, 42);
    assert_eq!(snap.parent_snapshot_id, Some(3));
    assert_eq!(snap.device_name.as_deref(), Some("Thor"));
    let save = snap.save.unwrap();
    assert_eq!((save.id, save.shape.as_deref()), (77, Some("SINGLE")));

    let requests = server.received_requests().await.unwrap();
    // Manifest-only push (400), then one push with the save (201).
    let pushes: Vec<&Request> = requests
        .iter()
        .filter(|r| r.url.path() == "/api/snapshots")
        .collect();
    assert_eq!(pushes.len(), 2);
    let first = manifest_of(pushes[0]);
    assert!(first["expected_current_id"].is_null(), "Empty is null");
    assert!(first.get("parent_snapshot_id").is_none());
    assert_eq!(first["save"]["shape"], "SINGLE");
    assert_eq!(first["label"], "default");
    assert_eq!(manifest_of(pushes[1])["expected_current_id"], 3);
    assert!(String::from_utf8_lossy(&pushes[1].body).contains("SAVE-BYTES"));
}

#[tokio::test]
async fn snapshot_push_infer_omits_the_expected_current() {
    let (server, s) = setup("5.5.0-beta.1", true).await;
    Mock::given(method("POST"))
        .and(path("/api/snapshots"))
        .respond_with(ResponseTemplate::new(200).set_body_json(snapshot_json(50)))
        .mount(&server)
        .await;
    let out = s
        .push_snapshot("dev-a".into(), manifest(ExpectedCurrent::Infer), vec![])
        .await
        .unwrap();
    assert!(matches!(out, PushOutcome::Unchanged(ref snap) if snap.id == 50));
    let requests = server.received_requests().await.unwrap();
    assert!(
        manifest_of(&requests[0])
            .get("expected_current_id")
            .is_none()
    );
}

#[tokio::test]
async fn snapshot_push_maps_409_answers() {
    let (server, s) = setup("5.5.0-beta.1", true).await;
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
    let part = || {
        vec![SnapshotPart {
            name: "save".into(),
            bytes: b"S".to_vec(),
        }]
    };
    match s
        .push_snapshot("branch".into(), manifest(ExpectedCurrent::Id(1)), part())
        .await
        .unwrap()
    {
        PushOutcome::Branched { current, branch } => {
            assert_eq!(current.unwrap().id, 50);
            assert_eq!(branch.id, 51);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        s.push_snapshot("hardcore".into(), manifest(ExpectedCurrent::Id(1)), part())
            .await
            .unwrap(),
        PushOutcome::HardcoreDowngrade
    );
}

#[tokio::test]
async fn channels_are_listed_created_and_held() {
    let (server, s) = setup("5.5.0-beta.1", true).await;
    let channel = |id: &str, file: Value| {
        json!({"id": id, "label": "default", "is_hardcore": false, "is_own": true,
               "current_snapshot_id": 42, "rom_id": 7, "rom_file_id": file,
               "current": snapshot_json(42), "snapshot_count": 1})
    };
    Mock::given(method("GET"))
        .and(path("/api/channels"))
        .and(query_param("rom_file_id", "70"))
        .and(query_param("device_id", "dev-a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            channel("0193a5a0-0000-7000-8000-000000000001", json!(70)),
            channel("0193a5a0-0000-7000-8000-000000000002", Value::Null)
        ])))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/channels"))
        .and(body_partial_json(json!({
            "rom_file_id": 70, "label": "default", "id": "0193a5a0-0000-7000-8000-000000000003"
        })))
        .respond_with(
            ResponseTemplate::new(201)
                .set_body_json(channel("0193a5a0-0000-7000-8000-000000000003", json!(70))),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/snapshots/42"))
        .and(query_param("hold", "true"))
        .and(query_param("device_id", "dev-a"))
        .respond_with(ResponseTemplate::new(200).set_body_json(snapshot_json(42)))
        .expect(1)
        .mount(&server)
        .await;

    let channels = s.list_channels(vec![70], "dev-a".into()).await.unwrap();
    assert_eq!(channels.len(), 1, "the detached channel is left out");
    assert_eq!(channels[0].rom_file_id, 70);
    assert_eq!(channels[0].current_snapshot_id, Some(42));
    assert_eq!(
        channels[0]
            .current
            .as_ref()
            .unwrap()
            .save
            .as_ref()
            .unwrap()
            .id,
        77
    );

    let created = s
        .create_channel(
            70,
            "default".into(),
            "0193a5a0-0000-7000-8000-000000000003".into(),
        )
        .await
        .unwrap();
    assert_eq!(created.id, "0193a5a0-0000-7000-8000-000000000003");
    assert!(matches!(
        s.create_channel(70, "default".into(), "not-a-uuid".into())
            .await,
        Err(ServerError::Protocol(_))
    ));

    let held = s.get_snapshot(42, "dev-a".into(), true).await.unwrap();
    assert_eq!(held.kind, SnapshotKind::Channel);
}

#[tokio::test]
async fn unauthorized_and_proxy_errors() {
    let (server, s) = setup("5.4.1", false).await;
    Mock::given(method("GET"))
        .and(path("/api/saves"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/states"))
        .respond_with(ResponseTemplate::new(502))
        .mount(&server)
        .await;
    assert_eq!(
        s.list_saves(GAME, "dev-a".into()).await.unwrap_err(),
        ServerError::Unauthorized
    );
    assert!(matches!(
        s.list_states(GAME).await.unwrap_err(),
        ServerError::Offline(_)
    ));
}

#[tokio::test]
async fn play_sessions_post_with_the_device() {
    let (server, s) = setup("5.4.1", false).await;
    Mock::given(method("POST"))
        .and(path("/api/play-sessions"))
        .and(body_partial_json(json!({"device_id": "dev-a",
            "sessions": [{"rom_id": 7, "duration_ms": 1000}]})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "results": [{"index": 0, "status": "created", "id": 3}],
            "created_count": 1, "skipped_count": 0
        })))
        .expect(1)
        .mount(&server)
        .await;
    let start = Utc.with_ymd_and_hms(2026, 11, 30, 17, 0, 0).unwrap();
    let ingest = s
        .post_play_sessions(
            "dev-a".into(),
            vec![PlaySessionEntry {
                rom_id: GAME,
                save_slot: None,
                start_time: start,
                end_time: start + chrono::Duration::seconds(1),
                duration_ms: 1000,
            }],
        )
        .await
        .unwrap();
    assert_eq!(ingest.created_count, 1);
    assert_eq!(ingest.results[0].status, IngestStatus::Created);
    assert_eq!(ingest.results[0].id, Some(3));
}
