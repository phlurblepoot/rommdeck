//! Built-in sample data for UI development, screenshots and widget tests.
//! Every title here is invented. Behaviour worth knowing when testing the UI:
//! - pairing approves on the third poll;
//! - "Harbor Lights" (SNES) returns a save conflict on Play;
//! - "Starfall Tactics" (GBA) is downloading when the app starts;
//! - downloads take about six seconds and emit progress events;
//! - Play (and "Download and play" once the download ends) simulates a
//!   four-second game session, and the controller is suspended meanwhile, as
//!   for a real game.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use anyhow::{anyhow, Result};
use rd_core::diagnostics::{self, Facts};
use rd_platform::AppPaths;

use crate::api::app::emit;
use crate::api::types::*;

const PLATFORMS: &[(i64, &str, &str, u32)] = &[
    (1, "nes", "Nintendo Entertainment System", 0xFFE5484D),
    (2, "snes", "Super Nintendo", 0xFF7A5CFF),
    (3, "gb", "Game Boy", 0xFF8DB600),
    (4, "gba", "Game Boy Advance", 0xFF4C6EF5),
    (5, "n64", "Nintendo 64", 0xFF2FB344),
    (6, "nds", "Nintendo DS", 0xFF9AA4B2),
    (7, "genesis", "Sega Genesis", 0xFF1C7ED6),
    (8, "psx", "PlayStation", 0xFF868E96),
];

const GAMES: &[(&str, &str)] = &[
    ("nes", "Lantern Keep"),
    ("nes", "Pixel Racer"),
    ("nes", "Moonlit Mansion"),
    ("nes", "Copper Knight"),
    ("nes", "Tidepool Trek"),
    ("snes", "Harbor Lights"),
    ("snes", "Sky Garden"),
    ("snes", "Crystal Courier"),
    ("snes", "Ember Saga"),
    ("snes", "Velvet Circuit"),
    ("gb", "Tiny Dungeon"),
    ("gb", "Pocket Farm"),
    ("gb", "Signal Lost"),
    ("gb", "Owl Post"),
    ("gb", "Brick Garden"),
    ("gba", "Starfall Tactics"),
    ("gba", "River Run Advance"),
    ("gba", "Mosaic Mages"),
    ("gba", "Clockwork Isle"),
    ("gba", "Neon Drift"),
    ("n64", "Summit Rally 64"),
    ("n64", "Paper Fortress"),
    ("n64", "Orbit Golf"),
    ("n64", "Thunder Valley"),
    ("n64", "Hollow Grove"),
    ("nds", "Twin Screen Tales"),
    ("nds", "Stylus Quest"),
    ("nds", "Lumen Labs"),
    ("nds", "Garden Detective"),
    ("nds", "Folded Worlds"),
    ("genesis", "Blast Track"),
    ("genesis", "Chrome Ninja"),
    ("genesis", "Coral Kingdom"),
    ("genesis", "Turbo Comet"),
    ("genesis", "Iron Harbor"),
    ("psx", "Twin Discs"),
    ("psx", "Glass Cathedral"),
    ("psx", "Midnight Metro"),
    ("psx", "Polygon Pilots"),
    ("psx", "Saltwater Requiem"),
];

/// A demo game's id: 100 plus its place in the sample list.
pub(crate) fn demo_game_id(name: &str) -> Option<i64> {
    GAMES
        .iter()
        .position(|(_, n)| *n == name)
        .map(|i| 100 + i as i64)
}

const CONFLICT_GAME: &str = "Harbor Lights";
const DOWNLOADING_GAME: &str = "Starfall Tactics";

#[derive(Clone)]
pub(crate) struct DemoGame {
    pub(crate) tile: GameTile,
    pub(crate) year: i32,
    /// 0 is the newest on the pretend server.
    pub(crate) added_rank: usize,
    pub(crate) size: u64,
    pub(crate) genres: &'static [&'static str],
}

