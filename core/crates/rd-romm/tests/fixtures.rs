//! Real responses recorded from the testbed (`tests/fixtures/record.py`) for
//! RomM 5.4.1 and 5.5.0-beta.1 must deserialise into rd-romm's types. Public
//! DTOs are parsed directly; responses rd-romm parses privately are replayed
//! through a mock server and read with the public client calls.

use std::path::PathBuf;

use rd_model::{FileId, GameId};
use rd_romm::*;
use serde::de::DeserializeOwned;
use serde_json::Value;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const V54: &str = "5.4.1";
const V55: &str = "5.5.0-beta.1";
const VERSIONS: [&str; 2] = [V54, V55];

fn raw(version: &str, name: &str) -> Value {
    let file: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "tests",
        "fixtures",
        version,
        &format!("{name}.json"),
    ]
    .iter()
    .collect();
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    serde_json::from_str(&text).unwrap()
}

fn parse<T: DeserializeOwned>(version: &str, name: &str) -> T {
    serde_json::from_value(raw(version, name)).unwrap_or_else(|e| panic!("{version}/{name}: {e}"))
}

async fn replay(version: &str, routes: &[(&str, &str, u16, &str)]) -> (MockServer, RommClient) {
    let server = MockServer::start().await;
    for (verb, route, status, fixture) in routes {
        Mock::given(method(*verb))
            .and(path(*route))
            .respond_with(ResponseTemplate::new(*status).set_body_json(raw(version, fixture)))
            .mount(&server)
            .await;
    }
    let client = RommClient::new(
        ServerUrl::parse(&server.uri()).unwrap(),
        ClientConfig::default(),
    )
    .unwrap();
    client.set_server_info(ServerInfo::from_json(raw(version, "heartbeat")).unwrap());
    (server, client)
}

#[test]
fn heartbeat() {
    for v in VERSIONS {
        let info = ServerInfo::from_json(raw(v, "heartbeat")).unwrap();
        assert_eq!(info.version_string, v);
        assert!(info.is_supported());
        assert_eq!(info.save_sync_v2, v == V55);
        assert_eq!(info.supports_rom_ids_filter(), v == V55);
        assert!(info.title_id_extraction && info.device_install);
        assert!(!info.oidc_enabled && !info.password_login_disabled);
        if v == V55 {
            assert_eq!(info.snapshot_retention, Some(10));
            assert_eq!(info.snapshot_branch_lifetime_days, Some(30));
        }
    }
}

#[test]
fn user_and_devices() {
    for v in VERSIONS {
        let me: User = parse(v, "users_me");
        assert_eq!(me.username, "admin");
        assert!(me.is_admin() && me.oauth_scopes.len() > 10);
        assert!(me.created_at.is_some());
        let devices: Vec<Device> = parse(v, "devices");
        assert!(
            devices
                .iter()
                .any(|d| d.client.as_deref() == Some("RommDeck"))
        );
        let reg: RegisteredDevice = parse(v, "device_register");
        assert!(!reg.device_id.0.is_empty());
    }
}

#[test]
fn platforms_and_identifiers() {
    for v in VERSIONS {
        let platforms: Vec<Platform> = parse(v, "platforms");
        assert_eq!(platforms.len(), 7);
        let gb = platforms.iter().find(|p| p.slug == "gb").unwrap();
        assert_eq!(
            (gb.fs_slug.as_str(), gb.rom_count, gb.label()),
            ("gb", 2, "Game Boy")
        );
        assert!(gb.updated_at.is_some() && gb.url_logo.is_some());
        let ids: Vec<rd_model::PlatformId> = parse(v, "platforms_identifiers");
        assert_eq!(ids.len(), platforms.len());
        let rom_ids: Vec<GameId> = parse(v, "roms_identifiers");
        assert!(rom_ids.len() >= 13);
        let _: Vec<rd_model::CollectionId> = parse(v, "collections_identifiers");
    }
}

#[test]
fn roms() {
    for v in VERSIONS {
        let twin: Rom = parse(v, "rom_simple");
        assert_eq!(twin.fs_name, "Twin Discs (USA)");
        assert!(twin.has_multiple_files && twin.files.len() == 4);
        assert!(
            twin.files
                .iter()
                .all(|f| f.sha1_hash.is_some() && f.category.as_deref() == Some("game"))
        );
        assert!(
            twin.files
                .iter()
                .all(|f| twin.file_rel_path(f) == f.file_name)
        );
        assert_eq!(twin.regions, vec!["USA".to_owned()]);
        assert!(twin.rom_user.as_ref().unwrap().is_placeholder());

        for page in ["roms_page", "roms_recently_played"] {
            let raw_page = raw(v, page);
            let items: Vec<Rom> = serde_json::from_value(raw_page["items"].clone()).unwrap();
            assert!(!items.is_empty(), "{v}/{page}");
        }
        let played: Vec<Rom> =
            serde_json::from_value(raw(v, "roms_recently_played")["items"].clone()).unwrap();
        assert!(
            played
                .iter()
                .all(|r| r.rom_user.as_ref().unwrap().last_played.is_some())
        );

        let props: RomUser = parse(v, "rom_props");
        assert!(props.backlogged && props.last_played.is_some() && !props.is_placeholder());

        for detail in ["rom_detail", "rom_detail_multi_file"] {
            let rom: Rom = parse(v, detail);
            assert!(!rom.files.is_empty(), "{v}/{detail}");
        }
        let detail = raw(v, "rom_detail");
        let saves: Vec<Save> = serde_json::from_value(detail["user_saves"].clone()).unwrap();
        let states: Vec<State> = serde_json::from_value(detail["user_states"].clone()).unwrap();
        assert!(!saves.is_empty() && !states.is_empty());
    }
}

