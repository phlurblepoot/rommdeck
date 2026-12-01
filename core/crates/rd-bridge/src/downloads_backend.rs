//! The Downloads page for both backends (`api::downloads`), and the demo's
//! download queue.
//!
//! The core backend maps `rd_core`'s queue and storage read models to DTOs.
//! The demo runs a small queue of its own with the core's rules: two
//! downloads at a time, the waiting games in one order that the user can
//! change (`rd_core::download_order`), paused games keeping their place,
//! failed ones last, and the space orders of `rd_core::storage`. Its sample
//! library has two folders (internal storage and an SD card).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use anyhow::Result;
use chrono::{SecondsFormat, Utc};
use rd_core::download_order;
use rd_core::storage::{self, SpaceKey};
use rd_model::GameId;

use crate::api::app::emit;
use crate::api::downloads::*;
use crate::api::types::*;
use crate::backend::Backend;
use crate::core_backend::game_tile;
use crate::demo::{DemoBackend, DemoGame, DemoState};

// ---------- Both backends ----------

pub async fn download_move(b: &Backend, game: i64, to: usize) -> Result<Vec<DownloadItem>> {
    match b {
        Backend::Demo(d) => {
            d.download_move(game, to)?;
            d.downloads()
        }
        Backend::Core(c) => {
            c.core().move_download(GameId(game), to)?;
            c.downloads().await
        }
    }
}

fn installed_dto(g: storage::InstalledGameView) -> InstalledGame {
    InstalledGame {
        game: game_tile(g.tile),
        root_id: g.root_id,
        size_bytes: g.size_bytes,
        installed_at: g.installed_at,
        last_played: g.last_played,
    }
}

pub async fn storage_overview(b: &Backend) -> Result<StorageOverview> {
    match b {
        Backend::Demo(d) => d.storage_overview(),
        Backend::Core(c) => {
            let view = c.core().storage()?;
            Ok(StorageOverview {
                roots: view
                    .roots
                    .into_iter()
                    .map(|r| StorageRoot {
                        volume: storage::root_volume(&r.root.path).map(volume),
                        root: LibraryRootInfo {
                            id: r.root.id,
                            path: r.root.path,
                            free_bytes: r.root.free_bytes,
                            used_by_games: r.root.used_by_games,
                        },
                        games: r.games.into_iter().map(installed_dto).collect(),
                    })
                    .collect(),
                elsewhere: view.elsewhere.into_iter().map(installed_dto).collect(),
            })
        }
    }
}

pub async fn free_up_candidates(b: &Backend) -> Result<Vec<InstalledGame>> {
    match b {
        Backend::Demo(d) => d.free_up_candidates(),
        Backend::Core(c) => Ok(c
            .core()
            .free_up_candidates()?
            .into_iter()
            .map(installed_dto)
            .collect()),
    }
}

pub async fn uninstall_games(b: &Backend, ids: &[i64]) -> Result<UninstallReport> {
    match b {
        Backend::Demo(d) => d.uninstall_games(ids),
        Backend::Core(c) => {
            let core = c.core();
            let games: Vec<GameId> = ids.iter().map(|&id| GameId(id)).collect();
            let report = core.uninstall_games(&games)?;
            Ok(UninstallReport {
                removed: report.removed.iter().map(|g| g.0).collect(),
                freed_bytes: report.freed_bytes,
                failed: report
                    .failed
                    .into_iter()
                    .map(|(game, message)| UninstallFailure {
                        game_id: game.0,
                        game_name: core
                            .game(game)
                            .ok()
                            .flatten()
                            .map(|t| t.game.name)
                            .unwrap_or_else(|| format!("Game {}", game.0)),
                        message,
                    })
                    .collect(),
            })
        }
    }
}

// ---------- The demo's queue ----------

/// How often the demo's downloads advance.
const TICK: Duration = Duration::from_millis(250);
/// The demo's pretend link: bytes per second for each running download.
const DEMO_SPEED: f64 = 3.2 * 1024.0 * 1024.0;
/// Downloads at once, as in the core.
const DEMO_CONCURRENT: usize = 2;

const KIB: u64 = 1024;
const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;