struct DemoState {
    paired: bool,
    polls: u32,
    games: Vec<DemoGame>,
    downloads: HashMap<i64, (u64, u64)>, // game id -> (received, total)
    conflicts: Vec<ConflictInfo>,
}

pub struct DemoBackend {
    state: Arc<Mutex<DemoState>>,
    /// The host's folders: the log is real in demo mode too.
    paths: AppPaths,
    /// Appearance preferences, kept in a database of the demo's own.
    appearance: rd_core::appearance::Appearance,
    /// Home layouts, in memory (`home_backend`).
    home: crate::home_backend::DemoHome,
}

/// The demo's pretend server.
const DEMO_SERVER: &str = "https://romm.example";

/// The demo keeps its appearance preferences in its own small database in
/// the app folder, so they survive a restart without touching the real one.
fn demo_appearance(paths: &AppPaths) -> rd_core::appearance::Appearance {
    let path = paths.data_dir.join("demo-appearance.sqlite");
    rd_core::appearance::Appearance::open(&path)
        .or_else(|_| rd_core::appearance::Appearance::in_memory())
        .expect("an in-memory database opens")
}

fn color_for(name: &str) -> u32 {
    // Stable pleasant colour from the name: hue from a hash, fixed saturation/lightness.
    let h = name.bytes().fold(2166136261u32, |acc, b| {
        (acc ^ b as u32).wrapping_mul(16777619)
    });
    let hue = (h % 360) as f32;
    let (s, l) = (0.55f32, 0.52f32);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (hue / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |v: f32| ((v + m) * 255.0).round() as u32;
    0xFF00_0000 | (to(r) << 16) | (to(g) << 8) | to(b)
}

/// Simulated sessions still "running". Changed and applied to the input hub
/// under one lock, so overlapping sessions cannot leave it in the wrong state.
static RUNNING_SESSIONS: Mutex<usize> = Mutex::new(0);

fn session_running(started: bool) {
    let mut running = RUNNING_SESSIONS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    *running = if started {
        *running + 1
    } else {
        running.saturating_sub(1)
    };
    crate::input::set_game_running(*running > 0);
}

/// A pretend game session: SessionStarted now, SessionEnded four seconds later.
fn simulate_session(id: i64) {
    session_running(true);
    emit(AppEvent::SessionStarted { game_id: id });
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(4));
        emit(AppEvent::SessionEnded { game_id: id });
        session_running(false);
        emit(AppEvent::Notice {
            level: NoticeLevel::Success,
            message: "Save synced to RomM".into(),
        });
    });
}

impl DemoBackend {
    pub fn new(paths: AppPaths) -> Self {
        let mut games = Vec::new();
        for (i, (slug, name)) in GAMES.iter().enumerate() {
            let (pid, _, pname, _) = PLATFORMS.iter().find(|p| p.1 == *slug).copied().unwrap();
            let id = 100 + i as i64;
            let installed = i % 3 == 0 || *name == CONFLICT_GAME;
            let install = if *name == DOWNLOADING_GAME {
                InstallStatus::Downloading { progress: 0.35 }
            } else if installed {
                InstallStatus::Installed
            } else {
                InstallStatus::NotInstalled
            };
            let last_played = if installed && i % 2 == 0 {
                Some(format!(
                    "2026-11-{:02}T{:02}:15:00Z",
                    29 - (i % 20),
                    10 + i % 12
                ))
            } else {
                None
            };
            let sync = match (&install, name) {
                (_, n) if *n == CONFLICT_GAME => SyncBadge::Conflict,
                (InstallStatus::Installed, _) => SyncBadge::Synced,
                _ => SyncBadge::None,
            };
            games.push(DemoGame {
                tile: GameTile {
                    id,
                    platform_id: pid,
                    platform_slug: slug.to_string(),
                    platform_name: pname.to_string(),
                    name: name.to_string(),
                    cover_path: None,
                    color: color_for(name),
                    install,
                    sync,
                    favorite: i % 7 == 0,
                    last_played,
                },
                year: 1988 + (i as i32 * 7) % 15,
                added_rank: (i * 17) % GAMES.len(),
                size: 512 * 1024 * (1 + (i as u64 * 13) % 40),
                genres: crate::library_backend::demo_genres(name),
            });
        }
        let downloading_id = games
            .iter()
            .find(|g| g.tile.name == DOWNLOADING_GAME)
            .unwrap()
            .tile
            .id;
        let size = games
            .iter()
            .find(|g| g.tile.id == downloading_id)
            .unwrap()
            .size;
        let mut downloads = HashMap::new();
        downloads.insert(downloading_id, (size * 35 / 100, size));
        let backend = Self {
            state: Arc::new(Mutex::new(DemoState {
                paired: true,
                polls: 0,
                games,
                downloads,
                conflicts: Vec::new(),
            })),
            appearance: demo_appearance(&paths),
            home: crate::home_backend::DemoHome::default(),
            paths,
        };
        backend.run_download(downloading_id, false);
        backend
    }