#[tokio::test]
async fn rom_lists_through_the_client() {
    for v in VERSIONS {
        let (_s, client) = replay(v, &[("GET", "/api/roms", 200, "roms_id_index")]).await;
        let index = client.rom_id_index(&RomFilter::default()).await.unwrap();
        assert!(index.ids.len() >= 13, "{v}");
        assert_eq!(index.total, Some(index.ids.len() as i64));

        let (_s, client) = replay(v, &[("GET", "/api/roms", 200, "roms_page")]).await;
        let page = client
            .roms_page(&RomFilter::default(), 0, 50, true)
            .await
            .unwrap();
        assert!(page.items.len() >= 13 && page.items.iter().all(|r| !r.files.is_empty()));
    }
    let (_s, client) = replay(V55, &[("GET", "/api/roms", 200, "roms_by_ids")]).await;
    let items: Vec<Rom> = serde_json::from_value(raw(V55, "roms_by_ids")["items"].clone()).unwrap();
    let wanted: Vec<GameId> = items.iter().map(|r| r.id).collect();
    assert_eq!(wanted.len(), 5);
    let roms = client.roms_by_ids(&wanted).await.unwrap();
    assert_eq!(roms.iter().map(|r| r.id).collect::<Vec<_>>(), wanted);
}

#[test]
fn collections_and_firmware() {
    for v in VERSIONS {
        let regular: Vec<Collection> = parse(v, "collections");
        let fixture = regular
            .iter()
            .find(|c| c.name.starts_with("fixture-"))
            .unwrap();
        assert_eq!(fixture.rom_ids.len(), 2);
        assert!(!fixture.is_smart && fixture.updated_at.is_some());
        let added: Collection = parse(v, "collection_add_roms");
        assert_eq!(added.rom_ids.len(), 2);
        let smart: Vec<Collection> = parse(v, "collections_smart");
        let s = smart
            .iter()
            .find(|c| c.name.starts_with("fixture-smart-"))
            .unwrap();
        assert!(s.filter_criteria.is_some() && !s.rom_ids.is_empty());
        let firmware: Vec<Firmware> = parse(v, "firmware");
        assert!(
            firmware
                .iter()
                .any(|f| f.file_name == "scph-test.bin" && f.sha1_hash.is_some())
        );
    }
}

#[tokio::test]
async fn pairing_responses_through_the_client() {
    for v in VERSIONS {
        let (_s, client) = replay(
            v,
            &[
                ("POST", "/api/auth/device/init", 201, "device_auth_init"),
                ("POST", "/api/auth/device/token", 200, "device_auth_token"),
                (
                    "POST",
                    "/api/client-tokens/exchange",
                    200,
                    "client_token_exchange",
                ),
                ("POST", "/api/token", 200, "oauth_token"),
            ],
        )
        .await;
        let auth = client
            .start_device_authorization(&DeviceAuthRequest::new("x", "y"))
            .await
            .unwrap();
        assert_eq!(auth.user_code.len(), 8);
        assert_eq!(auth.interval.as_secs(), 5);
        assert_eq!(auth.expires_in.as_secs(), 600);
        let DevicePoll::Approved(token) = client.poll_device_token(&auth).await.unwrap() else {
            panic!("{v}: expected approval")
        };
        assert_eq!(
            token.token_id.is_some(),
            v == V55,
            "5.4.1 sends no token id"
        );
        assert_eq!(token.scopes.len(), DEFAULT_SCOPES.len());
        let exchanged = client.exchange_pair_code("ABCD-2345").await.unwrap();
        assert!(exchanged.device_id.is_none() && exchanged.token.is_client_token());
        let oauth = client
            .password_grant("admin", "x", DEFAULT_SCOPES)
            .await
            .unwrap();
        assert_eq!(oauth.expires_in.as_secs(), 1800);
        assert!(oauth.refresh_token.is_some());

        let (_s, client) = replay(
            v,
            &[(
                "POST",
                "/api/auth/device/token",
                400,
                "device_auth_token_pending",
            )],
        )
        .await;
        assert!(matches!(
            client.poll_device_token(&auth).await.unwrap(),
            DevicePoll::Pending
        ));
    }
}