/// A demo game's size, typical of its platform (game `index` in the list).
pub(crate) fn demo_size(slug: &str, index: usize) -> u64 {
    let i = index as u64;
    match slug {
        "nes" => 128 * KIB * (1 + i % 4),
        "snes" => MIB * (1 + i % 4),
        "gb" => 256 * KIB * (1 + i % 4),
        "gba" => 4 * MIB * (1 + (i * 3) % 8),
        "n64" => 8 * MIB * (1 + (i * 5) % 8),
        "nds" => 32 * MIB * (1 + (i * 3) % 8),
        "genesis" => 512 * KIB * (1 + (i * 5) % 8),
        "psx" => 300 * MIB + 50 * MIB * (i % 9),
        _ => 4 * MIB,
    }
}

/// When a sample game that starts installed was installed.
fn seeded_install_date(index: usize) -> String {
    format!(
        "2026-{:02}-{:02}T18:30:00Z",
        1 + (index * 7) % 10,
        1 + (index * 11) % 28
    )
}

/// The demo's library folders: (id, path, capacity, space other files use).
/// The first is the folder Settings shows.
const DEMO_ROOTS: [(i64, &str, u64, u64); 2] = [
    (
        1,
        "/storage/emulated/0/RommDeck/Library",
        128 * GIB,
        97 * GIB,
    ),
    (2, "/storage/1234-ABCD/RommDeck", 256 * GIB, 211 * GIB),
];

/// Disc-based and large cartridge games live on the SD card.
fn demo_root_for(slug: &str) -> i64 {
    match slug {
        "psx" | "nds" | "n64" => 2,
        _ => 1,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DemoDl {
    Running,
    Queued,
    Paused,
    Failed,
}

#[derive(Debug, Clone)]
pub(crate) struct DemoDownload {
    pub(crate) game_id: i64,
    pub(crate) received: u64,
    pub(crate) total: u64,
    pub(crate) state: DemoDl,
    pub(crate) play_when_ready: bool,
    pub(crate) error: Option<DownloadFailure>,
    pub(crate) bytes_per_sec: Option<u64>,
}

impl DemoDownload {
    fn new(game_id: i64, total: u64, state: DemoDl) -> Self {
        Self {
            game_id,
            received: 0,
            total,
            state,
            play_when_ready: false,
            error: None,
            bytes_per_sec: None,
        }
    }

    fn progress(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.received as f64 / self.total as f64) as f32
        }
    }

    fn waiting(&self) -> bool {
        matches!(self.state, DemoDl::Queued | DemoDl::Paused)
    }

    fn install_status(&self) -> InstallStatus {
        match self.state {
            DemoDl::Running => InstallStatus::Downloading {
                progress: self.progress(),
            },
            DemoDl::Queued => InstallStatus::Queued,
            DemoDl::Paused => InstallStatus::Paused {
                progress: self.progress(),
            },
            DemoDl::Failed => InstallStatus::Failed {
                failure: self.error.clone().unwrap_or(DownloadFailure::Other {
                    detail: String::new(),
                }),
            },
        }
    }
}

/// What one step of the demo queue did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DemoStep {
    Progress {
        game_id: i64,
        received: u64,
        total: u64,
        bytes_per_sec: Option<u64>,
    },
    Started(i64),
    Finished {
        game_id: i64,
        play_when_ready: bool,
    },
}

/// The demo's queue, and when its games were installed.
#[derive(Debug, Default)]
pub(crate) struct DemoDownloads {
    /// Running games keep their place; the waiting ones are in their order.
    pub(crate) items: Vec<DemoDownload>,
    /// When each installed game was installed (ISO-8601).
    pub(crate) installed_at: HashMap<i64, String>,
    clock_ms: u64,
}

