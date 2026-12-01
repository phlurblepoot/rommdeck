//! Integration tests against the local RomM testbed (`./testbed/bootstrap.sh`).
//!
//! ```text
//! RD_TESTBED_54=http://localhost:8541 RD_TESTBED_55=http://localhost:8550 \
//!     cargo test -p rd-download --test testbed -- --ignored
//! ```
//!
//! Downloads only read from the shared server. A small proxy sits between the
//! client and the testbed: it logs every request's `Range`/`If-Range` and
//! drops the first file transfer part-way, so the resume is real.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rd_download::{DownloadEvent, DownloadManager, EnqueueOptions, InstallPolicy};
use rd_library::query::{self, GameQuery};
use rd_library::{Db, LibraryService, install, roots};
use rd_media::MediaCache;
use rd_model::{GameId, InstallState, ServerId};
use rd_romm::{ClientConfig, DEFAULT_SCOPES, RommClient, ServerUrl};
use sha1::{Digest, Sha1};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

const SERVER: ServerId = ServerId(1);

fn testbed(var: &str) -> Option<ServerUrl> {
    match std::env::var(var) {
        Ok(url) if !url.trim().is_empty() => Some(ServerUrl::parse(&url).expect("testbed URL")),
        _ => {
            eprintln!("{var} is not set; skipping");
            None
        }
    }
}

/// (path, Range, If-Range) of each request through the proxy.
type ProxyLog = Arc<Mutex<Vec<(String, Option<String>, Option<String>)>>>;

/// A one-request-per-connection HTTP proxy to `upstream`. The first response
/// to a ROM-file request is cut after `cut` bytes.
async fn proxy(upstream: &ServerUrl, cut: usize) -> (ServerUrl, ProxyLog) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("{}:{}", upstream.host(), upstream.port());
    let url = ServerUrl::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let log: ProxyLog = Arc::default();
    let seen = log.clone();
    tokio::spawn(async move {
        let mut cut_pending = true;
        loop {
            let Ok((mut client, _)) = listener.accept().await else {
                return;
            };
            let mut head = Vec::new();
            let mut buf = [0u8; 8192];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                match client.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => head.extend_from_slice(&buf[..n]),
                }
            }
            let text = String::from_utf8_lossy(&head).to_string();
            let path = text
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_owned();
            let header = |name: &str| {
                text.lines()
                    .find_map(|l| {
                        l.split_once(':')
                            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
                    })
                    .map(|(_, v)| v.trim().to_owned())
            };
            let is_file = path.contains("/files/content/");
            seen.lock()
                .unwrap()
                .push((path, header("range"), header("if-range")));
            // One request per connection keeps the log complete.
            let mut rewritten: String = text
                .split("\r\n")
                .filter(|l| !l.to_ascii_lowercase().starts_with("connection:"))
                .collect::<Vec<_>>()
                .join("\r\n");
            rewritten = rewritten.replacen("\r\n\r\n", "\r\nConnection: close\r\n\r\n", 1);
            let limit = if is_file && cut_pending {
                cut_pending = false;
                Some(cut)
            } else {
                None
            };
            let addr = addr.clone();
            tokio::spawn(async move {
                let Ok(mut up) = tokio::net::TcpStream::connect(&addr).await else {
                    return;
                };
                if up.write_all(rewritten.as_bytes()).await.is_err() {
                    return;
                }
                let mut sent = 0usize;
                let mut buf = vec![0u8; 16 << 10];
                loop {
                    let n = match up.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    let n = match limit {
                        Some(l) if sent + n > l => l - sent,
                        _ => n,
                    };
                    if client.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                    sent += n;
                    if limit.is_some_and(|l| sent >= l) {
                        break; // drop the connection mid-body
                    }
                }
                let _ = client.shutdown().await;
            });
        }
    });
    (url, log)
}

struct Env {
    db: Db,
    root_dir: tempfile::TempDir,
    root: rd_model::RootId,
    manager: DownloadManager,
    events: UnboundedReceiver<DownloadEvent>,
    log: ProxyLog,
}

async fn setup(server: &ServerUrl, cut: usize) -> Env {
    let (url, log) = proxy(server, cut).await;
    let client = RommClient::new(url, ClientConfig::default()).unwrap();
    let tokens = client
        .password_grant("admin", "rommdeck-test", DEFAULT_SCOPES)
        .await
        .expect("password grant");
    client.set_token(Some(tokens.access_token));
    let conn = rd_db::open_in_memory().unwrap();
    conn.execute(
        "INSERT INTO server (id, name, base_urls, client_device_identifier, username)
         VALUES (1, 'testbed', '[]', 'rd-download-it', 'admin')",
        [],
    )
    .unwrap();
    let root_dir = tempfile::tempdir().unwrap();
    let root = roots::ensure_default(&conn, &root_dir.path().join("Library"), &|_| true).unwrap();
    let db: Db = Arc::new(Mutex::new(conn));
    let client = Arc::new(client);
    let media = Arc::new(MediaCache::new(
        root_dir.path().join("media"),
        client.clone(),
        1 << 20,
    ));
    LibraryService::new(db.clone(), client.clone(), SERVER, media)
        .full_sync(&|_| {})
        .await
        .unwrap();
    let (tx, events) = unbounded_channel();
    let manager = DownloadManager::new(db.clone(), client, SERVER, root_dir.path().join("tmp"), tx);
    manager.set_retry_base(Duration::from_millis(100));
    manager.start();
    Env {
        db,
        root_dir,
        root,
        manager,
        events,
        log,
    }
}

