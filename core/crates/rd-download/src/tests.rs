//! The queue against a local file server (wiremock) that honours `Range`
//! and `If-Range` like RomM's nginx, with knobs to cut transfers short.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rd_library::install;
use rd_library::{Db, mirror, roots};
use rd_model::{FileCategory, GameId, InstallState, RootId, ServerId};
use rd_romm::{ApiToken, ClientConfig, RommClient, ServerUrl};
use serde_json::json;
use sha1::{Digest, Sha1};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

use super::*;

const SERVER: ServerId = ServerId(1);

#[derive(Default)]
struct Files {
    /// file id -> (bytes, etag)
    files: HashMap<i64, (Vec<u8>, String)>,
    /// Cut the next full or partial body to this many bytes.
    truncate_next: Option<usize>,
    /// Answer the next requests with these statuses.
    fail_next: Vec<u16>,
    /// (file id, Range header, If-Range header) of every request.
    log: Vec<(i64, Option<String>, Option<String>)>,
    delay: Option<Duration>,
}

#[derive(Clone, Default)]
struct FileServer(Arc<Mutex<Files>>);

impl FileServer {
    fn s(&self) -> std::sync::MutexGuard<'_, Files> {
        self.0.lock().unwrap()
    }
}

impl Respond for FileServer {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let mut s = self.s();
        let segs: Vec<&str> = req
            .url
            .path()
            .split('/')
            .filter(|p| !p.is_empty())
            .collect();
        let header = |name: &str| {
            req.headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        let delay = s.delay;
        let with_delay = |t: ResponseTemplate| match delay {
            Some(d) => t.set_delay(d),
            None => t,
        };
        let ["api", "roms", id, "files", "content", _name] = segs.as_slice() else {
            return ResponseTemplate::new(404);
        };
        let id: i64 = id.parse().unwrap();
        s.log.push((id, header("range"), header("if-range")));
        if !s.fail_next.is_empty() {
            let status = s.fail_next.remove(0);
            return with_delay(
                ResponseTemplate::new(status).set_body_json(json!({"detail": "injected"})),
            );
        }
        let Some((bytes, etag)) = s.files.get(&id).cloned() else {
            return ResponseTemplate::new(404).set_body_json(json!({"detail": "no such file"}));
        };
        let len = bytes.len();
        let start = header("range")
            .and_then(|r| r.strip_prefix("bytes=").map(str::to_owned))
            .and_then(|r| r.trim_end_matches('-').parse::<usize>().ok());
        let range_ok = header("if-range").is_none_or(|v| v == etag);
        let truncate = s.truncate_next.take();
        let cut = |body: Vec<u8>| match truncate {
            Some(n) => body[..n.min(body.len())].to_vec(),
            None => body,
        };
        let t = match start {
            Some(start) if range_ok && start >= len => ResponseTemplate::new(416)
                .insert_header("content-range", format!("bytes */{len}").as_str()),
            Some(start) if range_ok => ResponseTemplate::new(206)
                .insert_header(
                    "content-range",
                    format!("bytes {start}-{}/{len}", len - 1).as_str(),
                )
                .insert_header("etag", etag.as_str())
                .set_body_bytes(cut(bytes[start..].to_vec())),
            _ => ResponseTemplate::new(200)
                .insert_header("etag", etag.as_str())
                .set_body_bytes(cut(bytes)),
        };
        with_delay(t)
    }
}

struct Env {
    _server: MockServer,
    files: FileServer,
    db: Db,
    root_dir: tempfile::TempDir,
    root: RootId,
    manager: DownloadManager,
    events: UnboundedReceiver<DownloadEvent>,
}

async fn env() -> Env {
    let server = MockServer::start().await;
    let files = FileServer::default();
    Mock::given(any())
        .respond_with(files.clone())
        .mount(&server)
        .await;
    let client = RommClient::with_token(
        ServerUrl::parse(&server.uri()).unwrap(),
        ClientConfig::default(),
        ApiToken::new("rmm_test").unwrap(),
    )
    .unwrap();
    let conn = rd_db::open_in_memory().unwrap();
    conn.execute(
        "INSERT INTO server (id, name, base_urls, client_device_identifier) VALUES (1, 't', '[]', 'd')",
        [],
    )
    .unwrap();
    let root_dir = tempfile::tempdir().unwrap();
    let root = roots::add(&conn, &root_dir.path().to_string_lossy()).unwrap();
    let db: Db = Arc::new(Mutex::new(conn));
    let (tx, rx) = unbounded_channel();
    let manager = DownloadManager::new(
        db.clone(),
        Arc::new(client),
        SERVER,
        root_dir.path().join("tmp"),
        tx,
    );
    manager.set_retry_base(Duration::from_millis(20));
    Env {
        _server: server,
        files,
        db,
        root_dir,
        root,
        manager,
        events: rx,
    }
}

fn sha1_hex(bytes: &[u8]) -> String {
    hex::encode(Sha1::digest(bytes))
}

