//! The game page for both backends (`api::game`): the core's views mapped
//! to DTOs, and the demo's own sample history, sessions and facts. The demo
//! uses the same pure rules as the core where there are any (the weekly
//! buckets and the export file name).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, SecondsFormat, TimeZone, Utc};
use rd_core::game_page::{
    self as gp, export_file_name, unique_file_name, weekly_minutes, KeepReason, RestoreBlock,
    RestoreDecision, RestoreResult, Retention,
};
use rd_model::{GameId, SaveSource, SaveVersionId};

use crate::api::app::emit;
use crate::api::game::*;
use crate::api::types::*;
use crate::backend::Backend;
use crate::core_backend::conflict_info;
use crate::demo::DemoBackend;

fn time(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn sync_badge(b: rd_core::SyncBadge) -> SyncBadge {
    match b {
        rd_core::SyncBadge::None => SyncBadge::None,
        rd_core::SyncBadge::Synced => SyncBadge::Synced,
        rd_core::SyncBadge::Pending => SyncBadge::Pending,
        rd_core::SyncBadge::Conflict => SyncBadge::Conflict,
        rd_core::SyncBadge::Offline => SyncBadge::Offline,
    }
}

// ---------- Mapping the core's views ----------

fn origin(s: SaveSource) -> SaveOrigin {
    match s {
        SaveSource::Session => SaveOrigin::PlayedHere,
        SaveSource::Download => SaveOrigin::Downloaded,
        SaveSource::Adopted => SaveOrigin::FoundOnDisk,
        SaveSource::Restore => SaveOrigin::Restored,
        SaveSource::Import => SaveOrigin::Imported,
    }
}

fn keep(r: Retention) -> SaveKeep {
    match r {
        Retention::Kept(KeepReason::Head) => SaveKeep::Current,
        Retention::Kept(KeepReason::Pinned) => SaveKeep::Pinned,
        Retention::Kept(KeepReason::Unsynced) => SaveKeep::Unsynced,
        Retention::Kept(KeepReason::Conflict) => SaveKeep::Conflict,
        Retention::Kept(KeepReason::Recent) => SaveKeep::Recent,
        Retention::Prunable => SaveKeep::MayBeRemoved,
    }
}

fn block(b: RestoreBlock) -> SaveRestoreCheck {
    match b {
        RestoreBlock::Running => SaveRestoreCheck::Running,
        RestoreBlock::Unsupported => SaveRestoreCheck::NoSaveFolder,
        RestoreBlock::Unreadable(reason) => SaveRestoreCheck::Unreadable { reason },
        RestoreBlock::OtherLineage { version, current } => SaveRestoreCheck::OtherEmulator {
            version_emulator: version.emulator,
            current_emulator: current.emulator,
        },
        RestoreBlock::ConflictOpen => SaveRestoreCheck::ConflictOpen,
    }
}

pub(crate) fn restore_check(d: RestoreDecision) -> SaveRestoreCheck {
    match d {
        RestoreDecision::AlreadyCurrent => SaveRestoreCheck::AlreadyCurrent,
        RestoreDecision::Restore { other_slot, .. } => SaveRestoreCheck::Available { other_slot },
        RestoreDecision::Blocked(b) => block(b),
    }
}

fn facts_dto(f: gp::GameFactsView) -> GameFacts {
    GameFacts {
        developers: f.developers,
        publishers: f.publishers,
        companies: f.companies,
        genres: f.genres,
        franchises: f.franchises,
        release_date: f.release_date.map(|d| d.format("%Y-%m-%d").to_string()),
        regions: f.regions,
        languages: f.languages,
        player_count: f.player_count,
        rating: f.rating,
        file_name: f.file_name,
        size_bytes: f.size_bytes,
        file_count: f.file_count,
        youtube_video_id: f.youtube_video_id,
        playtime_here_minutes: f.playtime_here_minutes,
        playtime_total_minutes: f.playtime_total_minutes,
        siblings: f
            .siblings
            .into_iter()
            .map(|s| GameSibling {
                id: s.id.0,
                name: s.name,
            })
            .collect(),
    }
}

fn history_dto(h: gp::SaveHistoryView) -> SaveHistory {
    SaveHistory {
        slots: h
            .slots
            .into_iter()
            .map(|s| SaveSlot {
                slot: s.slot,
                emulator: s.emulator,
                ext: s.ext,
                current: s.current,
                status: sync_badge(s.status),
                last_synced: s.last_synced.map(time),
                versions: s
                    .versions
                    .into_iter()
                    .map(|v| SaveEntry {
                        id: v.id.0,
                        created_at: time(v.created_at),
                        device: v.device,
                        this_device: v.this_device,
                        origin: origin(v.source),
                        size: v.size,
                        is_head: v.is_head,
                        pinned: v.pinned,
                        on_server: v.on_server,
                        waiting: v.waiting,
                        play_minutes: v.play_minutes,
                        keep: keep(v.retention),
                        restore: restore_check(v.restore),
                    })
                    .collect(),
            })
            .collect(),
        conflicts: h.conflicts.into_iter().map(conflict_info).collect(),
        retention: h.retention,
        folder: match h.location_problem {
            None => SaveFolderState::Ok,
            Some(RestoreBlock::Unreadable(reason)) => SaveFolderState::Unreadable { reason },
            Some(_) => SaveFolderState::NoSaveSupport,
        },
    }
}

fn restore_dto(r: RestoreResult) -> RestoreSaveResult {
    match r {
        RestoreResult::AlreadyCurrent => RestoreSaveResult::AlreadyCurrent,
        RestoreResult::Blocked(b) => RestoreSaveResult::NotRestored { why: block(b) },
        RestoreResult::Synced => RestoreSaveResult::Synced,
        RestoreResult::Waiting => RestoreSaveResult::Waiting,
        RestoreResult::Conflict(c) => RestoreSaveResult::Conflict {
            conflict: conflict_info(*c),
        },
    }
}

fn activity_dto(a: gp::ActivityView) -> GameActivity {
    GameActivity {
        sessions: a
            .sessions
            .into_iter()
            .map(|s| PlaySessionInfo {
                id: s.id,
                started_at: time(s.started_at),
                ended_at: time(s.ended_at),
                minutes: (s.duration_ms / 60_000) as u32,
                player: s.player_name,
                uploaded: s.uploaded,
            })
            .collect(),
        session_count: a.session_count,
        minutes_here: a.minutes_here,
        minutes_all_devices: a.minutes_all_devices,
        weeks: a
            .weeks
            .into_iter()
            .map(|w| WeekPlaytime {
                week_start: w.start.format("%Y-%m-%d").to_string(),
                minutes: w.minutes,
            })
            .collect(),
        first_played: a.first_played.map(time),
        last_played: a.last_played.map(time),
        longest_minutes: (a.longest_ms / 60_000) as u32,
    }
}

// ---------- Dispatch ----------

pub fn facts(b: &Backend, id: i64) -> Result<GameFacts> {
    match b {
        Backend::Core(c) => Ok(facts_dto(c.core().game_facts(GameId(id))?)),
        Backend::Demo(d) => d.game_page().facts(d, id),
    }
}

pub fn save_history(b: &Backend, id: i64) -> Result<SaveHistory> {
    match b {
        Backend::Core(c) => Ok(history_dto(c.core().save_history(GameId(id))?)),
        Backend::Demo(d) => d.game_page().history(d, id),
    }
}

pub async fn restore(b: &Backend, version: i64) -> Result<RestoreSaveResult> {
    match b {
        Backend::Core(c) => Ok(restore_dto(
            c.core().restore_save(SaveVersionId(version)).await?,
        )),
        Backend::Demo(d) => d.game_page().restore(d, version),
    }
}

pub async fn pin(b: &Backend, version: i64, pinned: bool) -> Result<PinSaveResult> {
    match b {
        Backend::Core(c) => {
            let o = c.core().pin_save(SaveVersionId(version), pinned).await?;
            Ok(PinSaveResult {
                changed: o.changed,
                server_pinned: o.server,
            })
        }
        Backend::Demo(d) => d.game_page().pin(version, pinned),
    }
}

pub async fn export(b: &Backend, version: i64, dest_dir: &str) -> Result<String> {
    if dest_dir.trim().is_empty() {
        return Err(anyhow!("no folder to export to"));
    }
    match b {
        Backend::Core(c) => {
            let p = c
                .core()
                .export_save(SaveVersionId(version), PathBuf::from(dest_dir))
                .await?;
            Ok(p.to_string_lossy().into_owned())
        }
        Backend::Demo(d) => d.game_page().export(d, version, Path::new(dest_dir)),
    }
}

pub fn activity(b: &Backend, id: i64, utc_offset_minutes: i32, weeks: u32) -> Result<GameActivity> {
    match b {
        Backend::Core(c) => Ok(activity_dto(c.core().game_activity(
            GameId(id),
            utc_offset_minutes,
            weeks,
        )?)),
        Backend::Demo(d) => {
            Ok(d.game_page()
                .activity(d, id, Utc::now(), utc_offset_minutes, weeks))
        }
    }
}

// ---------- The demo ----------

/// One version of the demo's pretend vault.
#[derive(Debug, Clone)]
struct DemoVersion {
    id: i64,
    slot: String,
    created_at: DateTime<Utc>,
    device: Option<String>,
    this_device: bool,
    origin: SaveOrigin,
    size: u64,
    is_head: bool,
    pinned: bool,
    on_server: bool,
    play_minutes: Option<u32>,
}

/// The game page's demo data: a save history per installed game, made the
/// first time it is asked for and changed by restore and pin.
#[derive(Default)]
pub struct DemoGamePage {
    saves: Mutex<HashMap<i64, Vec<DemoVersion>>>,
}

const DEMO_DEVICE: &str = "Demo device";
const OTHER_DEVICE: &str = "Desktop PC";
const DEMO_RETENTION: u32 = 10;

/// The "Keep both" playthrough a demo game's history shows.
fn other_slot() -> String {
    format!("From {OTHER_DEVICE}, 2026-11-26 19:12")
}

fn at(day: u32, hour: u32, minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, day, hour, minute, 0)
        .single()
        .expect("a valid demo date")
}