impl Env {
    fn game(&self, fs_name: &str) -> GameId {
        let conn = self.db.lock().unwrap();
        let (_, games) = query::games(&conn, SERVER, &GameQuery::default(), 0, 10_000).unwrap();
        GameId(
            games
                .iter()
                .find(|g| g.fs_name == fs_name)
                .unwrap_or_else(|| panic!("{fs_name} missing"))
                .id,
        )
    }

    async fn installed(&mut self, game: GameId) -> Vec<DownloadEvent> {
        let mut seen = Vec::new();
        loop {
            let e = tokio::time::timeout(Duration::from_secs(60), self.events.recv())
                .await
                .unwrap_or_else(|_| panic!("timed out: {seen:#?}"))
                .unwrap();
            if let DownloadEvent::Failed { message, .. } = &e {
                panic!("download failed: {message}");
            }
            let done = matches!(e, DownloadEvent::Installed { game_id, .. } if game_id == game.0);
            seen.push(e);
            if done {
                return seen;
            }
        }
    }

    /// Check every installed file of a game against the mirror's SHA-1.
    fn check_sha1(&self, game: GameId) {
        let conn = self.db.lock().unwrap();
        let row = install::get(&conn, SERVER, game).unwrap().unwrap();
        assert_eq!(row.state, InstallState::Installed);
        let files = query::game_files(&conn, SERVER, game).unwrap();
        let base = install::base_dir(&conn, &row).unwrap();
        for f in row
            .files
            .iter()
            .filter(|f| f.file_id != install::GENERATED_FILE_ID)
        {
            let bytes = std::fs::read(install::file_path(&base, f)).unwrap();
            let want = files.iter().find(|m| m.id == f.file_id).unwrap();
            assert_eq!(
                Some(hex::encode(Sha1::digest(&bytes))),
                want.sha1,
                "{}",
                f.rel_path
            );
            assert!(f.verified);
        }
    }
}

async fn interrupted_single_file_download(server: ServerUrl) {
    // Pocket Farm is 64 KiB: the first transfer is dropped after ~20 KiB.
    let mut env = setup(&server, 20_000).await;
    let game = env.game("Pocket Farm (USA).gb");
    env.manager
        .enqueue_game(game, env.root, EnqueueOptions::default())
        .unwrap();
    let events = env.installed(game).await;
    let states: Vec<InstallState> = events
        .iter()
        .filter_map(|e| match e {
            DownloadEvent::StateChanged { state, .. } => Some(*state),
            _ => None,
        })
        .collect();
    assert_eq!(
        states,
        vec![
            InstallState::Queued,
            InstallState::Downloading,
            InstallState::Queued,
            InstallState::Downloading,
            InstallState::Verifying,
            InstallState::Installed
        ]
    );
    let files: Vec<_> = env
        .log
        .lock()
        .unwrap()
        .iter()
        .filter(|(p, _, _)| p.contains("/files/content/"))
        .cloned()
        .collect();
    assert_eq!(files.len(), 2, "{files:#?}");
    assert_eq!((files[0].1.as_deref(), files[0].2.as_deref()), (None, None));
    let range = files[1].1.as_deref().expect("the retry asks for a range");
    let from: u64 = range
        .strip_prefix("bytes=")
        .and_then(|r| r.strip_suffix('-'))
        .and_then(|r| r.parse().ok())
        .unwrap();
    assert!(from > 0 && from < 65_536, "{range}");
    assert!(files[1].2.is_some(), "with If-Range");

    let target = env.root_dir.path().join("Library/gb/Pocket Farm (USA).gb");
    assert!(target.is_file());
    assert!(!rd_download::part_path(&target).exists());
    env.check_sha1(game);
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn interrupted_single_file_download_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        interrupted_single_file_download(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn interrupted_single_file_download_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        interrupted_single_file_download(s).await;
    }
}

async fn two_disc_download_with_playlist(server: ServerUrl) {
    let mut env = setup(&server, usize::MAX).await;
    let game = env.game("Twin Discs (USA)");
    env.manager
        .enqueue_game(
            game,
            env.root,
            EnqueueOptions {
                play_when_ready: true,
                policy: InstallPolicy {
                    make_m3u: true,
                    extract_archives: true,
                },
                ..EnqueueOptions::default()
            },
        )
        .unwrap();
    let events = env.installed(game).await;
    assert!(matches!(
        events.last(),
        Some(DownloadEvent::Installed {
            play_when_ready: true,
            ..
        })
    ));
    env.check_sha1(game);
    let dir = env.root_dir.path().join("Library/psx/Twin Discs (USA)");
    assert_eq!(
        std::fs::read_to_string(dir.join("Twin Discs (USA).m3u")).unwrap(),
        "Twin Discs (USA) (Disc 1).cue\nTwin Discs (USA) (Disc 2).cue\n"
    );
    let conn = env.db.lock().unwrap();
    assert_eq!(
        install::launch_path(&conn, SERVER, game).unwrap(),
        Some(dir.join("Twin Discs (USA).m3u"))
    );
    assert_eq!(
        install::content_paths(&conn, SERVER, game).unwrap().len(),
        4
    );
    let row = query::game(&conn, SERVER, game).unwrap().unwrap();
    assert_eq!(row.install_state, InstallState::Installed);
    assert_eq!(install::verify_on_disk(&conn, SERVER).unwrap(), 0);

    install::uninstall(&conn, SERVER, game, true).unwrap();
    assert!(!dir.exists());
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn two_disc_download_with_playlist_54() {
    if let Some(s) = testbed("RD_TESTBED_54") {
        two_disc_download_with_playlist(s).await;
    }
}

#[tokio::test]
#[ignore = "needs testbed"]
async fn two_disc_download_with_playlist_55() {
    if let Some(s) = testbed("RD_TESTBED_55") {
        two_disc_download_with_playlist(s).await;
    }
}