fn payload(seed: &str, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0u32;
    while out.len() < len {
        out.extend_from_slice(&Sha1::digest(format!("{seed}:{i}").as_bytes()));
        i += 1;
    }
    out.truncate(len);
    out
}

struct TestFile {
    id: i64,
    name: &'static str,
    bytes: Vec<u8>,
    category: Option<&'static str>,
}

fn tf(id: i64, name: &'static str, bytes: Vec<u8>, category: Option<&'static str>) -> TestFile {
    TestFile {
        id,
        name,
        bytes,
        category,
    }
}

impl Env {
    /// Add a game to the mirror and its files to the file server.
    fn add_game(&self, id: i64, slug: &str, stem: &str, multi: bool, files: Vec<TestFile>) {
        let fs_name = if multi {
            stem.to_owned()
        } else {
            files[0].name.to_owned()
        };
        let full = format!("roms/{slug}/{fs_name}");
        let file_json: Vec<_> = files
            .iter()
            .map(|f| {
                json!({
                    "id": f.id, "rom_id": id, "file_name": f.name,
                    "full_path": if multi { format!("{full}/{}", f.name) } else { full.clone() },
                    "file_size_bytes": f.bytes.len(), "sha1_hash": sha1_hex(&f.bytes),
                    "category": f.category,
                })
            })
            .collect();
        let rom: rd_romm::Rom = serde_json::from_value(json!({
            "id": id, "platform_id": 1, "platform_slug": slug, "platform_fs_slug": slug,
            "name": stem, "fs_name": fs_name, "fs_name_no_ext": stem, "full_path": full,
            "has_multiple_files": multi, "files": file_json, "updated_at": "2026-11-30T00:00:00Z",
        }))
        .unwrap();
        mirror::upsert_game(&self.db.lock().unwrap(), SERVER, &rom, true).unwrap();
        let mut s = self.files.s();
        for f in files {
            s.files
                .insert(f.id, (f.bytes, format!("\"etag-{}\"", f.id)));
        }
    }

    fn single(&self, id: i64, name: &'static str, len: usize) -> Vec<u8> {
        let bytes = payload(name, len);
        self.add_game(
            id,
            "gb",
            name.trim_end_matches(".gb"),
            false,
            vec![tf(id * 10, name, bytes.clone(), None)],
        );
        bytes
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.root_dir.path().join(rel)
    }

    fn state(&self, game: i64) -> Option<InstallState> {
        install::get(&self.db.lock().unwrap(), SERVER, GameId(game))
            .unwrap()
            .map(|r| r.state)
    }

    /// Collect events until `done` matches one (or time runs out).
    async fn until(&mut self, mut done: impl FnMut(&DownloadEvent) -> bool) -> Vec<DownloadEvent> {
        let mut seen = Vec::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            match tokio::time::timeout_at(deadline, self.events.recv()).await {
                Ok(Some(e)) => {
                    let stop = done(&e);
                    seen.push(e);
                    if stop {
                        return seen;
                    }
                }
                _ => panic!("timed out; events so far: {seen:#?}"),
            }
        }
    }

    async fn installed(&mut self, game: i64) -> Vec<DownloadEvent> {
        self.until(|e| matches!(e, DownloadEvent::Installed { game_id, .. } if *game_id == game))
            .await
    }
}