/// The libretro core the demo pretends each platform plays in.
fn demo_core(platform: &str) -> &'static str {
    match platform {
        "nes" => "fceumm",
        "snes" => "snes9x",
        "gb" => "gambatte",
        "gba" => "mgba",
        "n64" => "mupen64plus_next",
        "nds" => "melonds",
        "genesis" => "genesis_plus_gx",
        _ => "swanstation",
    }
}

fn demo_ext(platform: &str) -> &'static str {
    match platform {
        "nes" => "nes",
        "snes" => "sfc",
        "gb" => "gb",
        "gba" => "gba",
        "n64" => "z64",
        "nds" => "nds",
        "genesis" => "md",
        _ => "chd",
    }
}

/// A small deterministic generator, so a demo game always shows the same
/// history and sessions.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, below: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % below.max(1)
    }
}

fn seed_history(game: i64) -> Vec<DemoVersion> {
    let base = game * 100;
    let size = 8192 * (1 + (game as u64 % 4));
    let v = |n: i64, slot: String, created_at, device: Option<&str>, origin, play| DemoVersion {
        id: base + n,
        slot,
        created_at,
        this_device: device == Some(DEMO_DEVICE),
        device: device.map(str::to_owned),
        origin,
        size,
        is_head: false,
        pinned: false,
        on_server: true,
        play_minutes: play,
    };
    let auto = || "autosave".to_owned();
    let mut out = vec![
        v(
            6,
            auto(),
            at(29, 21, 3),
            Some(DEMO_DEVICE),
            SaveOrigin::PlayedHere,
            Some(42),
        ),
        v(
            5,
            auto(),
            at(27, 18, 40),
            None,
            SaveOrigin::Downloaded,
            None,
        ),
        v(
            4,
            other_slot(),
            at(26, 19, 12),
            Some(OTHER_DEVICE),
            SaveOrigin::PlayedHere,
            Some(65),
        ),
        v(
            3,
            auto(),
            at(24, 20, 15),
            Some(DEMO_DEVICE),
            SaveOrigin::PlayedHere,
            Some(75),
        ),
        v(
            2,
            auto(),
            at(20, 17, 30),
            Some(DEMO_DEVICE),
            SaveOrigin::PlayedHere,
            Some(30),
        ),
        v(
            1,
            auto(),
            at(18, 9, 5),
            Some(DEMO_DEVICE),
            SaveOrigin::FoundOnDisk,
            None,
        ),
    ];
    out[0].is_head = true;
    out[2].is_head = true;
    out[3].pinned = true;
    out
}

