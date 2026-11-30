//! Simulated devices for the testbed end-to-end test: each is a whole
//! [`Core`] with its own data folder, an in-memory keystore, a catalog
//! override with a `custom.` test emulator (a shell script that appends a
//! line to its `.srm` save and logs what it found), and one installed game.
//!
//! The testbed is shared with other runs and agents: every name this test
//! creates (devices, the emulator's core id, the save slot) is unique, and
//! nothing is ever deleted on the server.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rd_core::{Core, CoreEvent, CoreOptions, GameQuery, PairPoll, PlayResult, Timings};
use rd_db::rusqlite::{Connection, params};
use rd_emu::host::HostEnv;
use rd_model::{GameId, InstallState, Os};
use rd_platform::{AppPaths, MemoryCredentialStore};
use rd_romm::{ClientConfig, DEFAULT_SCOPES, Rom, RommClient, ServerUrl};
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

pub const ADMIN_USER: &str = "admin";
pub const ADMIN_PASS: &str = "rommdeck-test";
/// A seed game of `testbed/seed/make_library.py`.
pub const GAME_FILE: &str = "Sky Garden (USA).sfc";
/// Nothing listens here: a server that cannot be reached.
pub const OFFLINE_URL: &str = "http://127.0.0.1:9";
pub const WAIT: Duration = Duration::from_secs(60);

pub fn testbed(var: &str) -> Option<String> {
    match std::env::var(var) {
        Ok(url) if !url.trim().is_empty() => Some(url.trim().to_owned()),
        _ => {
            eprintln!("{var} is not set; skipping");
            None
        }
    }
}

pub fn unique(prefix: &str) -> String {
    let id = uuid::Uuid::new_v4().simple().to_string();
    format!("{prefix}{}", &id[..10])
}

/// The admin's view of the server, for what a device never does itself.
pub struct Admin {
    http: reqwest::Client,
    server: ServerUrl,
    pub client: RommClient,
}

impl Admin {
    pub async fn new(url: &str) -> Self {
        rd_romm::install_crypto_provider();
        let server = ServerUrl::parse(url).unwrap();
        let client = RommClient::new(server.clone(), ClientConfig::default()).unwrap();
        let tokens = client
            .password_grant(ADMIN_USER, ADMIN_PASS, DEFAULT_SCOPES)
            .await
            .expect("admin password grant");
        client.set_token(Some(tokens.access_token));
        Self {
            http: reqwest::Client::new(),
            server,
            client,
        }
    }

    /// Approve a device pairing, as the user would in RomM's web UI.
    pub async fn approve_device(&self, user_code: &str) {
        let resp = self
            .http
            .post(self.server.api(&["auth", "device", "approve"]))
            .basic_auth(ADMIN_USER, Some(ADMIN_PASS))
            .json(&json!({ "user_code": user_code, "approved_scopes": DEFAULT_SCOPES }))
            .send()
            .await
            .expect("approve request");
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        assert_eq!(status, 200, "approve: {body}");
    }

    pub async fn rom(&self, fs_name: &str) -> Rom {
        let roms = self
            .client
            .fetch_roms(Default::default())
            .collect_all()
            .await
            .unwrap();
        roms.into_iter()
            .find(|r| r.fs_name == fs_name)
            .unwrap_or_else(|| panic!("seed game {fs_name} missing"))
    }
}

/// Revokes, when dropped (also after a failure), the client tokens that
/// pairing created for a run's devices: RomM allows 25 per user, and
/// device-flow tokens count toward it on the shared testbed.
pub struct RevokeTokens {
    pub url: String,
    /// Part of every device name of the run.
    pub tag: String,
}

impl Drop for RevokeTokens {
    fn drop(&mut self) {
        let Ok(rt) = tokio::runtime::Runtime::new() else {
            return;
        };
        rt.block_on(async {
            let http = reqwest::Client::new();
            let api = format!("{}/api/client-tokens", self.url.trim_end_matches('/'));
            let Ok(resp) = http
                .get(&api)
                .basic_auth(ADMIN_USER, Some(ADMIN_PASS))
                .send()
                .await
            else {
                return;
            };
            let tokens: Vec<Value> = resp.json().await.unwrap_or_default();
            for t in tokens {
                let name = t["name"].as_str().unwrap_or_default();
                if let Some(id) = t["id"].as_i64().filter(|_| name.contains(&self.tag)) {
                    let _ = http
                        .delete(format!("{api}/{id}"))
                        .basic_auth(ADMIN_USER, Some(ADMIN_PASS))
                        .send()
                        .await;
                }
            }
        });
    }
}