fn states(events: &[DownloadEvent]) -> Vec<InstallState> {
    events
        .iter()
        .filter_map(|e| match e {
            DownloadEvent::StateChanged { state, .. } => Some(*state),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn installs_a_single_file_game() {
    let mut env = env().await;
    let bytes = env.single(1, "Pocket Farm (USA).gb", 300_000);
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    assert_eq!(env.state(1), Some(InstallState::Queued));
    env.manager.start();
    let events = env.installed(1).await;
    assert_eq!(
        states(&events),
        vec![
            InstallState::Queued,
            InstallState::Downloading,
            InstallState::Verifying,
            InstallState::Installed
        ]
    );
    assert!(matches!(
        events.last(),
        Some(DownloadEvent::Installed {
            game_id: 1,
            play_when_ready: false
        })
    ));
    assert!(events.iter().any(|e| matches!(
        e,
        DownloadEvent::Progress {
            received: 300_000,
            total: 300_000,
            ..
        }
    )));
    let target = env.path("gb/Pocket Farm (USA).gb");
    assert_eq!(std::fs::read(&target).unwrap(), bytes);
    assert!(!part_path(&target).exists());

    {
        let conn = env.db.lock().unwrap();
        let row = install::get(&conn, SERVER, GameId(1)).unwrap().unwrap();
        assert_eq!(row.state, InstallState::Installed);
        assert_eq!(row.rel_path.as_deref(), Some("gb/Pocket Farm (USA).gb"));
        assert_eq!(row.size_bytes, 300_000);
        assert!(row.installed_at.is_some());
        assert_eq!(
            row.files,
            vec![install::InstalledFile {
                file_id: 10,
                rel_path: "gb/Pocket Farm (USA).gb".into(),
                size: 300_000,
                sha1: Some(sha1_hex(&bytes)),
                verified: true
            }]
        );
        assert_eq!(
            install::content_paths(&conn, SERVER, GameId(1)).unwrap(),
            vec![target.clone()]
        );
        assert_eq!(
            install::launch_path(&conn, SERVER, GameId(1)).unwrap(),
            Some(target)
        );
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM download", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0, "finished downloads leave the queue");
    }
    assert!(env.manager.queue().unwrap().is_empty());

    // Queuing an installed game does nothing.
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    assert_eq!(env.state(1), Some(InstallState::Installed));
}

/// A bare HTTP/1.1 file server for one file. The first full response
/// announces the whole length but the connection drops after `cut` bytes,
/// like a network failure mid-transfer; later requests honour `Range` and
/// `If-Range` like nginx.
async fn flaky_server(
    bytes: Vec<u8>,
    etag: &'static str,
    cut: usize,
) -> (String, Arc<Mutex<Vec<(Option<String>, Option<String>)>>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    tokio::spawn(async move {
        let mut first = true;
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let mut req = Vec::new();
            let mut buf = [0u8; 4096];
            while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                match sock.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => req.extend_from_slice(&buf[..n]),
                }
            }
            let text = String::from_utf8_lossy(&req).to_string();
            let header = |name: &str| {
                text.lines()
                    .find_map(|l| {
                        l.split_once(':')
                            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
                    })
                    .map(|(_, v)| v.trim().to_owned())
            };
            let range = header("range");
            let if_range = header("if-range");
            seen.lock().unwrap().push((range.clone(), if_range.clone()));
            let len = bytes.len();
            let start = range
                .as_deref()
                .and_then(|r| r.strip_prefix("bytes="))
                .and_then(|r| r.trim_end_matches('-').parse::<usize>().ok())
                .filter(|_| if_range.as_deref().is_none_or(|v| v == etag));
            let (head, body) = match start {
                Some(s) => (
                    format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {s}-{}/{len}\r\nETag: {etag}\r\nConnection: close\r\n\r\n",
                        len - s,
                        len - 1
                    ),
                    bytes[s..].to_vec(),
                ),
                None => (
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {len}\r\nETag: {etag}\r\nConnection: close\r\n\r\n"
                    ),
                    if first {
                        bytes[..cut].to_vec()
                    } else {
                        bytes.clone()
                    },
                ),
            };
            first = false;
            let _ = sock.write_all(head.as_bytes()).await;
            let _ = sock.write_all(&body).await;
            let _ = sock.shutdown().await;
        }
    });
    (url, log)
}

#[tokio::test]
async fn an_interrupted_transfer_resumes_with_range_and_if_range() {
    let bytes = payload("Tiny Dungeon (World).gb", 200_000);
    let (url, log) = flaky_server(bytes.clone(), "\"v1\"", 70_001).await;
    let mut env = env().await;
    // Point a manager at the flaky server, over the same database.
    let client = RommClient::with_token(
        ServerUrl::parse(&url).unwrap(),
        ClientConfig::default(),
        ApiToken::new("rmm_test").unwrap(),
    )
    .unwrap();
    let (tx, rx) = unbounded_channel();
    env.manager =
        DownloadManager::new(env.db.clone(), Arc::new(client), SERVER, PathBuf::new(), tx);
    env.manager.set_retry_base(Duration::from_millis(20));
    env.events = rx;
    env.add_game(
        1,
        "gb",
        "Tiny Dungeon (World)",
        false,
        vec![tf(10, "Tiny Dungeon (World).gb", bytes.clone(), None)],
    );
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    env.manager.start();
    let events = env.installed(1).await;
    // Downloading, cut off, queued for a retry, then resumed.
    assert_eq!(
        states(&events),
        vec![
            InstallState::Queued,
            InstallState::Downloading,
            InstallState::Queued,
            InstallState::Downloading,
            InstallState::Verifying,
            InstallState::Installed
        ]
    );
    let log = log.lock().unwrap().clone();
    assert_eq!(log.len(), 2, "{log:?}");
    assert_eq!(log[0], (None, None));
    assert_eq!(log[1], (Some("bytes=70001-".into()), Some("\"v1\"".into())));
    assert_eq!(
        std::fs::read(env.path("gb/Tiny Dungeon (World).gb")).unwrap(),
        bytes
    );
}

#[tokio::test]
async fn a_file_that_changed_size_on_the_server_fails_clearly() {
    let mut env = env().await;
    env.single(1, "Shrunk.gb", 20_000);
    // The server now sends fewer bytes than the mirror expects.
    env.files.s().truncate_next = Some(5_000);
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    env.manager.start();
    let events = env
        .until(|e| matches!(e, DownloadEvent::Failed { .. }))
        .await;
    assert!(matches!(
        events.last(),
        Some(DownloadEvent::Failed { failure: Failure::ChangedOnServer { file }, .. }) if file == "Shrunk.gb"
    ));
}