impl DemoGamePage {
    fn with_history<T>(
        &self,
        d: &DemoBackend,
        game: i64,
        f: impl FnOnce(&mut Vec<DemoVersion>) -> T,
    ) -> Result<T> {
        let g = d.game(game)?;
        let mut saves = self
            .saves
            .lock()
            .map_err(|_| anyhow!("demo saves poisoned"))?;
        let installed = matches!(g.tile.install, InstallStatus::Installed);
        let list = saves.entry(game).or_insert_with(|| {
            if installed || g.tile.last_played.is_some() {
                seed_history(game)
            } else {
                Vec::new()
            }
        });
        Ok(f(list))
    }

    /// The game a version belongs to.
    fn game_of(&self, version: i64) -> Result<i64> {
        let saves = self
            .saves
            .lock()
            .map_err(|_| anyhow!("demo saves poisoned"))?;
        saves
            .iter()
            .find(|(_, list)| list.iter().any(|v| v.id == version))
            .map(|(g, _)| *g)
            .ok_or_else(|| anyhow!("no save version {version}"))
    }

    fn conflicts(d: &DemoBackend, game: i64) -> Vec<ConflictInfo> {
        d.pending_conflicts()
            .unwrap_or_default()
            .into_iter()
            .filter(|c| c.game_id == game)
            .collect()
    }