    pub fn appearance(&self) -> &rd_core::appearance::Appearance {
        &self.appearance
    }

    pub(crate) fn home(&self) -> &crate::home_backend::DemoHome {
        &self.home
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, DemoState>> {
        self.state
            .lock()
            .map_err(|_| anyhow!("demo state poisoned"))
    }

    pub(crate) fn game(&self, id: i64) -> Result<DemoGame> {
        self.lock()?
            .games
            .iter()
            .find(|g| g.tile.id == id)
            .cloned()
            .ok_or_else(|| anyhow!("no game {id}"))
    }

    /// Advance a download in a background thread, emitting progress events.
    fn run_download(&self, game_id: i64, play_when_ready: bool) {
        let state = Arc::clone(&self.state);
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(250));
            let mut s = match state.lock() {
                Ok(s) => s,
                Err(_) => return,
            };
            let Some(&(received, total)) = s.downloads.get(&game_id) else {
                return;
            };
            let paused = matches!(
                s.games
                    .iter()
                    .find(|g| g.tile.id == game_id)
                    .map(|g| &g.tile.install),
                Some(InstallStatus::Paused { .. })
            );
            if paused {
                continue;
            }
            let received = (received + total / 24).min(total);
            let progress = received as f32 / total as f32;
            if let Some(g) = s.games.iter_mut().find(|g| g.tile.id == game_id) {
                g.tile.install = if received >= total {
                    InstallStatus::Installed
                } else {
                    InstallStatus::Downloading { progress }
                };
                if received >= total {
                    g.tile.sync = SyncBadge::Synced;
                }
            }
            if received >= total {
                s.downloads.remove(&game_id);
                let name = s
                    .games
                    .iter()
                    .find(|g| g.tile.id == game_id)
                    .map(|g| g.tile.name.clone())
                    .unwrap_or_default();
                drop(s);
                emit(AppEvent::InstallChanged { game_id });
                emit(AppEvent::Notice {
                    level: NoticeLevel::Success,
                    message: format!("{name} is ready to play"),
                });
                if play_when_ready {
                    simulate_session(game_id);
                }
                return;
            }
            s.downloads.insert(game_id, (received, total));
            drop(s);
            emit(AppEvent::DownloadProgress {
                game_id,
                received,
                total,
            });
        });
    }

    // ---------- App ----------

    pub fn status(&self) -> Result<AppStatus> {
        let s = self.lock()?;
        let (sync, sync_waiting, sync_conflicts) =
            crate::shell_backend::demo_status_sync(s.conflicts.len() as u32);
        Ok(AppStatus {
            paired: s.paired,
            server_url: s.paired.then(|| DEMO_SERVER.to_owned()),
            username: s.paired.then(|| "player1".to_owned()),
            server_version: Some("5.4.1".to_owned()),
            online: true,
            library_ready: true,
            demo_mode: true,
            sync,
            sync_waiting,
            sync_conflicts,
        })
    }

    // ---------- Pairing ----------

    pub fn pair_check_server(&self, url: &str) -> Result<ServerCheck> {
        Ok(ServerCheck {
            url: url.to_owned(),
            version: "5.4.1".into(),
            supported: true,
            save_sync_v2: false,
            message: None,
        })
    }

    pub fn pair_start(&self, url: &str) -> Result<PairingCode> {
        self.lock()?.polls = 0;
        let base = url.trim_end_matches('/');
        Ok(PairingCode {
            user_code: "RDCK-2026".into(),
            verification_url: format!("{base}/pair/device?user_code=RDCK2026"),
            expires_in_secs: 600,
            interval_secs: 2,
        })
    }

    pub fn pair_poll(&self) -> Result<PairState> {
        let mut s = self.lock()?;
        s.polls += 1;
        if s.polls >= 3 {
            s.paired = true;
            Ok(PairState::Approved {
                username: "player1".into(),
            })
        } else {
            Ok(PairState::Pending)
        }
    }

    pub fn pair_with_token(&self, _url: &str, _token: &str) -> Result<AppStatus> {
        self.lock()?.paired = true;
        self.status()
    }

    pub fn sign_out(&self) -> Result<()> {
        self.lock()?.paired = false;
        Ok(())
    }

    // ---------- Library ----------

    pub fn library_refresh(&self) -> Result<()> {
        emit(AppEvent::LibraryChanged);
        Ok(())
    }

    pub fn platforms(&self) -> Result<Vec<PlatformTile>> {
        let s = self.lock()?;
        Ok(PLATFORMS
            .iter()
            .map(|(id, slug, name, color)| {
                let games: Vec<_> = s
                    .games
                    .iter()
                    .filter(|g| g.tile.platform_id == *id)
                    .collect();
                PlatformTile {
                    id: *id,
                    slug: slug.to_string(),
                    name: name.to_string(),
                    game_count: games.len() as u32,
                    installed_count: games
                        .iter()
                        .filter(|g| matches!(g.tile.install, InstallStatus::Installed))
                        .count() as u32,
                    logo_path: None,
                    color: *color,
                }
            })
            .collect())
    }

    /// The games `q` lists, in its order.
    pub(crate) fn select(&self, q: &LibraryQuery) -> Result<Vec<DemoGame>> {
        let s = self.lock()?;
        let needle = q.search.as_ref().map(|t| t.to_lowercase());
        let mut items: Vec<DemoGame> = s
            .games
            .iter()
            .filter(|g| q.platform_id.is_none_or(|p| g.tile.platform_id == p))
            .filter(|g| !q.installed_only || matches!(g.tile.install, InstallStatus::Installed))
            .filter(|g| !q.favorites_only || g.tile.favorite)
            .filter(|g| q.played.is_none_or(|p| g.tile.last_played.is_some() == p))
            .filter(|g| {
                q.collection_id
                    .is_none_or(|c| crate::library_backend::demo_in_collection(c, &g.tile))
            })
            .filter(|g| {
                q.genre
                    .as_deref()
                    .filter(|genre| !genre.is_empty())
                    .is_none_or(|genre| g.genres.contains(&genre))
            })
            .filter(|g| {
                needle
                    .as_ref()
                    .is_none_or(|n| g.tile.name.to_lowercase().contains(n))
            })
            .cloned()
            .collect();
        let reverse = q.reverse;
        let ordered = |o: std::cmp::Ordering| if reverse { o.reverse() } else { o };
        match q.sort {
            LibrarySort::Name => items.sort_by(|a, b| ordered(a.tile.name.cmp(&b.tile.name))),
            // Never-played games stay last, by name, either way.
            LibrarySort::LastPlayed => {
                items.sort_by(|a, b| match (&a.tile.last_played, &b.tile.last_played) {
                    (Some(x), Some(y)) => ordered(y.cmp(x)),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => a.tile.name.cmp(&b.tile.name),
                })
            }
            LibrarySort::RecentlyAdded => {
                items.sort_by(|a, b| ordered(a.added_rank.cmp(&b.added_rank)))
            }
            LibrarySort::ReleaseDate => items.sort_by(|a, b| {
                ordered(a.year.cmp(&b.year)).then_with(|| a.tile.name.cmp(&b.tile.name))
            }),
        }
        Ok(items)
    }

    pub fn library_page(&self, q: &LibraryQuery, offset: u32, limit: u32) -> Result<LibraryPage> {
        let items = self.select(q)?;
        let total = items.len() as u32;
        let items = items
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .map(|g| g.tile)
            .collect();
        Ok(LibraryPage {
            total,
            offset,
            items,
        })
    }

    pub fn game_detail(&self, id: i64) -> Result<GameDetail> {
        let g = self.game(id)?;
        let installed = matches!(g.tile.install, InstallStatus::Installed);
        let saves = if installed {
            vec![SaveLineInfo {
                slot: "autosave".into(),
                emulator: "snes9x".into(),
                status: g.tile.sync,
                last_synced: Some("2026-11-29T21:04:00Z".into()),
                versions: vec![
                    SaveVersionInfo {
                        id: id * 10 + 2,
                        created_at: "2026-11-29T21:03:00Z".into(),
                        device: Some("AYN Thor".into()),
                        source: "session".into(),
                        size: 8192,
                        is_head: true,
                        pinned: false,
                        on_server: true,
                    },
                    SaveVersionInfo {
                        id: id * 10 + 1,
                        created_at: "2026-11-27T18:40:00Z".into(),
                        device: Some("Desktop PC".into()),
                        source: "download".into(),
                        size: 8192,
                        is_head: false,
                        pinned: false,
                        on_server: true,
                    },
                ],
            }]
        } else {
            vec![]
        };
        Ok(GameDetail {
            summary: Some(format!(
                "{} is a sample game in RommDeck's demo library. Real games show their description, genres and media from your RomM server here.",
                g.tile.name
            )),
            release_year: Some(g.year),
            genres: g.genres.iter().map(|g| (*g).to_owned()).collect(),
            companies: vec!["Demo Studio".into()],
            regions: vec!["USA".into()],
            size_bytes: g.size,
            file_count: if g.tile.platform_slug == "psx" { 4 } else { 1 },
            hero_path: None,
            screenshot_paths: vec![],
            playtime_minutes: if g.tile.last_played.is_some() { 135 } else { 0 },
            player: Some(PlayerChoice { player_id: format!("retroarch:{}", g.tile.platform_slug), name: "RetroArch".into(), installed: true }),
            saves,
            tile: g.tile,
        })
    }

    pub fn set_favorite(&self, id: i64, fav: bool) -> Result<()> {
        if let Some(g) = self.lock()?.games.iter_mut().find(|g| g.tile.id == id) {
            g.tile.favorite = fav;
        }
        emit(AppEvent::LibraryChanged);
        Ok(())
    }

    // ---------- Downloads ----------

    pub fn download_game(&self, id: i64, play_when_ready: bool) -> Result<()> {
        let size = self.game(id)?.size;
        {
            let mut s = self.lock()?;
            if s.downloads.contains_key(&id) {
                return Ok(());
            }
            s.downloads.insert(id, (0, size));
            if let Some(g) = s.games.iter_mut().find(|g| g.tile.id == id) {
                g.tile.install = InstallStatus::Downloading { progress: 0.0 };
            }
        }
        emit(AppEvent::InstallChanged { game_id: id });
        self.run_download(id, play_when_ready);
        Ok(())
    }

    pub fn downloads(&self) -> Result<Vec<DownloadItem>> {
        let s = self.lock()?;
        Ok(s.downloads
            .iter()
            .filter_map(|(id, (received, total))| {
                let g = s.games.iter().find(|g| g.tile.id == *id)?;
                let state = if matches!(g.tile.install, InstallStatus::Paused { .. }) {
                    "paused"
                } else {
                    "downloading"
                };
                Some(DownloadItem {
                    game: g.tile.clone(),
                    received: *received,
                    total: *total,
                    state: state.into(),
                    error: None,
                })
            })
            .collect())
    }

    fn set_install(&self, id: i64, f: impl FnOnce(&InstallStatus) -> InstallStatus) -> Result<()> {
        if let Some(g) = self.lock()?.games.iter_mut().find(|g| g.tile.id == id) {
            g.tile.install = f(&g.tile.install);
        }
        emit(AppEvent::InstallChanged { game_id: id });
        Ok(())
    }

    pub fn download_pause(&self, id: i64) -> Result<()> {
        self.set_install(id, |s| match s {
            InstallStatus::Downloading { progress } => InstallStatus::Paused {
                progress: *progress,
            },
            other => other.clone(),
        })
    }

    pub fn download_resume(&self, id: i64) -> Result<()> {
        self.set_install(id, |s| match s {
            InstallStatus::Paused { progress } => InstallStatus::Downloading {
                progress: *progress,
            },
            other => other.clone(),
        })
    }

    pub fn download_cancel(&self, id: i64) -> Result<()> {
        self.lock()?.downloads.remove(&id);
        self.set_install(id, |_| InstallStatus::NotInstalled)
    }

    pub fn uninstall_game(&self, id: i64) -> Result<()> {
        self.set_install(id, |_| InstallStatus::NotInstalled)
    }

    // ---------- Playing ----------

    pub fn play_game(&self, id: i64, options: &PlayOptions) -> Result<PlayOutcome> {
        let g = self.game(id)?;
        if !matches!(g.tile.install, InstallStatus::Installed) {
            return Ok(PlayOutcome::NeedsDownload);
        }
        if g.tile.name == CONFLICT_GAME && !options.skip_sync {
            let conflict = ConflictInfo {
                id: 1,
                game_id: id,
                game_name: g.tile.name.clone(),
                slot: "autosave".into(),
                local: ConflictSide {
                    device: Some("This device".into()),
                    time: Some("2026-11-29T20:10:00Z".into()),
                    playtime_minutes: Some(42),
                    screenshot_path: None,
                },
                server: ConflictSide {
                    device: Some("Desktop PC".into()),
                    time: Some("2026-11-29T22:45:00Z".into()),
                    playtime_minutes: Some(65),
                    screenshot_path: None,
                },
                context: "pre_launch".into(),
            };
            self.lock()?.conflicts = vec![conflict.clone()];
            return Ok(PlayOutcome::Conflict { conflict });
        }
        simulate_session(id);
        Ok(PlayOutcome::Launched)
    }

    pub fn resolve_conflict(
        &self,
        conflict_id: i64,
        choice: ConflictChoiceDto,
    ) -> Result<PlayOutcome> {
        let conflict = {
            let mut s = self.lock()?;
            let idx = s
                .conflicts
                .iter()
                .position(|c| c.id == conflict_id)
                .ok_or_else(|| anyhow!("no conflict {conflict_id}"))?;
            let c = s.conflicts.remove(idx);
            if let Some(g) = s.games.iter_mut().find(|g| g.tile.id == c.game_id) {
                if choice != ConflictChoiceDto::PlayWithoutSync {
                    g.tile.sync = SyncBadge::Synced;
                }
            }
            c
        };
        let message = match choice {
            ConflictChoiceDto::KeepMine => {
                "Kept this device's save; the other is in the save history"
            }
            ConflictChoiceDto::UseTheirs => {
                "Using the save from Desktop PC; yours is in the save history"
            }
            ConflictChoiceDto::KeepBoth => "Kept both: your save is now a separate playthrough",
            ConflictChoiceDto::PlayWithoutSync => "Playing without syncing",
        };
        emit(AppEvent::Notice {
            level: NoticeLevel::Info,
            message: message.into(),
        });
        emit(AppEvent::SyncChanged {
            game_id: Some(conflict.game_id),
        });
        simulate_session(conflict.game_id);
        Ok(PlayOutcome::Launched)
    }

    pub fn pending_conflicts(&self) -> Result<Vec<ConflictInfo>> {
        Ok(self.lock()?.conflicts.clone())
    }

    // ---------- Settings ----------

    fn emulators(&self) -> Vec<EmulatorInfo> {
        vec![
            EmulatorInfo {
                id: "retroarch".into(),
                name: "RetroArch".into(),
                installed: true,
                location: Some("com.retroarch.aarch64".into()),
                platforms: PLATFORMS.iter().map(|p| p.2.to_string()).collect(),
                issues: vec![],
            },
            EmulatorInfo {
                id: "duckstation".into(),
                name: "DuckStation".into(),
                installed: false,
                location: None,
                platforms: vec!["PlayStation".into()],
                issues: vec![],
            },
        ]
    }

    pub fn settings(&self) -> Result<SettingsModel> {
        Ok(SettingsModel {
            server_url: Some(DEMO_SERVER.into()),
            username: Some("player1".into()),
            device_name: Some("Demo device".into()),
            library_roots: vec![LibraryRootInfo {
                id: 1,
                path: "/storage/emulated/0/RommDeck/Library".into(),
                free_bytes: 96 << 30,
                used_by_games: 3 << 30,
            }],
            emulators: self.emulators(),
            states_mode: "all".into(),
        })
    }

    pub fn add_library_root(&self, _path: &str) -> Result<()> {
        Ok(())
    }

    pub fn set_emulator_location(&self, _id: &str, _loc: &str) -> Result<()> {
        Ok(())
    }

    pub fn rescan_emulators(&self) -> Result<Vec<EmulatorInfo>> {
        Ok(self.emulators())
    }

    // ---------- Diagnostics ----------

    /// A real export: the log files, and a summary that says demo mode.
    pub fn export_diagnostics(&self, dest_dir: &str) -> Result<String> {
        let mut facts = Facts::basic(true);
        facts.data_dir = Some(self.paths.data_dir.clone());
        let path = diagnostics::export_facts(
            &facts,
            &[DEMO_SERVER.to_owned()],
            &self.paths.logs_dir(),
            Path::new(dest_dir),
        )?;
        Ok(path.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    #[test]
    fn demo_mode_exports_its_log_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths {
            data_dir: dir.path().join("data"),
            default_library_dir: dir.path().join("library"),
        };
        std::fs::create_dir_all(paths.logs_dir()).unwrap();
        std::fs::write(
            paths.logs_dir().join("rommdeck.log"),
            "INFO rd_bridge: demo line from https://romm.example/api\n",
        )
        .unwrap();
        let demo = DemoBackend::new(paths);
        let out = dir.path().join("out");
        let path = demo.export_diagnostics(out.to_str().unwrap()).unwrap();
        assert!(path.starts_with(out.to_str().unwrap()), "{path}");
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut read = |name: &str| {
            let mut text = String::new();
            zip.by_name(name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            text
        };
        let summary = read("summary.txt");
        assert!(
            summary.contains("Mode: demo (built-in sample library, no server)"),
            "{summary}"
        );
        assert!(summary.contains("Paired: no"), "{summary}");
        assert_eq!(
            read("logs/rommdeck.log"),
            "INFO rd_bridge: demo line from https://<server>/api\n"
        );
    }

    /// The only test that touches the process-wide input hub in this crate.
    #[test]
    fn controller_is_suspended_until_the_last_simulated_session_ends() {
        // (session started?, hub suspended afterwards)
        let table = [
            (true, true),
            (true, true),
            (false, true),
            (false, false),
            // An extra end never goes negative.
            (false, false),
            (true, true),
            (false, false),
        ];
        assert!(!rd_input::is_suspended());
        for (i, (started, suspended)) in table.into_iter().enumerate() {
            session_running(started);
            assert_eq!(rd_input::is_suspended(), suspended, "step {i}");
        }
    }
}