#[tokio::test]
async fn a_changed_file_restarts_and_a_complete_part_is_kept() {
    let mut env = env().await;
    let a = env.single(1, "Alpha.gb", 50_000);
    let b = env.single(2, "Beta.gb", 40_000);
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    env.manager
        .enqueue_game(GameId(2), env.root, EnqueueOptions::default())
        .unwrap();
    // Game 1: a stale part from another version of the file (its ETag no
    // longer matches), so the server answers 200 and the part starts over.
    std::fs::create_dir_all(env.path("gb")).unwrap();
    std::fs::write(part_path(&env.path("gb/Alpha.gb")), vec![0xEE; 1234]).unwrap();
    // Game 2: the whole file is already in the part; the server answers 416.
    std::fs::write(part_path(&env.path("gb/Beta.gb")), &b).unwrap();
    env.db
        .lock()
        .unwrap()
        .execute_batch(
            "UPDATE download SET etag = '\"old\"' WHERE game_id = 1;
             UPDATE download SET etag = '\"etag-20\"' WHERE game_id = 2;",
        )
        .unwrap();
    env.manager.start();
    let mut done = 0;
    env.until(|e| {
        if matches!(e, DownloadEvent::Installed { .. }) {
            done += 1;
        }
        done == 2
    })
    .await;
    assert_eq!(std::fs::read(env.path("gb/Alpha.gb")).unwrap(), a);
    assert_eq!(std::fs::read(env.path("gb/Beta.gb")).unwrap(), b);
    let log = env.files.s().log.clone();
    assert!(log.contains(&(10, Some("bytes=1234-".into()), Some("\"old\"".into()))));
    assert!(log.contains(&(20, Some("bytes=40000-".into()), Some("\"etag-20\"".into()))));
    assert_eq!(
        log.iter().filter(|l| l.0 == 20).count(),
        1,
        "416 means done"
    );
}

#[tokio::test]
async fn a_corrupt_download_is_retried_and_then_fails() {
    let mut env = env().await;
    env.single(1, "Broken.gb", 10_000);
    // The server's bytes no longer match the mirror's SHA-1.
    env.files.s().files.get_mut(&10).unwrap().0[5] ^= 0xFF;
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    env.manager.start();
    let events = env
        .until(|e| matches!(e, DownloadEvent::Failed { .. }))
        .await;
    let Some(DownloadEvent::Failed {
        failure: Failure::Checksum { detail },
        ..
    }) = events.last()
    else {
        panic!("{:?}", events.last())
    };
    assert!(
        detail.contains("did not match the server's sha1")
            && !detail.contains("downloading it again"),
        "{detail}"
    );
    assert_eq!(
        env.files.s().log.len(),
        worker::MISMATCH_ATTEMPTS as usize,
        "a file that keeps failing verification is fetched only twice"
    );
    assert!(env.files.s().log.iter().all(|l| l.1.is_none()));
    assert_eq!(env.state(1), Some(InstallState::Failed));
    assert!(!env.path("gb/Broken.gb").exists());
    let q = env.manager.queue().unwrap();
    assert_eq!(q.len(), 1);
    assert_eq!(q[0].state, InstallState::Failed);
    assert!(matches!(
        &q[0].error,
        Some(Failure::Checksum { detail }) if detail.contains("sha1")
    ));

    // Fixed on the server: resume retries from scratch.
    let good = payload("Broken.gb", 10_000);
    env.files.s().files.get_mut(&10).unwrap().0 = good.clone();
    env.manager.resume(GameId(1)).unwrap();
    env.installed(1).await;
    assert_eq!(std::fs::read(env.path("gb/Broken.gb")).unwrap(), good);
}

#[tokio::test]
async fn server_errors_retry_and_a_missing_file_fails_at_once() {
    let mut env = env().await;
    env.single(1, "Flaky.gb", 5_000);
    env.files.s().fail_next = vec![503, 502];
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    env.manager.start();
    env.installed(1).await;
    assert_eq!(env.files.s().log.len(), 3);

    env.single(2, "Gone.gb", 5_000);
    env.files.s().files.remove(&20);
    env.manager
        .enqueue_game(GameId(2), env.root, EnqueueOptions::default())
        .unwrap();
    let events = env
        .until(|e| matches!(e, DownloadEvent::Failed { .. }))
        .await;
    assert!(matches!(
        events.last(),
        Some(DownloadEvent::Failed {
            game_id: 2,
            failure: Failure::NotOnServer
        })
    ));
}