    pub fn facts(&self, d: &DemoBackend, id: i64) -> Result<GameFacts> {
        let g = d.game(id)?;
        let here = self.activity(d, id, Utc::now(), 0, 1).minutes_here;
        let slug = g.tile.platform_slug.clone();
        Ok(GameFacts {
            developers: vec!["Demo Studio".into()],
            publishers: vec!["RommDeck Sample Publishing".into()],
            companies: vec!["Demo Studio".into()],
            genres: g.genres.iter().map(|x| (*x).to_owned()).collect(),
            franchises: vec![],
            release_date: Some(format!("{}-{:02}-{:02}", g.year, 1 + id % 12, 1 + id % 27)),
            regions: vec!["USA".into(), "Europe".into()],
            languages: vec!["English".into(), "French".into()],
            player_count: Some(if id % 3 == 0 { "1-2" } else { "1" }.into()),
            rating: Some(62.0 + (id % 30) as f64),
            file_name: format!("{} (USA).{}", g.tile.name, demo_ext(&slug)),
            size_bytes: g.size,
            file_count: if slug == "psx" { 4 } else { 1 },
            youtube_video_id: None,
            playtime_here_minutes: here,
            playtime_total_minutes: (here > 0).then_some(here + 95),
            siblings: vec![],
        })
    }