impl DemoDownloads {
    /// The sample queue the demo starts with, and the install dates of the
    /// games that start installed. `downloading` starts a third done.
    pub(crate) fn seed(games: &mut [DemoGame], downloading: &str) -> Self {
        let mut q = Self::default();
        for (i, g) in games.iter().enumerate() {
            if matches!(g.tile.install, InstallStatus::Installed) {
                q.installed_at.insert(g.tile.id, seeded_install_date(i));
            }
        }
        let find = |name: &str| games.iter().find(|g| g.tile.name == name);
        let mut add = |name: &str, state: DemoDl, done: f64, error: Option<DownloadFailure>| {
            if let Some(g) = find(name) {
                let mut d = DemoDownload::new(g.tile.id, g.size, state);
                d.received = (g.size as f64 * done) as u64;
                d.error = error;
                q.items.push(d);
            }
        };
        add(downloading, DemoDl::Running, 0.35, None);
        add("Midnight Metro", DemoDl::Running, 0.12, None);
        add("Folded Worlds", DemoDl::Queued, 0.0, None);
        add("Twin Discs", DemoDl::Paused, 0.48, None);
        add("Summit Rally 64", DemoDl::Queued, 0.0, None);
        add("Coral Kingdom", DemoDl::Queued, 0.0, None);
        add(
            "Polygon Pilots",
            DemoDl::Failed,
            0.07,
            Some(DownloadFailure::Interrupted {
                detail: "the server stopped answering".into(),
            }),
        );
        q.apply(games);
        q
    }

    fn get(&self, game: i64) -> Option<&DemoDownload> {
        self.items.iter().find(|d| d.game_id == game)
    }

    fn get_mut(&mut self, game: i64) -> Option<&mut DemoDownload> {
        self.items.iter_mut().find(|d| d.game_id == game)
    }

    pub(crate) fn contains(&self, game: i64) -> bool {
        self.get(game).is_some()
    }

    /// The queue as the UI lists it: running games, then the waiting ones
    /// in their order, then failed ones.
    pub(crate) fn listed(&self) -> Vec<&DemoDownload> {
        let rank = |d: &DemoDownload| match d.state {
            DemoDl::Running => 0,
            DemoDl::Queued | DemoDl::Paused => 1,
            DemoDl::Failed => 2,
        };
        let mut out: Vec<&DemoDownload> = self.items.iter().collect();
        out.sort_by_key(|d| rank(d));
        out
    }

    pub(crate) fn waiting_order(&self) -> Vec<i64> {
        self.items
            .iter()
            .filter(|d| d.waiting())
            .map(|d| d.game_id)
            .collect()
    }

    /// Queue a game at the end, or at the front of the waiting games for
    /// "Download and play". False when it is queued already.
    pub(crate) fn enqueue(&mut self, game: i64, total: u64, play_when_ready: bool) -> bool {
        if let Some(d) = self.get_mut(game) {
            if play_when_ready {
                d.play_when_ready = true;
                if d.state == DemoDl::Paused {
                    d.state = DemoDl::Queued;
                }
            }
            return false;
        }
        let mut d = DemoDownload::new(game, total, DemoDl::Queued);
        d.play_when_ready = play_when_ready;
        if play_when_ready {
            let at = self
                .items
                .iter()
                .position(DemoDownload::waiting)
                .unwrap_or(self.items.len());
            self.items.insert(at, d);
        } else {
            self.items.push(d);
        }
        true
    }

    /// Move a waiting game to position `to` among the waiting ones.
    pub(crate) fn move_waiting(&mut self, game: i64, to: usize) -> bool {
        let Some(order) = download_order::moved(&self.waiting_order(), game, to) else {
            return false;
        };
        let mut waiting: HashMap<i64, DemoDownload> = HashMap::new();
        let mut rest = Vec::new();
        for d in self.items.drain(..) {
            if d.waiting() {
                waiting.insert(d.game_id, d);
            } else {
                rest.push(d);
            }
        }
        let (running, failed): (Vec<_>, Vec<_>) =
            rest.into_iter().partition(|d| d.state == DemoDl::Running);
        self.items = running;
        self.items
            .extend(order.iter().filter_map(|g| waiting.remove(g)));
        self.items.extend(failed);
        true
    }

