//! Onboarding against a mock RomM (wiremock): cancelling a pairing while a
//! poll is in flight, where the wizard resumes, renaming the device in
//! RomM, and the library-folder picker choosing where downloads go.

mod common;

use std::time::Duration;

use common::*;
use rd_core::onboarding::{RootProblem, Step};
use rd_core::{CoreError, PairPoll};
use serde_json::json;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn romm() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/heartbeat"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"SYSTEM": {"VERSION": "5.4.1"}})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/users/me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 3, "username": "player1", "role": "editor", "enabled": true,
            "current_device_id": "dev-onboarding"
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/auth/device/init"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "device_code": "device-code", "user_code": "ABCD2345",
            "verification_path": "/pair/device",
            "verification_path_complete": "/pair/device?user_code=ABCD2345",
            "expires_in": 600, "interval": 1
        })))
        .mount(&server)
        .await;
    server
}

/// An approval that takes `delay` to arrive.
async fn approve_after(server: &MockServer, delay: Duration) {
    Mock::given(method("POST"))
        .and(path("/api/auth/device/token"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({
                    "access_token": "rmm_device_token", "device_id": "dev-onboarding",
                    "scopes": ["me.read"]
                }))
                .set_delay(delay),
        )
        .mount(server)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_stops_polling_and_drops_a_late_approval() {
    let server = romm().await;
    approve_after(&server, Duration::from_millis(800)).await;
    let tmp = tempfile::tempdir().unwrap();
    let mut d = Device::new(tmp.path(), "d", "Cancel Device", "rdtcancel");
    d.start();
    assert_eq!(d.core().onboarding_resume().unwrap(), Some(Step::Welcome));

    // Nothing to cancel yet.
    assert!(!d.core().pair_cancel().await.unwrap());
    d.core().pair_start(&server.uri()).await.unwrap();
    // A poll is answered slowly; the user cancels meanwhile. The cancel
    // does not wait for the network.
    let core = d.core();
    let (poll, (cancelled, took)) = tokio::join!(core.pair_poll(), async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let started = std::time::Instant::now();
        (core.pair_cancel().await.unwrap(), started.elapsed())
    });
    assert!(cancelled);
    assert!(took < Duration::from_millis(400), "{took:?}");
    let poll = poll.unwrap();
    // The approval arrived, but after the cancel: dropped, not paired.
    assert_eq!(poll, PairPoll::Cancelled);
    assert!(!d.core().status().paired);
    // Polling has stopped: there is no pairing to poll.
    let err = d.core().pair_poll().await.unwrap_err();
    assert!(matches!(err, CoreError::NoPairing), "{err}");

    // A new code pairs normally.
    d.core().pair_start(&server.uri()).await.unwrap();
    assert!(matches!(
        d.core().pair_poll().await.unwrap(),
        PairPoll::Approved { .. }
    ));
    assert!(d.core().status().paired);
    // Paired, wizard not finished, library not synced: it resumes after
    // pairing; once finished, Home.
    if !d.core().status().library_ready {
        assert_eq!(d.core().onboarding_resume().unwrap(), Some(Step::Library));
    }
    d.core().finish_onboarding().unwrap();
    assert_eq!(d.core().onboarding_resume().unwrap(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn renames_the_device_in_romm_or_keeps_it_here() {
    let server = romm().await;
    approve_after(&server, Duration::ZERO).await;
    Mock::given(method("PUT"))
        .and(path("/api/devices/dev-onboarding"))
        .and(body_partial_json(json!({"name": "Living room PC"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "dev-onboarding", "name": "Living room PC"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let tmp = tempfile::tempdir().unwrap();
    let mut d = Device::new(tmp.path(), "d", "Rename Device", "rdtrename");
    d.start();

    // Not paired: kept here only.
    let out = d.core().rename_device("  Handheld  ").await.unwrap();
    assert_eq!(out.name, "Handheld");
    assert!(
        !out.on_server && out.error.is_none(),
        "not paired: no error"
    );
    assert_eq!(d.core().settings().unwrap().device_name, "Handheld");
    assert!(d.core().rename_device("   ").await.is_err());

    d.core().pair_start(&server.uri()).await.unwrap();
    assert!(matches!(
        d.core().pair_poll().await.unwrap(),
        PairPoll::Approved { .. }
    ));
    let out = d.core().rename_device("Living room PC").await.unwrap();
    assert!(out.on_server, "{out:?}");
    assert_eq!(d.core().settings().unwrap().device_name, "Living room PC");
    // Stored, so a restart keeps it (the test harness names its devices
    // itself, so read the setting).
    let stored: String = d
        .open_db()
        .query_row(
            "SELECT value FROM setting WHERE key = 'device_name'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, "\"Living room PC\"");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_romm_refuses_is_kept_here() {
    let server = romm().await;
    approve_after(&server, Duration::ZERO).await;
    Mock::given(method("PUT"))
        .and(path("/api/devices/dev-onboarding"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({"detail": "Forbidden"})))
        .mount(&server)
        .await;
    let tmp = tempfile::tempdir().unwrap();
    let mut d = Device::new(tmp.path(), "d", "Refused Device", "rdtrefused");
    d.start();
    d.core().pair_start(&server.uri()).await.unwrap();
    d.core().pair_poll().await.unwrap();
    let out = d.core().rename_device("Kitchen").await.unwrap();
    assert!(!out.on_server);
    assert!(out.error.is_some(), "{out:?}");
    assert_eq!(d.core().settings().unwrap().device_name, "Kitchen");
}

#[test]
fn the_picked_library_folder_takes_new_downloads() {
    let tmp = tempfile::tempdir().unwrap();
    let mut d = Device::new(tmp.path(), "d", "Roots Device", "rdtroots");
    d.start();
    let core = d.core();
    // The proposal is the OS default (this device's `library` folder).
    let proposal = core.library_root_proposal(None).unwrap();
    assert_eq!(proposal.path, d.dir.join("library").to_string_lossy());
    assert!(proposal.problem.is_none() && proposal.free_bytes.is_some());
    assert_eq!(proposal.root_id, None);

    // A folder that is a file is refused, with a message.
    let file = d.dir.join("not-a-folder");
    std::fs::write(&file, b"x").unwrap();
    let check = core
        .check_library_root(&file.to_string_lossy(), None)
        .unwrap();
    assert_eq!(check.problem, Some(RootProblem::NotAFolder));
    assert!(
        core.use_library_root(&file.to_string_lossy(), None)
            .is_err()
    );
    let empty = core.check_library_root("  ", None).unwrap();
    assert_eq!(empty.problem, Some(RootProblem::Empty));

    // A new folder is created, added and made the default.
    let games = d.dir.join("Games/RommDeck");
    let used = core
        .use_library_root(&games.to_string_lossy(), None)
        .unwrap();
    assert!(games.is_dir());
    assert!(used.is_default && used.root_id.is_some());
    assert_eq!(core.default_library_root().unwrap(), used.root_id);
    // Adding the default folder later does not take new downloads away.
    let default = core
        .add_library_root(&d.dir.join("library").to_string_lossy())
        .unwrap();
    assert_eq!(core.default_library_root().unwrap(), used.root_id);
    core.set_default_library_root(default).unwrap();
    assert_eq!(core.default_library_root().unwrap(), Some(default));
    assert!(core.set_default_library_root(999).is_err());
    // The proposal now names the folder in use.
    assert_eq!(
        core.library_root_proposal(None).unwrap().path,
        d.dir.join("library").to_string_lossy()
    );
}