    pub fn history(&self, d: &DemoBackend, game: i64) -> Result<SaveHistory> {
        let conflicts = Self::conflicts(d, game);
        let tile = d.game(game)?.tile;
        let core = demo_core(&tile.platform_slug).to_owned();
        let list = self.with_history(d, game, |l| l.clone())?;
        let mut slots: Vec<SaveSlot> = Vec::new();
        for v in &list {
            let current = v.slot == "autosave";
            let restore = if !conflicts.is_empty() && current {
                SaveRestoreCheck::ConflictOpen
            } else if v.is_head && current {
                SaveRestoreCheck::AlreadyCurrent
            } else {
                SaveRestoreCheck::Available {
                    other_slot: !current,
                }
            };
            let entry = SaveEntry {
                id: v.id,
                created_at: time(v.created_at),
                device: v.device.clone(),
                this_device: v.this_device,
                origin: v.origin,
                size: v.size,
                is_head: v.is_head,
                pinned: v.pinned,
                on_server: v.on_server,
                waiting: !v.on_server,
                play_minutes: v.play_minutes,
                keep: if v.is_head {
                    SaveKeep::Current
                } else if v.pinned {
                    SaveKeep::Pinned
                } else {
                    SaveKeep::Recent
                },
                restore,
            };
            match slots.iter_mut().find(|s| s.slot == v.slot) {
                Some(s) => s.versions.push(entry),
                None => slots.push(SaveSlot {
                    slot: v.slot.clone(),
                    emulator: core.clone(),
                    ext: "srm".into(),
                    current,
                    status: if current && !conflicts.is_empty() {
                        SyncBadge::Conflict
                    } else {
                        SyncBadge::Synced
                    },
                    last_synced: Some(time(at(29, 21, 4))),
                    versions: vec![entry],
                }),
            }
        }
        slots.sort_by_key(|s| !s.current);
        Ok(SaveHistory {
            slots,
            conflicts,
            retention: DEMO_RETENTION,
            folder: SaveFolderState::Ok,
        })
    }

    pub fn restore(&self, d: &DemoBackend, version: i64) -> Result<RestoreSaveResult> {
        let game = self.game_of(version)?;
        if !Self::conflicts(d, game).is_empty() {
            return Ok(RestoreSaveResult::NotRestored {
                why: SaveRestoreCheck::ConflictOpen,
            });
        }
        let result = self.with_history(d, game, |list| {
            let Some(v) = list.iter().find(|v| v.id == version).cloned() else {
                return RestoreSaveResult::NotRestored {
                    why: SaveRestoreCheck::NoSaveFolder,
                };
            };
            if v.is_head && v.slot == "autosave" {
                return RestoreSaveResult::AlreadyCurrent;
            }
            for x in list.iter_mut().filter(|x| x.slot == "autosave") {
                x.is_head = false;
            }
            let id = list.iter().map(|x| x.id).max().unwrap_or(game * 100) + 1;
            list.insert(
                0,
                DemoVersion {
                    id,
                    slot: "autosave".into(),
                    created_at: Utc::now(),
                    device: Some(DEMO_DEVICE.into()),
                    this_device: true,
                    origin: SaveOrigin::Restored,
                    size: v.size,
                    is_head: true,
                    pinned: false,
                    on_server: true,
                    play_minutes: None,
                },
            );
            RestoreSaveResult::Synced
        })?;
        if matches!(result, RestoreSaveResult::Synced) {
            emit(AppEvent::SyncChanged {
                game_id: Some(game),
            });
        }
        Ok(result)
    }

    pub fn pin(&self, version: i64, pinned: bool) -> Result<PinSaveResult> {
        let game = self.game_of(version)?;
        let mut saves = self
            .saves
            .lock()
            .map_err(|_| anyhow!("demo saves poisoned"))?;
        let v = saves
            .get_mut(&game)
            .and_then(|l| l.iter_mut().find(|v| v.id == version))
            .ok_or_else(|| anyhow!("no save version {version}"))?;
        let changed = v.pinned != pinned;
        v.pinned = pinned;
        Ok(PinSaveResult {
            changed,
            server_pinned: None,
        })
    }

