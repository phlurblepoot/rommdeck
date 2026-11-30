//! Helpers for the testbed integration tests (`RD_TESTBED_54`, `RD_TESTBED_55`).
//!
//! The testbed is shared with other agents and test runs: every test creates
//! uniquely named data and never assumes an empty server.

#![allow(dead_code)]

use md5::Md5;
use rd_model::DeviceId;
use rd_romm::{ClientConfig, DEFAULT_SCOPES, DeviceRegistration, Rom, RommClient, ServerUrl};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};

pub const ADMIN_USER: &str = "admin";
pub const ADMIN_PASS: &str = "rommdeck-test";

/// The 13 games of the synthetic library (`testbed/seed/make_library.py`).
pub const SEED_GAMES: &[&str] = &[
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

/// The server for `var`, or `None` (the test then skips) when it is unset.
pub fn testbed(var: &str) -> Option<ServerUrl> {
    match std::env::var(var) {
        Ok(url) if !url.trim().is_empty() => Some(ServerUrl::parse(&url).expect("testbed URL")),
        _ => {
            eprintln!("{var} is not set; skipping");
            None
        }
    }
}

/// A short unique tag for names created by this run.
pub fn unique(prefix: &str) -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    format!("{prefix}-{}", &id[..10])
}

pub fn md5_hex(bytes: &[u8]) -> String {
    hex::encode(Md5::digest(bytes))
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    hex::encode(Sha1::digest(bytes))
}

/// Deterministic-looking random bytes (never a zip: the first byte is not 'P').
pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        out.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    out.truncate(len);
    out[0] = 0x00;
    out
}

/// A client signed in as the testbed admin through the password grant. Its
/// token is not device-bound, so device ids are passed explicitly.
pub async fn admin_client(server: &ServerUrl) -> RommClient {
    let client = RommClient::new(server.clone(), ClientConfig::default()).unwrap();
    let tokens = client
        .password_grant(ADMIN_USER, ADMIN_PASS, DEFAULT_SCOPES)
        .await
        .expect("password grant");
    client.set_token(Some(tokens.access_token));
    client
}

/// Register a fresh device for this run.
pub async fn new_device(client: &RommClient, label: &str) -> DeviceId {
    let host = unique(&format!("rd-romm-it-{label}"));
    client
        .register_device(&DeviceRegistration::new(
            format!("rd-romm test {label}"),
            host,
        ))
        .await
        .expect("register device")
        .device_id
}

/// Find a seed game by its file name.
pub async fn seed_rom(client: &RommClient, fs_name: &str) -> Rom {
    let roms = client
        .fetch_roms(Default::default())
        .collect_all()
        .await
        .unwrap();
    roms.into_iter()
        .find(|r| r.fs_name == fs_name)
        .unwrap_or_else(|| panic!("seed game {fs_name} missing"))
}

/// Raw admin calls with HTTP Basic auth, for the parts a device never does
/// itself (approving a pairing, minting a client token).
pub struct Admin {
    http: reqwest::Client,
    server: ServerUrl,
}

impl Admin {
    pub fn new(server: &ServerUrl) -> Self {
        rd_romm::install_crypto_provider();
        Self {
            http: reqwest::Client::new(),
            server: server.clone(),
        }
    }

    async fn send(
        &self,
        method: reqwest::Method,
        path: &[&str],
        body: Option<Value>,
    ) -> (u16, Value) {
        let mut rb = self
            .http
            .request(method, self.server.api(path))
            .basic_auth(ADMIN_USER, Some(ADMIN_PASS));
        if let Some(b) = body {
            rb = rb.json(&b);
        }
        let resp = rb.send().await.expect("admin request");
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    pub async fn approve_device(&self, user_code: &str) {
        let (status, body) = self
            .send(
                reqwest::Method::POST,
                &["auth", "device", "approve"],
                Some(json!({ "user_code": user_code, "approved_scopes": DEFAULT_SCOPES })),
            )
            .await;
        assert_eq!(status, 200, "approve: {body}");
    }

    pub async fn deny_device(&self, user_code: &str) {
        let (status, body) = self
            .send(
                reqwest::Method::POST,
                &["auth", "device", "deny"],
                Some(json!({ "user_code": user_code })),
            )
            .await;
        assert!(status < 300, "deny: {status} {body}");
    }

    /// Create a client token and return its id.
    pub async fn create_client_token(&self, name: &str) -> i64 {
        let (status, body) = self
            .send(
                reqwest::Method::POST,
                &["client-tokens"],
                Some(json!({ "name": name, "scopes": DEFAULT_SCOPES, "expires_in": "30d" })),
            )
            .await;
        assert_eq!(status, 201, "create token: {body}");
        body["id"].as_i64().unwrap()
    }

    /// Ask for an 8-character pair code for a client token.
    pub async fn pair_code(&self, token_id: i64) -> String {
        let (status, body) = self
            .send(
                reqwest::Method::POST,
                &["client-tokens", &token_id.to_string(), "pair"],
                None,
            )
            .await;
        assert_eq!(status, 200, "pair: {body}");
        body["code"].as_str().unwrap().to_owned()
    }

    pub async fn delete_client_token(&self, token_id: i64) {
        let (status, body) = self
            .send(
                reqwest::Method::DELETE,
                &["client-tokens", &token_id.to_string()],
                None,
            )
            .await;
        assert!(status < 300, "delete token: {status} {body}");
    }
}
