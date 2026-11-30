//! Pairing against a mock RomM (wiremock): checking the server, the device
//! flow, a pasted token (with device registration), what is persisted, the
//! status events the UI waits for, and signing out.

mod common;

use std::time::Duration;

use common::*;
use rd_core::{CoreEvent, PairPoll};
use rd_db::rusqlite::OptionalExtension;
use rd_platform::CredentialStore;
use serde_json::json;
use tokio::sync::broadcast::Receiver;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

async fn romm(version: &str) -> MockServer {
    romm_with(json!({"SYSTEM": {"VERSION": version}})).await
}

async fn romm_with(heartbeat: serde_json::Value) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/heartbeat"))
        .respond_with(ResponseTemplate::new(200).set_body_json(heartbeat))
        .mount(&server)
        .await;
    server
}

async fn me(server: &MockServer, device: Option<&str>) {
    Mock::given(method("GET"))
        .and(path("/api/users/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 3, "username": "player1", "role": "editor", "enabled": true,
            "current_device_id": device
        })))
        .mount(server)
        .await;
}

/// Waits for a `StatusChanged` event.
async fn status_changed(rx: &mut Receiver<CoreEvent>) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(CoreEvent::StatusChanged) = rx.recv().await {
                return;
            }
        }
    })
    .await
    .expect("a StatusChanged event");
}

fn token_ref(d: &Device) -> Option<String> {
    d.open_db()
        .query_row("SELECT token_ref FROM server LIMIT 1", [], |r| r.get(0))
        .optional()
        .unwrap()
        .flatten()
}