#[test]
fn saves_states_and_sync() {
    for v in VERSIONS {
        let neg: NegotiateResponse = parse(v, "sync_negotiate");
        assert!(
            neg.operations
                .iter()
                .any(|o| o.action == SyncAction::Upload)
        );
        let up: Save = parse(v, "save_upload");
        assert_eq!(
            up.slot.as_deref().map(|s| s.starts_with("fixture-")),
            Some(true)
        );
        assert!(up.content_hash.is_some() && up.origin_device_id.is_some());
        assert!(
            up.file_name.contains(" [2026-"),
            "slotted names get a datetime tag"
        );
        let confirmed: Save = parse(v, "save_downloaded");
        assert_eq!(confirmed.id, up.id);
        let listed: Vec<Save> = parse(v, "saves_list");
        assert!(
            listed[0]
                .device_syncs
                .iter()
                .all(|d| d.is_current && d.last_synced_at.is_some())
        );

        let done: SyncCompleteResponse = parse(v, "sync_complete");
        assert_eq!(done.session.status, SyncSessionStatus::Completed);
        assert_eq!(done.play_session_ingest.unwrap().created_count, 1);

        let state: State = parse(v, "state_upload");
        let states: Vec<State> = parse(v, "states_list");
        let listed_state = states.iter().find(|s| s.id == state.id).unwrap();
        // 5.4.1 reports neither a content hash nor the origin device for states.
        assert_eq!(listed_state.content_hash.is_some(), v == V55);
        assert_eq!(listed_state.origin_device_id.is_some(), v == V55);
    }
}

#[tokio::test]
async fn save_conflict_through_the_client() {
    for v in VERSIONS {
        let (_s, client) = replay(v, &[("POST", "/api/saves", 409, "save_upload_conflict")]).await;
        let upload = SaveUpload::new(
            GameId(1),
            UploadFile::new("Pocket Farm (USA).srm", b"x".to_vec()),
        );
        match client.upload_save(&upload).await.unwrap_err() {
            RommError::Conflict { detail, .. } => {
                assert_eq!(
                    detail.as_deref(),
                    Some("Slot has a newer save since your last sync")
                )
            }
            other => panic!("{v}: {other:?}"),
        }
    }
}

#[test]
fn play_sessions_and_activity() {
    for v in VERSIONS {
        let first: PlaySessionIngest = parse(v, "play_sessions_ingest");
        assert_eq!((first.created_count, first.skipped_count), (1, 0));
        let dup: PlaySessionIngest = parse(v, "play_sessions_ingest_duplicate");
        assert_eq!((dup.created_count, dup.skipped_count), (0, 1));
        assert_eq!(dup.results[0].status, "duplicate");
        let listed: Vec<PlaySession> = parse(v, "play_sessions_list");
        assert!(
            listed
                .iter()
                .all(|s| s.start_time.is_some() && s.duration_ms > 0)
        );
        let act: ActivityEntry = parse(v, "activity_heartbeat");
        assert!(act.rom_id.is_some() && act.started_at.is_some());
    }
}

#[test]
fn channels_and_snapshots() {
    let channel: Channel = parse(V55, "channel_create");
    assert!(channel.label.starts_with("fixture-") && channel.current.is_none());
    let missing = raw(V55, "snapshot_push_missing");
    assert_eq!(missing["missing"].as_array().unwrap().len(), 2);
    let created: Snapshot = parse(V55, "snapshot_push_created");
    assert_eq!(created.kind, SnapshotKind::Channel);
    assert!(created.digest.starts_with("sha256:"));
    let save = created.save.as_ref().unwrap();
    assert_eq!(
        (save.shape, save.format),
        (Some(SaveShape::Single), Some(SaveFormat::Native))
    );
    assert!(created.states["fixture-core"]["1"].content_hash.is_some());
    let unchanged: Snapshot = parse(V55, "snapshot_push_unchanged");
    assert_eq!(unchanged.id, created.id);
    let second: Snapshot = parse(V55, "snapshot_push_second");
    assert_eq!(second.parent_snapshot_id, Some(created.id));
    let held: Snapshot = parse(V55, "snapshot_get_hold");
    assert!(!held.held_by.is_empty());
    let history: Vec<Snapshot> = parse(V55, "snapshot_history");
    assert!(history.len() >= 2);
    let channels: Vec<Channel> = parse(V55, "channels_list");
    let ours = channels.iter().find(|c| c.id == channel.id).unwrap();
    assert_eq!(ours.current_snapshot_id, Some(second.id));
    assert_eq!(ours.rom_file_id, channel.rom_file_id);
    assert!(ours.rom_file_id.is_some_and(|f| f != FileId(0)));
}

#[tokio::test]
async fn snapshot_conflict_through_the_client() {
    let (_s, client) = replay(
        V55,
        &[("POST", "/api/snapshots", 409, "snapshot_push_branched")],
    )
    .await;
    let mut push = SnapshotPush::new(SnapshotManifest::new(FileId(1)));
    push.upload_eagerly = true;
    match client.push_snapshot(&push).await.unwrap() {
        PushOutcome::Branched {
            current,
            branch,
            reason,
        } => {
            assert_eq!(branch.kind, SnapshotKind::Branch);
            assert!(current.is_some());
            assert_eq!(reason, ConflictReason::Moved);
        }
        other => panic!("{other:?}"),
    }
}