/// One simulated device.
pub struct Device {
    /// The name RomM shows (unique per run).
    pub label: String,
    pub dir: PathBuf,
    pub creds: Arc<MemoryCredentialStore>,
    pub core: Option<Core>,
    /// The `custom.` emulator's (unique) core id: the save lineage label.
    pub core_id: String,
}

impl Device {
    /// A device with its own folders, catalog override and test emulator.
    pub fn new(root: &Path, folder: &str, label: &str, core_id: &str) -> Self {
        let dir = root.join(folder);
        for sub in [
            "data",
            "library/snes",
            "saves",
            "emu",
            "catalog/platforms",
            "catalog/emulators",
        ] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        write_emulator(&dir, core_id);
        Self {
            label: label.to_owned(),
            dir,
            creds: Arc::new(MemoryCredentialStore::default()),
            core: None,
            core_id: core_id.to_owned(),
        }
    }

    /// Before the first start: a server paired earlier, with its token in
    /// the keystore (as a restart finds it).
    pub fn seed_paired(&self, url: &str, version: &str) {
        let conn = self.open_db();
        conn.execute(
            "INSERT INTO server (name, base_urls, version, capabilities, user_id, username, device_id,
                 client_device_identifier, token_ref, paired_at)
             VALUES ('seeded', ?1, ?2, ?3, 1, 'admin', 'dev-seeded', 'install', 'romm-token/1',
                 '2026-11-30T00:00:00Z')",
            params![
                serde_json::to_string(&[url]).unwrap(),
                version,
                json!({"SYSTEM": {"VERSION": version}}).to_string()
            ],
        )
        .unwrap();
        use rd_platform::CredentialStore;
        self.creds.set("romm-token/1", "rmm_seeded_token").unwrap();
    }

    pub fn core(&self) -> &Core {
        self.core.as_ref().expect("the device is running")
    }

    /// Run `f` on the core's runtime and wait for it, from a plain test or
    /// from inside a (multi-thread) test runtime.
    pub fn wait<F: std::future::Future>(&self, f: F) -> F::Output {
        let core = self.core();
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::block_in_place(|| core.block_on(f))
        } else {
            core.block_on(f)
        }
    }

    pub fn start(&mut self) {
        assert!(self.core.is_none());
        let mut options = CoreOptions::new(AppPaths {
            data_dir: self.dir.join("data"),
            default_library_dir: self.dir.join("library"),
        });
        options.credentials = Some(self.creds.clone());
        options.host = Some(HostEnv::new(Os::Linux));
        options.catalog_dir = Some(self.dir.join("catalog"));
        options.device_name = Some(self.label.clone());
        options.detect_emulators = false;
        options.timings = Timings {
            // Reconnecting is driven by restarts here, not by the probe.
            probe_every: Duration::from_secs(3600),
            ..Timings::default()
        };
        self.core = Some(Core::new(options).expect("core starts"));
        assert!(
            self.wait(self.core().wait_until_started(WAIT)),
            "{}: start-up work did not finish",
            self.label
        );
    }

    pub fn stop(&mut self) {
        if self.core.is_some() {
            assert!(self.wait(self.core().wait_until_idle(WAIT)));
            self.core = None;
        }
    }

    /// Restart with the server at `url` (simulates going offline or coming back).
    pub fn restart_at(&mut self, url: &str) {
        self.stop();
        let conn = self.open_db();
        conn.execute(
            "UPDATE server SET base_urls = ?1",
            [serde_json::to_string(&[url]).unwrap()],
        )
        .unwrap();
        drop(conn);
        self.start();
    }

    pub fn open_db(&self) -> Connection {
        rd_db::open(self.dir.join("data/rommdeck.db")).unwrap()
    }

    /// Pair through the device flow, approved by the admin.
    pub fn pair(&mut self, admin: &Admin, rt: &tokio::runtime::Runtime, url: &str) {
        let core = self.core();
        let check = core.block_on(core.check_server(url)).expect("check server");
        assert!(check.supported, "{check:?}");
        let code = core.block_on(core.pair_start(url)).expect("pair start");
        assert!(code.verification_url.contains(&code.user_code));
        rt.block_on(admin.approve_device(&code.user_code));
        let deadline = Instant::now() + WAIT;
        loop {
            match core.block_on(core.pair_poll()).expect("poll") {
                PairPoll::Approved { username } => {
                    assert_eq!(username, ADMIN_USER);
                    break;
                }
                PairPoll::Pending => {
                    assert!(
                        Instant::now() < deadline,
                        "pairing was not approved in time"
                    );
                    std::thread::sleep(Duration::from_millis(500));
                }
                other => panic!("pairing failed: {other:?}"),
            }
        }
        let status = core.status();
        assert!(status.paired && status.online, "{status:?}");
        assert!(core.block_on(core.wait_until_started(WAIT)));
    }

    /// The test emulator, chosen by hand ("Browse…").
    pub fn use_test_emulator(&self) {
        self.core()
            .set_emulator_location("custom.rdtest", self.script().to_str().unwrap())
            .expect("emulator location");
    }

    /// A game of the synced library, by its file name on the server.
    pub fn library_game(&self, fs_name: &str) -> GameId {
        let core = self.core();
        assert!(
            core.status().library_ready,
            "{}: no library yet",
            self.label
        );
        let (total, games) = core.games(&GameQuery::default(), 0, 500).expect("games");
        assert!(total > 0, "{}: the library is empty", self.label);
        let id = games
            .iter()
            .find(|g| g.game.fs_name == fs_name)
            .unwrap_or_else(|| panic!("{fs_name} is not in the library"))
            .game
            .id;
        GameId(id)
    }

    /// Download a game the way the UI does, and wait until it is installed.
    pub fn install(&self, game: GameId) {
        let core = self.core();
        self.wait(core.download_game(game, false))
            .expect("download");
        let deadline = Instant::now() + WAIT;
        loop {
            let tile = core.game(game).unwrap().expect("game tile");
            match tile.game.install_state {
                InstallState::Installed => break,
                InstallState::Failed => panic!("download failed: {:?}", tile.install_error),
                _ => {
                    assert!(
                        Instant::now() < deadline,
                        "{}: not installed in time",
                        self.label
                    );
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
        assert!(
            core.downloads().unwrap().is_empty(),
            "the queue is empty again"
        );
    }

    /// "Download and play": the core launches the game once installed. The
    /// dummy appends `line`. Waits until the session's save work is done.
    pub fn download_and_play(&self, game: GameId, line: &str) {
        self.next_line(line);
        let core = self.core();
        let mut rx = core.subscribe();
        self.wait(core.download_game(game, true)).expect("download");
        self.wait(async {
            tokio::time::timeout(WAIT, async {
                loop {
                    match rx.recv().await {
                        Ok(CoreEvent::SessionEnded { game: g }) if g == game => return,
                        Ok(CoreEvent::Notice { message, .. }) => eprintln!("notice: {message}"),
                        Ok(_) | Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => panic!("the core stopped"),
                    }
                }
            })
            .await
        })
        .expect("the downloaded game was launched and ended");
        assert!(
            self.wait(core.wait_until_idle(WAIT)),
            "the session's save work did not end"
        );
    }

    /// Without a server: write the mirror and install rows `rd-library`
    /// and `rd-download` would have written, and the file itself.
    pub fn seed_install(&self, rom: &Rom) {
        let server = self.core().server_id().expect("paired").0;
        let rel = format!("snes/{}", rom.fs_name);
        let rom_path = self.dir.join("library").join(&rel);
        let bytes = b"synthetic test rom, not a real game";
        std::fs::write(&rom_path, bytes).unwrap();
        let conn = self.open_db();
        conn.execute(
            "INSERT OR REPLACE INTO platform (server_id, id, slug, fs_slug, name, rom_count)
             VALUES (?1, ?2, ?3, ?4, ?5, 1)",
            params![
                server,
                rom.platform_id.0,
                rom.platform_slug,
                rom.platform_fs_slug,
                rom.platform_display_name
                    .clone()
                    .unwrap_or_else(|| "SNES".into())
            ],
        )
        .unwrap();
        let name = rom
            .name
            .clone()
            .unwrap_or_else(|| rom.fs_name_no_ext.clone());
        conn.execute(
            "INSERT OR REPLACE INTO game (server_id, id, platform_id, name, sort_name, fs_name, fs_name_no_ext)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                server,
                rom.id.0,
                rom.platform_id.0,
                name,
                name.to_lowercase(),
                rom.fs_name,
                rom.fs_name_no_ext
            ],
        )
        .unwrap();
        let mut files: Vec<Value> = Vec::new();
        for f in &rom.files {
            conn.execute(
                "INSERT OR REPLACE INTO game_file (server_id, id, game_id, file_name, rel_path, size, sha1)
                 VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6)",
                params![server, f.id.0, rom.id.0, f.file_name, f.file_size_bytes, f.sha1_hash],
            )
            .unwrap();
            files.push(
                json!({"file_id": f.id.0, "rel_path": format!("snes/{}", f.file_name),
                              "size": bytes.len(), "sha1": f.sha1_hash, "verified": true}),
            );
        }
        conn.execute(
            "INSERT OR IGNORE INTO library_root (path, created_at) VALUES (?1, '2026-11-30T00:00:00Z')",
            [self.dir.join("library").to_string_lossy()],
        )
        .unwrap();
        let root: i64 = conn
            .query_row("SELECT id FROM library_root ORDER BY id LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO install (server_id, game_id, root_id, rel_path, state, files, size_bytes, installed_at)
             VALUES (?1, ?2, ?3, ?4, 'installed', ?5, ?6, '2026-11-30T00:00:00Z')",
            params![
                server,
                rom.id.0,
                root,
                rel,
                serde_json::to_string(&files).unwrap(),
                bytes.len() as i64
            ],
        )
        .unwrap();
        self.use_test_emulator();
    }

    pub fn script(&self) -> PathBuf {
        self.dir.join("emu/rd-dummy-emu")
    }

    pub fn save_path(&self, rom: &Rom) -> PathBuf {
        self.dir
            .join("saves")
            .join(format!("{}.srm", rom.fs_name_no_ext))
    }

    pub fn save(&self, rom: &Rom) -> Option<String> {
        std::fs::read_to_string(self.save_path(rom)).ok()
    }

    /// The lines the dummy emulator logged at its start: what was on disk.
    pub fn starts(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("dummy.log"))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.strip_prefix("start:").map(str::to_owned))
            .collect()
    }

    /// Play once: the dummy appends `line` to the save.
    pub fn play(&self, game: GameId, line: &str) -> PlayResult {
        self.next_line(line);
        let core = self.core();
        let result = core.block_on(core.play(game, false)).expect("play");
        assert!(
            core.block_on(core.wait_until_idle(WAIT)),
            "the session did not end"
        );
        result
    }

    /// What the dummy appends on its next run; `""` leaves the save alone.
    pub fn next_line(&self, line: &str) {
        let text = if line.is_empty() {
            String::new()
        } else {
            format!("{line}\n")
        };
        std::fs::write(self.dir.join("next-line"), text).unwrap();
    }

    /// Content hashes of every version in this device's vault for the game.
    pub fn vault_hashes(&self, game: GameId) -> Vec<String> {
        let conn = self.open_db();
        let mut stmt = conn
            .prepare("SELECT content_hash FROM save_version WHERE game_id = ?1 ORDER BY id")
            .unwrap();
        stmt.query_map([game.0], |r| r.get(0))
            .unwrap()
            .collect::<Result<Vec<String>, _>>()
            .unwrap()
    }

    /// `sync_pending` rows: (game, reason, detail).
    pub fn pending(&self) -> Vec<(i64, String, Option<String>)> {
        let conn = self.open_db();
        let mut stmt = conn
            .prepare("SELECT game_id, reason, detail FROM sync_pending ORDER BY game_id")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    }

    /// How the ledger tracks the game's lines on the server: `slot` (5.4) or
    /// `channel` (5.5).
    pub fn ledger_kinds(&self, game: GameId) -> Vec<String> {
        let conn = self.open_db();
        let mut stmt = conn
            .prepare("SELECT DISTINCT server_kind FROM sync_ledger WHERE game_id = ?1")
            .unwrap();
        stmt.query_map([game.0], |r| r.get(0))
            .unwrap()
            .collect::<Result<Vec<String>, _>>()
            .unwrap()
    }

    /// Play sessions: (kept, uploaded) counts.
    pub fn play_sessions(&self) -> (i64, i64) {
        let conn = self.open_db();
        conn.query_row(
            "SELECT COUNT(*), COUNT(uploaded_at) FROM play_session
             WHERE COALESCE(end_reason, '') != 'discarded' AND COALESCE(duration_ms, 0) > 0",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    }

    /// Save lines (slot) in this device's vault for the game.
    pub fn vault_slots(&self, game: GameId) -> Vec<String> {
        let conn = self.open_db();
        let mut stmt = conn
            .prepare("SELECT DISTINCT slot FROM save_version WHERE game_id = ?1 ORDER BY slot")
            .unwrap();
        stmt.query_map([game.0], |r| r.get(0))
            .unwrap()
            .collect::<Result<Vec<String>, _>>()
            .unwrap()
    }
}

/// The catalog override: SNES plays with `custom.rdtest`, whose save rules
/// are RetroArch's, with saves unsorted in `<device>/saves`.
fn write_emulator(dir: &Path, core_id: &str) {
    let saves = dir.join("saves");
    let platform = format!(
        "id: snes\nname: Super Nintendo (test)\nplayers:\n  - {{ player: custom.rdtest, core: {core_id} }}\n"
    );
    std::fs::write(dir.join("catalog/platforms/snes.yaml"), platform).unwrap();
    let emulator = format!(
        r#"id: custom.rdtest
name: RommDeck test emulator
save_label: core
save_profile: retroarch
cores:
  {core_id}: {{ name: RdTest, accepts_archives: true, wants_m3u: false }}
linux:
  path_names: [rd-dummy-emu]
  args: ["{{rom.stem}}"]
  config_files: ["{{install.dir}}/retroarch.cfg"]
capabilities:
  accepts_archives: per-core
  wants_m3u: per-core
  display_selection: {{ linux: none }}
"#
    );
    std::fs::write(dir.join("catalog/emulators/custom.rdtest.yaml"), emulator).unwrap();
    std::fs::write(
        dir.join("emu/retroarch.cfg"),
        format!(
            "savefile_directory = \"{}\"\nsort_savefiles_enable = \"false\"\nsavefiles_in_content_dir = \"false\"\n",
            saves.display()
        ),
    )
    .unwrap();
    let script = format!(
        r#"#!/bin/sh
# RommDeck test emulator: logs the save it found, then appends a line to it.
save="{saves}/$1.srm"
if [ -f "$save" ]; then
  printf 'start:%s\n' "$(tr '\n' '|' < "$save")" >> "{dir}/dummy.log"
else
  echo 'start:none' >> "{dir}/dummy.log"
fi
cat "{dir}/next-line" >> "$save"
echo end >> "{dir}/dummy.log"
"#,
        saves = saves.display(),
        dir = dir.display()
    );
    let path = dir.join("emu/rd-dummy-emu");
    std::fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// A synthetic SNES game as the RomM API lists it.
pub fn fake_rom() -> Rom {
    serde_json::from_value(json!({
        "id": 12, "platform_id": 7, "platform_slug": "snes", "platform_fs_slug": "snes",
        "name": "Sky Garden", "fs_name": GAME_FILE, "fs_name_no_ext": "Sky Garden (USA)",
        "fs_extension": "sfc", "fs_size_bytes": 35,
        "files": [{"id": 120, "rom_id": 12, "file_name": GAME_FILE, "file_size_bytes": 35}]
    }))
    .unwrap()
}

/// `lines` joined as the dummy writes them.
pub fn content(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// The RomM-compatible content hash of a single-file save.
pub fn hash(text: &str) -> String {
    rd_sync::hash::content_hash(text.as_bytes())
}