    /// A real file with invented content, named as the core names exports.
    pub fn export(&self, d: &DemoBackend, version: i64, dir: &Path) -> Result<String> {
        let game = self.game_of(version)?;
        let name = d.game(game)?.tile.name;
        let v = self
            .with_history(d, game, |l| l.iter().find(|v| v.id == version).cloned())?
            .ok_or_else(|| anyhow!("no save version {version}"))?;
        let file = export_file_name(&name, &v.slot, v.created_at, "srm", false);
        std::fs::create_dir_all(dir)?;
        let file = unique_file_name(&file, |n| dir.join(n).exists());
        let path = dir.join(file);
        std::fs::write(
            &path,
            format!("RommDeck demo save\ngame: {name}\nversion: {version}\n"),
        )?;
        Ok(path.to_string_lossy().into_owned())
    }

    /// Sessions over the ten weeks before `now`, the same for a game every
    /// time (relative to `now`), for games the demo says were played.
    pub fn activity(
        &self,
        d: &DemoBackend,
        id: i64,
        now: DateTime<Utc>,
        utc_offset_minutes: i32,
        weeks: u32,
    ) -> GameActivity {
        let Ok(g) = d.game(id) else {
            return GameActivity {
                sessions: vec![],
                session_count: 0,
                minutes_here: 0,
                minutes_all_devices: None,
                weeks: vec![],
                first_played: None,
                last_played: None,
                longest_minutes: 0,
            };
        };
        let played =
            g.tile.last_played.is_some() || matches!(g.tile.install, InstallStatus::Installed);
        let mut rng = Lcg(id as u64 * 7919 + 17);
        let mut sessions: Vec<(DateTime<Utc>, i64)> = Vec::new();
        if played {
            let count = 9 + rng.next(9);
            for _ in 0..count {
                let days_ago = rng.next(70) as i64;
                let start = now
                    - Duration::days(days_ago)
                    - Duration::hours(1 + rng.next(10) as i64)
                    - Duration::minutes(rng.next(60) as i64);
                let minutes = 12 + rng.next(95) as i64;
                sessions.push((start, minutes * 60_000));
            }
        }
        sessions.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        let player = format!("RetroArch · {}", demo_core(&g.tile.platform_slug));
        let total_ms: i64 = sessions.iter().map(|(_, ms)| ms).sum();
        let here = (total_ms / 60_000) as u32;
        GameActivity {
            sessions: sessions
                .iter()
                .enumerate()
                .map(|(i, (start, ms))| PlaySessionInfo {
                    id: id * 1000 + i as i64,
                    started_at: time(*start),
                    ended_at: time(*start + Duration::milliseconds(*ms)),
                    minutes: (*ms / 60_000) as u32,
                    player: player.clone(),
                    uploaded: i > 0,
                })
                .collect(),
            session_count: sessions.len() as u32,
            minutes_here: here,
            minutes_all_devices: (here > 0).then_some(here + 95),
            weeks: weekly_minutes(&sessions, now, utc_offset_minutes, weeks.clamp(1, 104))
                .into_iter()
                .map(|w| WeekPlaytime {
                    week_start: w.start.format("%Y-%m-%d").to_string(),
                    minutes: w.minutes,
                })
                .collect(),
            first_played: sessions.last().map(|(t, _)| time(*t)),
            last_played: sessions.first().map(|(t, _)| time(*t)),
            longest_minutes: sessions
                .iter()
                .map(|(_, ms)| (*ms / 60_000) as u32)
                .max()
                .unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rd_platform::AppPaths;

    fn demo(dir: &Path) -> DemoBackend {
        DemoBackend::new(AppPaths {
            data_dir: dir.join("data"),
            default_library_dir: dir.join("library"),
        })
    }

    fn installed(d: &DemoBackend) -> i64 {
        crate::demo::demo_game_id("Sky Garden")
            .filter(|id| {
                matches!(
                    d.game(*id).map(|g| g.tile.install),
                    Ok(InstallStatus::Installed)
                )
            })
            .or_else(|| crate::demo::demo_game_id("Lantern Keep"))
            .unwrap()
    }

    #[test]
    fn demo_restore_keeps_every_version_and_pin_toggles() {
        let dir = tempfile::tempdir().unwrap();
        let d = demo(dir.path());
        let page = d.game_page();
        let game = installed(&d);
        let h = page.history(&d, game).unwrap();
        assert!(h.slots[0].current, "the slot being played comes first");
        let before: usize = h.slots.iter().map(|s| s.versions.len()).sum();
        let head = h.slots[0].versions.iter().find(|v| v.is_head).unwrap();
        assert_eq!(head.restore, SaveRestoreCheck::AlreadyCurrent);
        assert!(matches!(
            page.restore(&d, head.id).unwrap(),
            RestoreSaveResult::AlreadyCurrent
        ));
        let older = h.slots[0].versions.iter().find(|v| !v.is_head).unwrap();
        assert!(matches!(
            page.restore(&d, older.id).unwrap(),
            RestoreSaveResult::Synced
        ));
        let h = page.history(&d, game).unwrap();
        let after: usize = h.slots.iter().map(|s| s.versions.len()).sum();
        assert_eq!(after, before + 1, "a restore adds a version");
        let new_head = h.slots[0].versions.iter().find(|v| v.is_head).unwrap();
        assert_eq!(new_head.origin, SaveOrigin::Restored);
        let r = page.pin(older.id, true).unwrap();
        assert!(r.changed);
        assert!(!page.pin(older.id, true).unwrap().changed);
        // Another playthrough's version restores into the current slot.
        let other = h.slots.iter().find(|s| !s.current).unwrap();
        assert_eq!(
            other.versions[0].restore,
            SaveRestoreCheck::Available { other_slot: true }
        );
        // Export writes a real file named like the core's.
        let out = page.export(&d, older.id, &dir.path().join("out")).unwrap();
        assert!(out.ends_with(" UTC.srm"), "{out}");
        assert!(Path::new(&out).is_file());
    }

    #[test]
    fn demo_activity_has_twelve_weeks_that_add_up() {
        let dir = tempfile::tempdir().unwrap();
        let d = demo(dir.path());
        let game = installed(&d);
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 10, 0, 0).unwrap();
        let a = d.game_page().activity(&d, game, now, 60, 12);
        assert_eq!(a.weeks.len(), 12);
        assert!(a.session_count > 0);
        let in_weeks: u32 = a.weeks.iter().map(|w| w.minutes).sum();
        assert!(in_weeks <= a.minutes_here);
        assert!(a.longest_minutes <= a.minutes_here);
        assert_eq!(a.weeks.last().unwrap().week_start, "2026-11-30");
        // The same every time.
        let again = d.game_page().activity(&d, game, now, 60, 12);
        assert_eq!(again.minutes_here, a.minutes_here);
    }

    #[test]
    fn core_views_map_to_dtos() {
        assert_eq!(keep(Retention::Prunable), SaveKeep::MayBeRemoved);
        assert_eq!(keep(Retention::Kept(KeepReason::Head)), SaveKeep::Current);
        assert_eq!(
            restore_check(RestoreDecision::Blocked(RestoreBlock::Unreadable(
                "no".into()
            ))),
            SaveRestoreCheck::Unreadable {
                reason: "no".into()
            }
        );
        assert_eq!(origin(SaveSource::Adopted), SaveOrigin::FoundOnDisk);
    }
}