#[tokio::test(flavor = "multi_thread")]
async fn check_server_reports_versions_and_non_romm_servers() {
    let tmp = tempfile::tempdir().unwrap();
    let mut d = Device::new(tmp.path(), "d", "check", "rdtcheck");
    d.start();
    let old = romm("5.3.1").await;
    let check = d.core().check_server(&old.uri()).await.unwrap();
    assert!(!check.supported);
    assert!(check.message.unwrap().contains("5.4.0"));
    assert!(d.core().pair_start(&old.uri()).await.is_err());

    let v55 = romm_with(json!({"SYSTEM": {"VERSION": "5.5.0-beta.1"}, "SAVE_SYNC": {}})).await;
    let check = d.core().check_server(&v55.uri()).await.unwrap();
    assert!(check.supported && check.save_sync_v2 && check.message.is_none());

    let not_romm = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>router</html>"))
        .mount(&not_romm)
        .await;
    let err = d.core().check_server(&not_romm.uri()).await.unwrap_err();
    assert_eq!(err.code(), "not_romm");
    assert!(d.core().check_server(OFFLINE_URL).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn device_flow_pairs_persists_and_signs_out() {
    let server = romm("5.4.1").await;
    me(&server, Some("dev-flow")).await;
    Mock::given(method("POST"))
        .and(path("/api/auth/device/init"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "secret-device-code", "user_code": "ABCD2345",
            "verification_path": "/pair/device",
            "verification_path_complete": "/pair/device?user_code=ABCD2345",
            "expires_in": 600, "interval": 1
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/auth/device/token"))
        .respond_with(
            ResponseTemplate::new(400).set_body_json(json!({"detail": "authorization_pending"})),
        )
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/auth/device/token"))
        .and(body_partial_json(
            json!({"device_code": "secret-device-code"}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "rmm_device_token", "device_id": "dev-flow", "scopes": ["me.read"]
        })))
        .mount(&server)
        .await;
    // A device-bound token needs no registration.
    Mock::given(method("POST"))
        .and(path("/api/devices"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;

    let tmp = tempfile::tempdir().unwrap();
    let mut d = Device::new(tmp.path(), "d", "Flow Device", "rdtflow");
    d.start();
    let mut rx = d.core().subscribe();
    let code = d.core().pair_start(&server.uri()).await.unwrap();
    assert_eq!(code.user_code, "ABCD2345");
    assert_eq!(
        code.verification_url,
        format!("{}/pair/device?user_code=ABCD2345", server.uri())
    );
    assert_eq!((code.expires_in_secs, code.interval_secs), (600, 1));
    // The init request carried this install's id and the device name.
    let init: Vec<Request> = server
        .received_requests()
        .await
        .unwrap()
        .into_iter()
        .filter(|r| r.url.path() == "/api/auth/device/init")
        .collect();
    let body: serde_json::Value = serde_json::from_slice(&init[0].body).unwrap();
    assert_eq!(body["client_device_identifier"], d.core().install_id());
    assert_eq!(body["name"], "Flow Device");

    assert_eq!(d.core().pair_poll().await.unwrap(), PairPoll::Pending);
    // Polled again before the interval: answered without asking the server.
    assert_eq!(d.core().pair_poll().await.unwrap(), PairPoll::Pending);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(
        d.core().pair_poll().await.unwrap(),
        PairPoll::Approved {
            username: "player1".into()
        }
    );
    status_changed(&mut rx).await;
    let status = d.core().status();
    assert!(status.paired && status.online);
    assert_eq!(status.username.as_deref(), Some("player1"));
    assert_eq!(status.server_url.as_deref(), Some(server.uri().as_str()));
    assert_eq!(d.core().device_id().as_deref(), Some("dev-flow"));
    // The token is in the keystore only; the row references it.
    let key = token_ref(&d).expect("token reference");
    assert_eq!(
        d.creds.get(&key).unwrap().as_deref(),
        Some("rmm_device_token")
    );
    let (identifier, device, version): (String, String, String) = d
        .open_db()
        .query_row(
            "SELECT client_device_identifier, device_id, version FROM server",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(identifier, d.core().install_id());
    assert_eq!((device.as_str(), version.as_str()), ("dev-flow", "5.4.1"));
    assert!(d.core().wait_until_started(WAIT).await);

    // A restart finds the pairing again.
    d.stop();
    d.start();
    assert!(d.core().status().paired);
    let mut rx = d.core().subscribe();

    // Signing out forgets the token, keeps the server row.
    d.core().sign_out().await.unwrap();
    status_changed(&mut rx).await;
    assert!(!d.core().status().paired);
    assert_eq!(token_ref(&d), None);
    assert_eq!(d.creds.get(&key).unwrap(), None);
    assert!(
        d.core().pair_poll().await.is_err(),
        "no pairing in progress"
    );
    d.stop();
    d.start();
    assert!(!d.core().status().paired);
    d.stop();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pasted_token_registers_the_device_once() {
    let server = romm("5.4.1").await;
    me(&server, None).await;
    let tmp = tempfile::tempdir().unwrap();
    let mut d = Device::new(tmp.path(), "d", "Token Device", "rdttoken");
    d.start();
    let hostname = format!("rommdeck-{}", d.core().install_id());
    Mock::given(method("POST"))
        .and(path("/api/devices"))
        .and(body_partial_json(json!({
            "name": "Token Device", "hostname": hostname, "client": "RommDeck", "allow_existing": true
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"device_id": "dev-registered"})))
        .expect(2)
        .mount(&server)
        .await;

    let mut rx = d.core().subscribe();
    let status = d
        .core()
        .pair_with_token(&server.uri(), "  rmm_pasted_token \n")
        .await
        .unwrap();
    assert!(status.paired && status.online);
    status_changed(&mut rx).await;
    assert_eq!(d.core().device_id().as_deref(), Some("dev-registered"));
    let key = token_ref(&d).unwrap();
    assert_eq!(
        d.creds.get(&key).unwrap().as_deref(),
        Some("rmm_pasted_token")
    );
    let server_id = d.core().server_id().unwrap();
    assert!(d.core().wait_until_started(WAIT).await);

    // Pairing again with the same server keeps its row (and its installs).
    d.core()
        .pair_with_token(&server.uri(), "rmm_pasted_token")
        .await
        .unwrap();
    assert_eq!(d.core().server_id(), Some(server_id));
    let rows: i64 = d
        .open_db()
        .query_row("SELECT COUNT(*) FROM server", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1);
    assert!(d.core().wait_until_started(WAIT).await);

    // A token the server does not accept.
    let bad = romm("5.4.1").await;
    Mock::given(method("GET"))
        .and(path("/api/users/me"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&bad)
        .await;
    let err = d
        .core()
        .pair_with_token(&bad.uri(), "rmm_revoked")
        .await
        .unwrap_err();
    assert_eq!(err.code(), "unauthorized");
    // Still signed in to the first server.
    assert_eq!(d.core().server_id(), Some(server_id));
    d.stop();
}