    pub(crate) fn pause(&mut self, game: i64) -> bool {
        match self.get_mut(game) {
            Some(d) if matches!(d.state, DemoDl::Running | DemoDl::Queued) => {
                d.state = DemoDl::Paused;
                d.bytes_per_sec = None;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn resume(&mut self, game: i64) -> bool {
        match self.get_mut(game) {
            Some(d) if matches!(d.state, DemoDl::Paused | DemoDl::Failed) => {
                d.state = DemoDl::Queued;
                d.error = None;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn cancel(&mut self, game: i64) -> bool {
        let before = self.items.len();
        self.items.retain(|d| d.game_id != game);
        self.items.len() != before
    }

    /// One step of `dt_ms`: free slots take the first queued games, and
    /// running downloads advance at the demo's speed (which wavers a little).
    pub(crate) fn advance(&mut self, dt_ms: u64) -> Vec<DemoStep> {
        self.clock_ms += dt_ms;
        let mut steps = Vec::new();
        let mut running = self
            .items
            .iter()
            .filter(|d| d.state == DemoDl::Running)
            .count();
        for d in &mut self.items {
            if running >= DEMO_CONCURRENT {
                break;
            }
            if d.state == DemoDl::Queued {
                d.state = DemoDl::Running;
                running += 1;
                steps.push(DemoStep::Started(d.game_id));
            }
        }
        let t = self.clock_ms as f64 / 1000.0;
        let mut finished = Vec::new();
        for d in self.items.iter_mut().filter(|d| d.state == DemoDl::Running) {
            let waver = 1.0 + 0.12 * (t * 0.9 + d.game_id as f64).sin();
            let speed = DEMO_SPEED * waver;
            let step = (speed * dt_ms as f64 / 1000.0) as u64;
            d.received = (d.received + step.max(1)).min(d.total);
            d.bytes_per_sec = Some(speed as u64);
            if d.received >= d.total {
                finished.push((d.game_id, d.play_when_ready));
            } else {
                steps.push(DemoStep::Progress {
                    game_id: d.game_id,
                    received: d.received,
                    total: d.total,
                    bytes_per_sec: d.bytes_per_sec,
                });
            }
        }
        for (game_id, play_when_ready) in finished {
            self.items.retain(|d| d.game_id != game_id);
            self.installed_at.insert(
                game_id,
                Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
            );
            steps.push(DemoStep::Finished {
                game_id,
                play_when_ready,
            });
        }
        steps
    }

    /// Show each queued game's state on its tile.
    pub(crate) fn apply(&self, games: &mut [DemoGame]) {
        for d in &self.items {
            if let Some(g) = games.iter_mut().find(|g| g.tile.id == d.game_id) {
                g.tile.install = d.install_status();
            }
        }
    }

    pub(crate) fn item(&self, d: &DemoDownload, g: &DemoGame) -> DownloadItem {
        let state = match d.state {
            DemoDl::Running => DownloadState::Downloading,
            DemoDl::Queued => DownloadState::Queued,
            DemoDl::Paused => DownloadState::Paused,
            DemoDl::Failed => DownloadState::Failed,
        };
        let rate = d.bytes_per_sec.filter(|_| d.state == DemoDl::Running);
        let mut tile = g.tile.clone();
        tile.install = d.install_status();
        DownloadItem {
            game: tile,
            received: d.received,
            total: d.total,
            state,
            error: d.error.clone(),
            bytes_per_sec: rate,
            eta_secs: download_order::eta_secs(d.total.saturating_sub(d.received), rate),
        }
    }
}

/// Runs the demo's queue for as long as the demo backend lives.
pub(crate) fn start_demo_queue(state: &Arc<Mutex<DemoState>>) {
    let weak = Arc::downgrade(state);
    thread::spawn(move || loop {
        thread::sleep(TICK);
        let Some(state) = weak.upgrade() else { return };
        let mut events = Vec::new();
        let mut sessions = Vec::new();
        {
            let Ok(mut s) = state.lock() else { return };
            if s.downloads.items.is_empty() {
                continue;
            }
            let steps = s.downloads.advance(TICK.as_millis() as u64);
            let s = &mut *s;
            s.downloads.apply(&mut s.games);
            for step in steps {
                match step {
                    DemoStep::Progress {
                        game_id,
                        received,
                        total,
                        bytes_per_sec,
                    } => events.push(AppEvent::DownloadProgress {
                        game_id,
                        received,
                        total,
                        bytes_per_sec,
                        eta_secs: download_order::eta_secs(
                            total.saturating_sub(received),
                            bytes_per_sec,
                        ),
                    }),
                    DemoStep::Started(game_id) => {
                        events.push(AppEvent::InstallChanged { game_id });
                    }
                    DemoStep::Finished {
                        game_id,
                        play_when_ready,
                    } => {
                        let Some(g) = s.games.iter_mut().find(|g| g.tile.id == game_id) else {
                            continue;
                        };
                        g.tile.install = InstallStatus::Installed;
                        g.tile.sync = SyncBadge::Synced;
                        events.push(AppEvent::InstallChanged { game_id });
                        events.push(AppEvent::DownloadFinished {
                            game_id,
                            game_name: g.tile.name.clone(),
                        });
                        if play_when_ready {
                            sessions.push(game_id);
                        }
                    }
                }
            }
        }
        drop(state);
        for e in events {
            emit(e);
        }
        for game in sessions {
            crate::demo::simulate_session(game);
        }
    });
}

// ---------- The demo's storage ----------

fn key(g: &InstalledGame) -> SpaceKey<'_> {
    SpaceKey {
        id: g.game.id,
        name: &g.game.name,
        size_bytes: g.size_bytes,
        installed_at: g.installed_at.as_deref(),
        last_played: g.last_played.as_deref(),
    }
}

fn by_size(a: &InstalledGame, b: &InstalledGame) -> Ordering {
    storage::by_size(key(a), key(b))
}

impl DemoBackend {
    fn installed(&self) -> Result<Vec<InstalledGame>> {
        let s = self.lock()?;
        Ok(s.games
            .iter()
            .filter(|g| {
                matches!(
                    g.tile.install,
                    InstallStatus::Installed | InstallStatus::Orphaned
                )
            })
            .map(|g| InstalledGame {
                root_id: Some(demo_root_for(&g.tile.platform_slug)),
                size_bytes: g.size,
                installed_at: s.downloads.installed_at.get(&g.tile.id).cloned(),
                last_played: g.tile.last_played.clone(),
                game: g.tile.clone(),
            })
            .collect())
    }

    pub(crate) fn download_move(&self, game: i64, to: usize) -> Result<()> {
        let moved = self.lock()?.downloads.move_waiting(game, to);
        if !moved {
            anyhow::bail!("only a waiting download can be moved");
        }
        emit(AppEvent::InstallChanged { game_id: game });
        Ok(())
    }

    pub(crate) fn storage_overview(&self) -> Result<StorageOverview> {
        let games = self.installed()?;
        Ok(StorageOverview {
            roots: DEMO_ROOTS
                .iter()
                .map(|&(id, path, capacity, other)| {
                    let mut mine: Vec<InstalledGame> = games
                        .iter()
                        .filter(|g| g.root_id == Some(id))
                        .cloned()
                        .collect();
                    mine.sort_by(by_size);
                    let used: u64 = mine.iter().map(|g| g.size_bytes).sum();
                    StorageRoot {
                        volume: storage::root_volume(path).map(volume),
                        root: LibraryRootInfo {
                            id,
                            path: path.into(),
                            free_bytes: capacity.saturating_sub(other + used),
                            used_by_games: used,
                        },
                        games: mine,
                    }
                })
                .collect(),
            elsewhere: Vec::new(),
        })
    }

    pub(crate) fn free_up_candidates(&self) -> Result<Vec<InstalledGame>> {
        let mut games = self.installed()?;
        games.sort_by(|a, b| storage::free_up_order(key(a), key(b)));
        Ok(games)
    }

    pub(crate) fn uninstall_games(&self, ids: &[i64]) -> Result<UninstallReport> {
        let mut removed = Vec::new();
        let mut freed = 0;
        {
            let mut s = self.lock()?;
            for &id in ids {
                let Some(g) = s.games.iter_mut().find(|g| g.tile.id == id) else {
                    continue;
                };
                if matches!(
                    g.tile.install,
                    InstallStatus::Installed | InstallStatus::Orphaned
                ) {
                    g.tile.install = InstallStatus::NotInstalled;
                    freed += g.size;
                    removed.push(id);
                }
            }
            for id in &removed {
                s.downloads.installed_at.remove(id);
            }
        }
        for &id in &removed {
            emit(AppEvent::InstallChanged { game_id: id });
        }
        emit(AppEvent::LibraryChanged);
        Ok(UninstallReport {
            removed,
            freed_bytes: freed,
            failed: Vec::new(),
        })
    }
}

fn volume(v: storage::Volume) -> StorageVolume {
    match v {
        storage::Volume::Internal => StorageVolume::Internal,
        storage::Volume::SdCard => StorageVolume::SdCard,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(items: &[(i64, DemoDl)]) -> DemoDownloads {
        DemoDownloads {
            items: items
                .iter()
                .map(|&(id, state)| DemoDownload::new(id, 10 * MIB, state))
                .collect(),
            ..DemoDownloads::default()
        }
    }

    fn listed(q: &DemoDownloads) -> Vec<(i64, DemoDl)> {
        q.listed().iter().map(|d| (d.game_id, d.state)).collect()
    }

    #[test]
    fn the_demo_queue_follows_the_core_s_rules() {
        use DemoDl::*;
        let mut q = queue(&[
            (1, Failed),
            (2, Queued),
            (3, Paused),
            (4, Queued),
            (5, Queued),
        ]);
        assert_eq!(
            listed(&q),
            vec![
                (2, Queued),
                (3, Paused),
                (4, Queued),
                (5, Queued),
                (1, Failed)
            ]
        );

        // Two at a time, the first queued ones; the paused one is skipped.
        let steps = q.advance(250);
        assert!(steps.contains(&DemoStep::Started(2)));
        assert!(steps.contains(&DemoStep::Started(4)));
        assert_eq!(
            listed(&q),
            vec![
                (2, Running),
                (4, Running),
                (3, Paused),
                (5, Queued),
                (1, Failed)
            ]
        );

        // Reorder the waiting games; running and failed ones do not move.
        assert!(q.move_waiting(5, 0));
        assert_eq!(q.waiting_order(), vec![5, 3]);
        assert!(!q.move_waiting(2, 1));
        assert!(!q.move_waiting(1, 0));
        assert_eq!(
            listed(&q),
            vec![
                (2, Running),
                (4, Running),
                (5, Queued),
                (3, Paused),
                (1, Failed)
            ]
        );

        // "Download and play" goes to the front of the waiting games.
        assert!(q.enqueue(6, MIB, true));
        assert!(!q.enqueue(6, MIB, false));
        assert_eq!(q.waiting_order(), vec![6, 5, 3]);

        // Pausing a running game frees its slot for the next one.
        assert!(q.pause(2));
        let steps = q.advance(250);
        assert!(steps.contains(&DemoStep::Started(6)));
        assert!(q.resume(1));
        assert!(q.cancel(3));
        assert_eq!(q.waiting_order(), vec![2, 5, 1]);
    }

    #[test]
    fn demo_downloads_finish_and_report_speed() {
        let mut q = queue(&[(1, DemoDl::Queued)]);
        q.items[0].total = 2 * MIB;
        q.items[0].play_when_ready = true;
        let mut finished = None;
        for _ in 0..40 {
            for step in q.advance(250) {
                match step {
                    DemoStep::Progress { bytes_per_sec, .. } => {
                        let rate = bytes_per_sec.unwrap();
                        assert!(rate > 2 * MIB && rate < 4 * MIB, "{rate}");
                    }
                    DemoStep::Finished {
                        game_id,
                        play_when_ready,
                    } => finished = Some((game_id, play_when_ready)),
                    DemoStep::Started(_) => {}
                }
            }
        }
        assert_eq!(finished, Some((1, true)));
        assert!(q.items.is_empty());
        assert!(q.installed_at.contains_key(&1));
    }

    #[test]
    fn demo_sizes_are_typical_of_each_platform() {
        // (platform, smallest, largest)
        let table = [
            ("nes", 128 * KIB, 512 * KIB),
            ("gba", 4 * MIB, 32 * MIB),
            ("psx", 300 * MIB, 700 * MIB),
        ];
        for (slug, lo, hi) in table {
            for i in 0..40 {
                let size = demo_size(slug, i);
                assert!(size >= lo && size <= hi, "{slug} {i}: {size}");
            }
        }
    }
}