#[tokio::test]
async fn a_two_disc_game_gets_a_playlist() {
    let mut env = env().await;
    let disc = |n: u8| payload(&format!("disc {n}"), 100_000);
    let cue = |n: u8| {
        format!("FILE \"Twin Discs (USA) (Disc {n}).bin\" BINARY\n  TRACK 01 MODE2/2352\n")
            .into_bytes()
    };
    let files = vec![
        tf(13, "Twin Discs (USA) (Disc 2).cue", cue(2), Some("game")),
        tf(10, "Twin Discs (USA) (Disc 1).bin", disc(1), Some("game")),
        tf(12, "Twin Discs (USA) (Disc 2).bin", disc(2), Some("game")),
        tf(11, "Twin Discs (USA) (Disc 1).cue", cue(1), Some("game")),
        tf(14, "Manual.pdf", b"%PDF".to_vec(), Some("manual")),
    ];
    env.add_game(7, "psx", "Twin Discs (USA)", true, files);
    env.manager
        .enqueue_game(
            GameId(7),
            env.root,
            EnqueueOptions {
                policy: InstallPolicy {
                    make_m3u: true,
                    extract_archives: false,
                },
                ..EnqueueOptions::default()
            },
        )
        .unwrap();
    env.manager.start();
    env.installed(7).await;

    let dir = env.path("psx/Twin Discs (USA)");
    let m3u = std::fs::read_to_string(dir.join("Twin Discs (USA).m3u")).unwrap();
    assert_eq!(
        m3u,
        "Twin Discs (USA) (Disc 1).cue\nTwin Discs (USA) (Disc 2).cue\n"
    );
    assert_eq!(
        std::fs::read(dir.join("Twin Discs (USA) (Disc 2).bin")).unwrap(),
        disc(2)
    );
    assert!(
        !dir.join("Manual.pdf").exists(),
        "manuals are not taken by default"
    );
    let conn = env.db.lock().unwrap();
    let row = install::get(&conn, SERVER, GameId(7)).unwrap().unwrap();
    assert_eq!(row.rel_path.as_deref(), Some("psx/Twin Discs (USA)"));
    assert_eq!(
        row.files
            .iter()
            .map(|f| f.rel_path.as_str())
            .collect::<Vec<_>>(),
        vec![
            "psx/Twin Discs (USA)/Twin Discs (USA) (Disc 1).bin",
            "psx/Twin Discs (USA)/Twin Discs (USA) (Disc 1).cue",
            "psx/Twin Discs (USA)/Twin Discs (USA) (Disc 2).bin",
            "psx/Twin Discs (USA)/Twin Discs (USA) (Disc 2).cue",
            "psx/Twin Discs (USA)/Twin Discs (USA).m3u",
        ]
    );
    assert_eq!(
        install::launch_path(&conn, SERVER, GameId(7)).unwrap(),
        Some(dir.join("Twin Discs (USA).m3u"))
    );
    assert_eq!(
        install::content_paths(&conn, SERVER, GameId(7))
            .unwrap()
            .len(),
        4
    );

    // Uninstalling removes everything, folder included.
    install::uninstall(&conn, SERVER, GameId(7), true).unwrap();
    assert!(!dir.exists());
    assert!(env.root_dir.path().is_dir());
}

#[tokio::test]
async fn extra_categories_are_taken_on_request() {
    let mut env = env().await;
    let files = vec![
        tf(30, "Game.gba", payload("g", 1000), None),
        tf(31, "Game DLC.gba", payload("d", 500), Some("dlc")),
    ];
    env.add_game(3, "gba", "Game (USA)", true, files);
    env.manager
        .enqueue_game(
            GameId(3),
            env.root,
            EnqueueOptions {
                include_categories: vec![FileCategory::Game, FileCategory::Dlc],
                ..EnqueueOptions::default()
            },
        )
        .unwrap();
    env.manager.start();
    env.installed(3).await;
    assert!(env.path("gba/Game (USA)/Game DLC.gba").exists());
    let conn = env.db.lock().unwrap();
    assert_eq!(
        install::content_paths(&conn, SERVER, GameId(3)).unwrap(),
        vec![env.path("gba/Game (USA)/Game.gba")],
        "DLC is installed but not launched"
    );
}

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut w = zip::ZipWriter::new(&mut buf);
    for (name, data) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
    buf.into_inner()
}

#[tokio::test]
async fn archives_are_extracted_when_the_player_needs_it() {
    let mut env = env().await;
    let rom = payload("rom", 4096);
    let zip = zip_bytes(&[
        ("Starfall Tactics (USA).gba", &rom),
        ("docs/readme.txt", b"hi"),
    ]);
    env.add_game(
        4,
        "gba",
        "Starfall Tactics (USA)",
        false,
        vec![tf(40, "Starfall Tactics (USA).zip", zip, None)],
    );
    env.manager
        .enqueue_game(
            GameId(4),
            env.root,
            EnqueueOptions {
                policy: InstallPolicy {
                    make_m3u: true,
                    extract_archives: true,
                },
                ..EnqueueOptions::default()
            },
        )
        .unwrap();
    env.manager.start();
    let events = env.installed(4).await;
    assert!(states(&events).contains(&InstallState::Extracting));
    assert!(
        !env.path("gba/Starfall Tactics (USA).zip").exists(),
        "the archive is removed"
    );
    let dir = env.path("gba/Starfall Tactics (USA)");
    assert_eq!(
        std::fs::read(dir.join("Starfall Tactics (USA).gba")).unwrap(),
        rom
    );
    let conn = env.db.lock().unwrap();
    let row = install::get(&conn, SERVER, GameId(4)).unwrap().unwrap();
    assert_eq!(row.rel_path.as_deref(), Some("gba/Starfall Tactics (USA)"));
    assert_eq!(
        row.files
            .iter()
            .map(|f| (f.file_id, f.rel_path.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (40, "gba/Starfall Tactics (USA)/docs/readme.txt"),
            (40, "gba/Starfall Tactics (USA)/Starfall Tactics (USA).gba"),
        ]
    );
    assert_eq!(install::verify_on_disk(&conn, SERVER).unwrap(), 0);
}

#[tokio::test]
async fn the_queue_state_machine() {
    use InstallState::*;
    let mut env = env().await;
    for (id, name) in [(1, "A.gb"), (2, "B.gb"), (3, "C.gb")] {
        env.single(id, name, 1000);
    }
    let opts = |priority| EnqueueOptions {
        priority,
        ..EnqueueOptions::default()
    };
    // Not started: everything stays queued.
    env.manager
        .enqueue_game(GameId(1), env.root, opts(0))
        .unwrap();
    env.manager
        .enqueue_game(GameId(2), env.root, opts(5))
        .unwrap();
    env.manager
        .enqueue_game(GameId(3), env.root, opts(0))
        .unwrap();
    let order = |env: &Env| -> Vec<(i64, InstallState)> {
        env.manager
            .queue()
            .unwrap()
            .iter()
            .map(|s| (s.game_id, s.state))
            .collect()
    };
    assert_eq!(order(&env), vec![(2, Queued), (1, Queued), (3, Queued)]);

    // "Play now" jumps to the front.
    env.manager
        .enqueue_game(
            GameId(3),
            env.root,
            EnqueueOptions {
                play_when_ready: true,
                ..EnqueueOptions::default()
            },
        )
        .unwrap();
    assert_eq!(order(&env), vec![(3, Queued), (2, Queued), (1, Queued)]);

    // Reorder: game 1 moves up.
    env.manager.set_priority(GameId(1), 7).unwrap();
    assert_eq!(order(&env), vec![(1, Queued), (3, Queued), (2, Queued)]);
    env.manager.set_priority(GameId(1), 0).unwrap();

    // A paused game keeps its place; the workers skip it.
    env.manager.pause(GameId(2)).unwrap();
    assert_eq!(order(&env), vec![(3, Queued), (2, Paused), (1, Queued)]);
    env.manager.pause(GameId(2)).unwrap(); // no-op
    env.manager.resume(GameId(2)).unwrap();
    assert_eq!(order(&env), vec![(3, Queued), (2, Queued), (1, Queued)]);
    env.manager.cancel(GameId(1)).unwrap();
    assert_eq!(order(&env), vec![(3, Queued), (2, Queued)]);
    assert_eq!(env.state(1), None);
    let events = env
        .until(|e| {
            matches!(
                e,
                DownloadEvent::StateChanged {
                    game_id: 1,
                    state: NotInstalled
                }
            )
        })
        .await;
    assert_eq!(
        states(&events),
        vec![Queued, Queued, Queued, Paused, Queued, NotInstalled]
    );

    // Started: both finish, and the play-now one says so.
    env.manager.start();
    let mut installed = Vec::new();
    env.until(|e| {
        if let DownloadEvent::Installed {
            game_id,
            play_when_ready,
        } = e
        {
            installed.push((*game_id, *play_when_ready));
        }
        installed.len() == 2
    })
    .await;
    installed.sort();
    assert_eq!(installed, vec![(2, false), (3, true)]);
    assert!(env.manager.queue().unwrap().is_empty());
}

#[test]
fn workers_take_the_highest_priority_then_the_oldest() {
    let conn = rd_db::open_in_memory().unwrap();
    conn.execute_batch(
        "INSERT INTO server (id, name, base_urls, client_device_identifier) VALUES (1, 't', '[]', 'd');
         INSERT INTO install (server_id, game_id, state) VALUES (1, 1, 'queued'), (1, 2, 'queued'),
                                                               (1, 3, 'queued'), (1, 4, 'paused'),
                                                               (1, 5, 'queued');
         INSERT INTO download (id, server_id, game_id, file_id, file_name, target_path, size, state, priority,
                               next_attempt_at, created_at, updated_at) VALUES
            (1, 1, 1, 10, 'a', '/a', 1, 'queued', 0, NULL, 'x', 'x'),
            (2, 1, 2, 20, 'b', '/b', 1, 'queued', 5, NULL, 'x', 'x'),
            (3, 1, 3, 30, 'c', '/c', 1, 'queued', 5, NULL, 'x', 'x'),
            (4, 1, 4, 40, 'd', '/d', 1, 'paused', 9, NULL, 'x', 'x'),
            (5, 1, 5, 50, 'e', '/e', 1, 'queued', 9, '2999-01-01T00:00:00.000000Z', 'x', 'x');",
    )
    .unwrap();
    let now = chrono::Utc::now();
    let mut order = Vec::new();
    while let Some(game) = queue::claim_next(&conn, SERVER, now).unwrap() {
        order.push(game);
    }
    assert_eq!(order, vec![2, 3, 1], "paused and backing-off games wait");
    assert_eq!(
        queue::next_due(&conn, SERVER).unwrap(),
        rd_romm::time::parse_datetime("2999-01-01T00:00:00Z")
    );
    let late = rd_romm::time::parse_datetime("3000-01-01T00:00:00Z").unwrap();
    assert_eq!(queue::claim_next(&conn, SERVER, late).unwrap(), Some(5));
}

#[test]
fn reordering_moves_waiting_games_and_the_workers_follow() {
    let conn = rd_db::open_in_memory().unwrap();
    conn.execute_batch(
        "INSERT INTO server (id, name, base_urls, client_device_identifier) VALUES (1, 't', '[]', 'd');
         INSERT INTO install (server_id, game_id, state) VALUES (1, 1, 'downloading'), (1, 2, 'queued'),
                                                               (1, 3, 'paused'), (1, 4, 'queued'),
                                                               (1, 5, 'failed'), (1, 6, 'queued');
         INSERT INTO download (id, server_id, game_id, file_id, file_name, target_path, size, state, priority,
                               created_at, updated_at) VALUES
            (1, 1, 1, 10, 'a', '/a', 1, 'downloading', 9, 'x', 'x'),
            (2, 1, 2, 20, 'b', '/b', 1, 'queued', 0, 'x', 'x'),
            (3, 1, 3, 30, 'c', '/c', 1, 'paused', 0, 'x', 'x'),
            (4, 1, 4, 40, 'd', '/d', 1, 'queued', 0, 'x', 'x'),
            (5, 1, 5, 50, 'e', '/e', 1, 'failed', 0, 'x', 'x'),
            (6, 1, 6, 60, 'f', '/f', 1, 'queued', 0, 'x', 'x');",
    )
    .unwrap();
    let listed = |conn: &rusqlite::Connection| -> Vec<i64> {
        queue::list(conn, SERVER)
            .unwrap()
            .iter()
            .map(|r| r.game_id)
            .collect()
    };
    // Running first, then the waiting games (paused 3 in its place), failed last.
    assert_eq!(listed(&conn), vec![1, 2, 3, 4, 6, 5]);
    assert_eq!(
        queue::waiting_order(&conn, SERVER).unwrap(),
        vec![2, 3, 4, 6]
    );

    // (game, to, moved, waiting order after)
    let table: &[(i64, usize, bool, &[i64])] = &[
        (6, 0, true, &[6, 2, 3, 4]),
        (2, 3, true, &[6, 3, 4, 2]),
        (3, 1, true, &[6, 3, 4, 2]),
        (4, 99, true, &[6, 3, 2, 4]),
        // Running, failed and unknown games do not move.
        (1, 0, false, &[6, 3, 2, 4]),
        (5, 0, false, &[6, 3, 2, 4]),
        (42, 0, false, &[6, 3, 2, 4]),
    ];
    for (game, to, moved, after) in table {
        assert_eq!(
            queue::move_waiting(&conn, SERVER, GameId(*game), *to).unwrap(),
            *moved,
            "move {game} to {to}"
        );
        assert_eq!(
            queue::waiting_order(&conn, SERVER).unwrap(),
            after.to_vec(),
            "after moving {game} to {to}"
        );
    }
    assert_eq!(listed(&conn), vec![1, 6, 3, 2, 4, 5]);

    // A game queued later joins at the end; "Play now" still jumps ahead.
    conn.execute_batch(
        "INSERT INTO install (server_id, game_id, state) VALUES (1, 7, 'queued'), (1, 8, 'queued');
         INSERT INTO download (id, server_id, game_id, file_id, file_name, target_path, size, state, priority,
                               created_at, updated_at) VALUES
            (7, 1, 7, 70, 'g', '/g', 1, 'queued', 0, 'x', 'x'),
            (8, 1, 8, 80, 'h', '/h', 1, 'queued', 10, 'x', 'x');",
    )
    .unwrap();
    assert_eq!(
        queue::waiting_order(&conn, SERVER).unwrap(),
        vec![8, 6, 3, 2, 4, 7]
    );

    // The workers take the waiting games in that order, skipping the paused one.
    let now = chrono::Utc::now();
    let mut claimed = Vec::new();
    while let Some(game) = queue::claim_next(&conn, SERVER, now).unwrap() {
        claimed.push(game);
    }
    assert_eq!(claimed, vec![8, 6, 2, 4, 7]);
}

#[tokio::test]
async fn the_manager_reorders_and_reports_speed_fields() {
    use InstallState::*;
    let env = env().await;
    for (id, name) in [(1, "A.gb"), (2, "B.gb"), (3, "C.gb")] {
        env.single(id, name, 1000);
        env.manager
            .enqueue_game(GameId(id), env.root, EnqueueOptions::default())
            .unwrap();
    }
    assert!(env.manager.move_in_queue(GameId(3), 0).unwrap());
    assert!(!env.manager.move_in_queue(GameId(9), 0).unwrap());
    let queue = env.manager.queue().unwrap();
    assert_eq!(
        queue
            .iter()
            .map(|s| (s.game_id, s.state))
            .collect::<Vec<_>>(),
        vec![(3, Queued), (1, Queued), (2, Queued)]
    );
    // Not running: no speed or time left yet.
    assert!(
        queue
            .iter()
            .all(|s| s.bytes_per_sec.is_none() && s.eta_secs.is_none())
    );
}

#[tokio::test]
async fn pause_and_cancel_stop_a_running_download() {
    let mut env = env().await;
    env.single(1, "Slow.gb", 50_000);
    env.single(2, "Doomed.gb", 50_000);
    env.files.s().delay = Some(Duration::from_millis(400));
    env.manager.start();
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    env.manager
        .enqueue_game(GameId(2), env.root, EnqueueOptions::default())
        .unwrap();
    let mut downloading = 0;
    env.until(|e| {
        if matches!(
            e,
            DownloadEvent::StateChanged {
                state: InstallState::Downloading,
                ..
            }
        ) {
            downloading += 1;
        }
        downloading == 2
    })
    .await;
    env.manager.pause(GameId(1)).unwrap();
    env.manager.cancel(GameId(2)).unwrap();
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(env.state(1), Some(InstallState::Paused));
    assert_eq!(env.state(2), None);
    assert!(!env.path("gb/Doomed.gb").exists());
    assert!(!part_path(&env.path("gb/Doomed.gb")).exists());

    env.files.s().delay = None;
    env.manager.resume(GameId(1)).unwrap();
    env.installed(1).await;
    assert!(env.path("gb/Slow.gb").exists());
}

#[tokio::test]
async fn interrupted_downloads_resume_after_a_restart() {
    let mut env = env().await;
    let bytes = env.single(1, "Restart.gb", 30_000);
    env.manager
        .enqueue_game(GameId(1), env.root, EnqueueOptions::default())
        .unwrap();
    // As if the app died mid-transfer: rows say downloading, part is on disk.
    std::fs::create_dir_all(env.path("gb")).unwrap();
    std::fs::write(part_path(&env.path("gb/Restart.gb")), &bytes[..12_345]).unwrap();
    env.db
        .lock()
        .unwrap()
        .execute_batch(
            "UPDATE install SET state = 'downloading';
             UPDATE download SET state = 'downloading', received = 12345, etag = '\"etag-10\"';",
        )
        .unwrap();
    env.manager.start();
    env.installed(1).await;
    assert_eq!(std::fs::read(env.path("gb/Restart.gb")).unwrap(), bytes);
    assert_eq!(
        env.files.s().log,
        vec![(10, Some("bytes=12345-".into()), Some("\"etag-10\"".into()))]
    );
}

#[tokio::test]
async fn enqueue_refuses_what_it_cannot_do() {
    let env = env().await;
    let err = |r: anyhow::Result<()>| r.unwrap_err().downcast::<DownloadError>().unwrap();
    assert_eq!(
        err(env
            .manager
            .enqueue_game(GameId(9), env.root, EnqueueOptions::default())),
        DownloadError::UnknownGame(9)
    );
    env.single(1, "Huge.gb", 10);
    env.db
        .lock()
        .unwrap()
        .execute("UPDATE game_file SET size = 4611686018427387904", [])
        .unwrap();
    assert!(matches!(
        err(env
            .manager
            .enqueue_game(GameId(1), env.root, EnqueueOptions::default())),
        DownloadError::NotEnoughSpace { .. }
    ));
    assert_eq!(
        err(env
            .manager
            .enqueue_game(GameId(1), RootId(77), EnqueueOptions::default())),
        DownloadError::UnknownRoot(77)
    );
    assert_eq!(
        err(env.manager.enqueue_game(
            GameId(1),
            env.root,
            EnqueueOptions {
                include_categories: vec![FileCategory::Manual],
                ..EnqueueOptions::default()
            }
        )),
        DownloadError::NothingToDownload(1)
    );
    mirror::mark_games_removed(&env.db.lock().unwrap(), SERVER, &[1]).unwrap();
    assert_eq!(
        err(env
            .manager
            .enqueue_game(GameId(1), env.root, EnqueueOptions::default())),
        DownloadError::NotOnServer(1)
    );
    assert!(env.manager.queue().unwrap().is_empty());
}
