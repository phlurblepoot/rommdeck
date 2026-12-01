//! The game page (design 05 §5.4): the Info tab's facts, the Saves tab's
//! history with restore, pin and export (design 03 §3.6), and the Activity
//! tab's sessions and weekly graph.
//!
//! The save decisions live in `rd_sync::history` and the engine applies
//! them; this module shapes them for the screen. The weekly buckets are a
//! pure function ([`weekly_minutes`]) with table-driven tests.
//!
//! Play time: RomM 5.4 and 5.5 have no per-game total, so "RomM's total" is
//! the sum of the game's `/api/play-sessions` from every device, fetched
//! once per run when the game page opens (`browse::game_detail`), plus the
//! sessions this device has not uploaded yet. It is `None` until the server
//! has answered.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use rd_db::rusqlite::params;
use rd_library::query;
use rd_model::{GameId, SaveSource, SaveVersionId};
pub use rd_sync::PinOutcome;
pub use rd_sync::history::{
    KeepReason, RestoreBlock, RestoreDecision, Retention, export_file_name, unique_file_name,
};
use rd_sync::{RestoreOutcome, SyncStatus};

use crate::error::{CoreError, Result};
use crate::events::CoreEvent;
use crate::views::{ConflictView, SyncBadge};
use crate::{Core, Shared, browse, queries};

fn lib<T>(r: anyhow::Result<T>) -> Result<T> {
    r.map_err(CoreError::from_anyhow)
}

// ------------------------------------------------------------------- facts

/// Another version of the same game on RomM (its `sibling_roms`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiblingView {
    pub id: GameId,
    pub name: String,
}

/// The Info tab and the header's play time.
#[derive(Debug, Clone, PartialEq)]
pub struct GameFactsView {
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    /// IGDB's companies, for games whose developer and publisher are not
    /// told apart.
    pub companies: Vec<String>,
    pub genres: Vec<String>,
    pub franchises: Vec<String>,
    pub release_date: Option<NaiveDate>,
    pub regions: Vec<String>,
    pub languages: Vec<String>,
    pub player_count: Option<String>,
    /// 0–100, from the metadata providers.
    pub rating: Option<f64>,
    /// The file or folder name on the server.
    pub file_name: String,
    pub size_bytes: u64,
    /// Game content files (DLC, manuals and the like left out).
    pub file_count: u32,
    pub youtube_video_id: Option<String>,
    /// Finished sessions on this device.
    pub playtime_here_minutes: u32,
    /// RomM's total across every device, when the server has answered.
    pub playtime_total_minutes: Option<u32>,
    pub siblings: Vec<SiblingView>,
}

fn facts(s: &Shared, game: GameId) -> Result<GameFactsView> {
    let a = s.require_account()?;
    let (row, detail, files, (here, unsent)) = s.with_db(|c| {
        Ok((
            lib(query::game(c, a.server_id, game))?,
            lib(query::detail_json(c, a.server_id, game))?,
            lib(query::game_files(c, a.server_id, game))?,
            browse::local_minutes(c, a.server_id, game)?,
        ))
    })?;
    let row = row.ok_or(CoreError::UnknownGame(game.0))?;
    let rom: Option<rd_romm::Rom> = detail.and_then(|d| serde_json::from_value(d).ok());
    let server = a
        .server_playtime
        .lock()
        .ok()
        .and_then(|p| p.get(&game).copied());
    let mut v = GameFactsView {
        developers: Vec::new(),
        publishers: Vec::new(),
        companies: Vec::new(),
        genres: Vec::new(),
        franchises: Vec::new(),
        release_date: None,
        regions: Vec::new(),
        languages: Vec::new(),
        player_count: None,
        rating: None,
        file_name: row.fs_name,
        size_bytes: row.size_bytes,
        file_count: files.iter().filter(|f| f.is_game_content).count() as u32,
        youtube_video_id: None,
        playtime_here_minutes: here,
        playtime_total_minutes: server.map(|m| m + unsent),
        siblings: Vec::new(),
    };
    if let Some(r) = rom {
        let m = r.metadatum;
        v.developers = m.developers;
        v.publishers = m.publishers;
        v.companies = m.companies;
        v.genres = m.genres;
        v.franchises = m.franchises;
        v.release_date = m
            .first_release_date
            .and_then(DateTime::<Utc>::from_timestamp_millis)
            .map(|t| t.date_naive());
        v.player_count = m.player_count.filter(|p| !p.trim().is_empty());
        v.rating = m.average_rating.filter(|r| r.is_finite() && *r > 0.0);
        v.regions = r.regions;
        v.languages = r.languages;
        v.youtube_video_id = r.youtube_video_id.filter(|y| !y.trim().is_empty());
        v.siblings = r
            .sibling_roms
            .into_iter()
            .filter(|x| x.id != game)
            .map(|x| SiblingView {
                id: x.id,
                name: x
                    .name
                    .or(x.fs_name_no_tags)
                    .unwrap_or_else(|| format!("Game {}", x.id.0)),
            })
            .collect();
    }
    Ok(v)
}

// ------------------------------------------------------------------- saves

/// One version in the save history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveEntryView {
    pub id: SaveVersionId,
    /// Shown to the user; never used to decide.
    pub created_at: DateTime<Utc>,
    /// The device that made it: this device's name, another device's id, or
    /// None for a version downloaded from RomM.
    pub device: Option<String>,
    pub this_device: bool,
    pub source: SaveSource,
    pub size: u64,
    pub is_head: bool,
    pub pinned: bool,
    /// Confirmed on the server.
    pub on_server: bool,
    /// Made here and not on the server yet.
    pub waiting: bool,
    /// Active play time of the session that produced it.
    pub play_minutes: Option<u32>,
    pub note: Option<String>,
    pub retention: Retention,
    pub restore: RestoreDecision,
}

/// One save line (slot) with its versions, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSlotView {
    pub slot: String,
    pub emulator: String,
    pub ext: String,
    /// The line the game's player writes now.
    pub current: bool,
    pub status: SyncBadge,
    pub last_synced: Option<DateTime<Utc>>,
    pub versions: Vec<SaveEntryView>,
}

/// The Saves tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveHistoryView {
    /// The line being played first, then the others by slot name.
    pub slots: Vec<SaveSlotView>,
    /// Open conflicts of this game.
    pub conflicts: Vec<ConflictView>,
    /// Versions kept per slot besides pinned, unsynced and current ones.
    pub retention: u32,
    /// Why RommDeck cannot reach the save folder, when it cannot.
    pub location_problem: Option<RestoreBlock>,
}

fn session_minutes(s: &Shared, ids: &[i64]) -> Result<HashMap<i64, u32>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    s.with_db(|c| {
        let mut stmt = c.prepare_cached("SELECT duration_ms FROM play_session WHERE id = ?1")?;
        let mut out = HashMap::new();
        for id in ids {
            let ms: Option<i64> = stmt.query_row([id], |r| r.get(0)).ok().flatten();
            if let Some(ms) = ms {
                out.insert(*id, (ms.max(0) / 60_000) as u32);
            }
        }
        Ok(out)
    })
}

fn save_history(s: &Shared, game: GameId) -> Result<SaveHistoryView> {
    let Some(a) = s.account() else {
        return Ok(SaveHistoryView {
            slots: Vec::new(),
            conflicts: Vec::new(),
            retention: 0,
            location_problem: None,
        });
    };
    let view = a.sync.history_view(game)?;
    let open = a.sync.pending_conflicts(Some(game))?;
    let conflicts = open
        .iter()
        .map(|c| queries::conflict_view(s, &a, c))
        .collect::<Result<Vec<_>>>()?;
    let sessions: Vec<i64> = view
        .entries
        .iter()
        .filter_map(|e| e.version.session_id)
        .collect();
    let minutes = session_minutes(s, &sessions)?;
    let own = a.device_id.0.clone();
    let device_name = s.device_name();
    let location_problem = match view.current {
        Some(_) => None,
        None => view.entries.iter().find_map(|e| match &e.restore {
            RestoreDecision::Blocked(
                b @ (RestoreBlock::Unsupported | RestoreBlock::Unreadable(_)),
            ) => Some(b.clone()),
            _ => None,
        }),
    };
    let mut lines: BTreeMap<(String, String, String), Vec<&rd_sync::HistoryEntry>> =
        BTreeMap::new();
    for e in &view.entries {
        let l = &e.version.line;
        lines
            .entry((
                l.slot.clone(),
                l.lineage.emulator.clone(),
                l.lineage.ext.clone(),
            ))
            .or_default()
            .push(e);
    }
    let pending = s.with_db(|c| Ok(rd_sync::pending::get(c, a.server_id, game)?))?;
    let mut slots = Vec::new();
    for ((slot, emulator, ext), entries) in lines {
        let line = entries[0].version.line.clone();
        let versions: Vec<rd_sync::vault::SaveVersion> =
            entries.iter().map(|e| e.version.clone()).collect();
        let last_synced = s.with_db(|c| {
            Ok(rd_sync::ledger::get(c, &line, rd_sync::ledger::KIND_SAVE)?.map(|e| e.agreed_at))
        })?;
        slots.push(SaveSlotView {
            current: view.current.as_ref() == Some(&line),
            status: queries::line_badge(
                &line,
                &versions,
                &open,
                pending.as_ref().map(|p| p.reason.as_str()),
            ),
            slot,
            emulator,
            ext,
            last_synced,
            versions: entries
                .iter()
                .map(|e| {
                    let v = &e.version;
                    let this_device = v.origin_device.as_deref() == Some(own.as_str());
                    SaveEntryView {
                        id: v.id,
                        created_at: v.created_at,
                        device: match (&v.origin_device, this_device) {
                            (_, true) => Some(device_name.clone()),
                            (Some(d), false) => Some(d.clone()),
                            (None, _) => None,
                        },
                        this_device,
                        source: v.source,
                        size: v.size,
                        is_head: v.is_head,
                        pinned: v.pinned,
                        on_server: !v.dirty && v.server_ref.is_some(),
                        waiting: v.dirty,
                        play_minutes: v.session_id.and_then(|id| minutes.get(&id).copied()),
                        note: v.note.clone(),
                        retention: e.retention,
                        restore: e.restore.clone(),
                    }
                })
                .collect(),
        });
    }
    slots.sort_by_key(|l| {
        (
            !l.current,
            l.slot != rd_model::Slot::AUTOSAVE,
            l.slot.clone(),
        )
    });
    Ok(SaveHistoryView {
        slots,
        conflicts,
        retention: view.retention as u32,
        location_problem,
    })
}

/// What restoring a version did, for the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreResult {
    /// The save on disk already was that version.
    AlreadyCurrent,
    /// Not restored; nothing changed.
    Blocked(RestoreBlock),
    /// Restored, and RomM has it (uploaded, or it already had those bytes).
    Synced,
    /// Restored here; the upload waits (offline, or to be retried). Other
    /// devices follow once it is up.
    Waiting,
    /// Restored here, but another device changed the save meanwhile: the
    /// conflict is stored and asks which to keep.
    Conflict(Box<ConflictView>),
}

async fn restore(s: &Arc<Shared>, version: SaveVersionId) -> Result<RestoreResult> {
    let a = s.require_account()?;
    let outcome = a.sync.restore_version(version).await?;
    let result = match outcome {
        RestoreOutcome::AlreadyCurrent => RestoreResult::AlreadyCurrent,
        RestoreOutcome::Blocked(b) => RestoreResult::Blocked(b),
        RestoreOutcome::Restored { report, .. } => {
            s.events.emit(CoreEvent::SyncChanged {
                game: Some(report.game),
            });
            match report.status {
                SyncStatus::Synced => RestoreResult::Synced,
                SyncStatus::Conflict(id) => {
                    let c = queries::conflict(s, id)?;
                    // Not `ConflictDetected`: the game page asks at once.
                    let view = queries::conflict_view(s, &a, &c)?;
                    RestoreResult::Conflict(Box::new(view))
                }
                SyncStatus::Pending(_) | SyncStatus::NotSynced => RestoreResult::Waiting,
            }
        }
    };
    Ok(result)
}

async fn pin(s: &Arc<Shared>, version: SaveVersionId, pinned: bool) -> Result<PinOutcome> {
    let a = s.require_account()?;
    let game = s
        .with_db(|c| Ok(rd_sync::vault::get(c, version)?))?
        .map(|v| v.line.game_id);
    let out = a.sync.pin(version, pinned).await?;
    if let Some(game) = game {
        s.events.emit(CoreEvent::SyncChanged { game: Some(game) });
    }
    Ok(out)
}

fn export(s: &Shared, version: SaveVersionId, dir: PathBuf) -> Result<PathBuf> {
    let a = s.require_account()?;
    let game = s
        .with_db(|c| Ok(rd_sync::vault::get(c, version)?))?
        .ok_or_else(|| CoreError::Invalid(format!("no save version {version}")))?
        .line
        .game_id;
    let name = a
        .library
        .game(game)?
        .map(|g| g.name)
        .unwrap_or_else(|| format!("Game {}", game.0));
    Ok(a.sync.export_version_to(version, &dir, &name)?)
}

// ---------------------------------------------------------------- activity

/// One week of the Activity graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekMinutes {
    /// The week's Monday, in the user's time zone.
    pub start: NaiveDate,
    pub minutes: u32,
}

/// Minutes played per week for the last `weeks` weeks, oldest first, the
/// last being the week of `now`. Weeks start on Monday in the user's time
/// zone (`utc_offset_minutes`, which the UI reads from the OS); a session
/// counts in the week it started. Sessions are `(start, active ms)`; each
/// week's milliseconds are summed before they are turned into minutes, so
/// many short sessions still add up.
pub fn weekly_minutes(
    sessions: &[(DateTime<Utc>, i64)],
    now: DateTime<Utc>,
    utc_offset_minutes: i32,
    weeks: u32,
) -> Vec<WeekMinutes> {
    let offset = Duration::minutes(utc_offset_minutes as i64);
    let monday = |t: DateTime<Utc>| {
        let d = (t + offset).date_naive();
        d - Duration::days(d.weekday().num_days_from_monday() as i64)
    };
    let this_week = monday(now);
    let starts: Vec<NaiveDate> = (0..weeks as i64)
        .rev()
        .map(|i| this_week - Duration::weeks(i))
        .collect();
    let mut ms: HashMap<NaiveDate, i64> = HashMap::new();
    for (start, duration) in sessions {
        *ms.entry(monday(*start)).or_default() += (*duration).max(0);
    }
    starts
        .into_iter()
        .map(|start| WeekMinutes {
            start,
            minutes: (ms.get(&start).copied().unwrap_or(0) / 60_000) as u32,
        })
        .collect()
}

/// A finished play session on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaySessionView {
    pub id: i64,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    /// Active play time.
    pub duration_ms: i64,
    /// `retroarch:snes9x`.
    pub player_id: String,
    /// The player as shown: `RetroArch · snes9x`.
    pub player_name: String,
    /// Sent to RomM.
    pub uploaded: bool,
}

/// A player id as people read it: the catalog's emulator name, then the
/// core when there is one (`RetroArch · snes9x`).
pub(crate) fn player_name(s: &Shared, player_id: &str) -> String {
    let (emulator, core) = match player_id.split_once(':') {
        Some((e, c)) => (e, Some(c)),
        None => (player_id, None),
    };
    let name = s
        .env
        .emulator(emulator)
        .map(|e| e.name.clone())
        .unwrap_or_else(|| emulator.to_owned());
    match core {
        Some(c) if !c.is_empty() => format!("{name} · {c}"),
        _ => name,
    }
}

/// The Activity tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityView {
    /// Newest first, at most [`SESSION_LIST_LIMIT`].
    pub sessions: Vec<PlaySessionView>,
    pub session_count: u32,
    pub minutes_here: u32,
    /// RomM's total across every device, when the server has answered.
    pub minutes_all_devices: Option<u32>,
    /// Oldest first; the last is this week.
    pub weeks: Vec<WeekMinutes>,
    pub first_played: Option<DateTime<Utc>>,
    pub last_played: Option<DateTime<Utc>>,
    /// The longest session's active time.
    pub longest_ms: i64,
}

/// Sessions the Activity tab lists (the totals count them all).
pub const SESSION_LIST_LIMIT: usize = 50;

fn activity(
    s: &Shared,
    game: GameId,
    now: DateTime<Utc>,
    utc_offset_minutes: i32,
    weeks: u32,
) -> Result<ActivityView> {
    let a = s.require_account()?;
    let rows = s.with_db(|c| {
        let mut stmt = c.prepare_cached(
            "SELECT id, started_at, ended_at, COALESCE(duration_ms, 0), player_id, uploaded_at IS NOT NULL
             FROM play_session
             WHERE server_id = ?1 AND game_id = ?2 AND ended_at IS NOT NULL
               AND COALESCE(end_reason, '') != 'discarded'
             ORDER BY started_at DESC, id DESC",
        )?;
        let rows = stmt
            .query_map(params![a.server_id.0, game.0], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, bool>(5)?,
                ))
            })?
            .collect::<rd_db::rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    })?;
    let parse = |t: &str| {
        DateTime::parse_from_rfc3339(t)
            .map(|d| d.with_timezone(&Utc))
            .ok()
    };
    let sessions: Vec<PlaySessionView> = rows
        .into_iter()
        .filter_map(|(id, start, end, ms, player_id, uploaded)| {
            Some(PlaySessionView {
                id,
                started_at: parse(&start)?,
                ended_at: parse(&end)?,
                duration_ms: ms.max(0),
                player_name: player_name(s, &player_id),
                player_id,
                uploaded,
            })
        })
        .collect();
    let total_ms: i64 = sessions.iter().map(|x| x.duration_ms).sum();
    let unsent_ms: i64 = sessions
        .iter()
        .filter(|x| !x.uploaded)
        .map(|x| x.duration_ms)
        .sum();
    let server = a
        .server_playtime
        .lock()
        .ok()
        .and_then(|p| p.get(&game).copied());
    let pairs: Vec<(DateTime<Utc>, i64)> = sessions
        .iter()
        .map(|x| (x.started_at, x.duration_ms))
        .collect();
    Ok(ActivityView {
        session_count: sessions.len() as u32,
        minutes_here: (total_ms / 60_000) as u32,
        minutes_all_devices: server.map(|m| m + (unsent_ms / 60_000) as u32),
        weeks: weekly_minutes(&pairs, now, utc_offset_minutes, weeks),
        first_played: sessions.last().map(|x| x.started_at),
        last_played: sessions.first().map(|x| x.started_at),
        longest_ms: sessions.iter().map(|x| x.duration_ms).max().unwrap_or(0),
        sessions: sessions.into_iter().take(SESSION_LIST_LIMIT).collect(),
    })
}

// ---------------------------------------------------------------- commands

impl Core {
    /// The game page's Info tab and play times (05 §5.4), from the mirror
    /// and the detail the page fetched.
    pub fn game_facts(&self, game: GameId) -> Result<GameFactsView> {
        facts(&self.shared, game)
    }

    /// The Saves tab: every slot's versions with what retention keeps them
    /// for and whether they can be restored, and open conflicts (03 §3.6).
    pub fn save_history(&self, game: GameId) -> Result<SaveHistoryView> {
        save_history(&self.shared, game)
    }

    /// Restore a version from the save history: it becomes the new current
    /// save and syncs as a local change; nothing is deleted (03 §3.6).
    pub async fn restore_save(&self, version: SaveVersionId) -> Result<RestoreResult> {
        self.run(move |s| async move { restore(&s, version).await })
            .await
    }

    /// Pin or unpin a version (kept whatever the retention; on RomM 5.5 the
    /// snapshot is pinned on the server too).
    pub async fn pin_save(&self, version: SaveVersionId, pinned: bool) -> Result<PinOutcome> {
        self.run(move |s| async move { pin(&s, version, pinned).await })
            .await
    }

    /// Copy a version into `dir` as `<game> - <slot> - <time>.<ext>`; returns
    /// the file written.
    pub async fn export_save(&self, version: SaveVersionId, dir: PathBuf) -> Result<PathBuf> {
        self.run(move |s| async move {
            tokio::task::spawn_blocking(move || export(&s, version, dir))
                .await
                .map_err(|e| CoreError::Internal(e.to_string()))?
        })
        .await
    }

    /// The Activity tab: this device's sessions, the totals, and minutes per
    /// week for the last `weeks` weeks in the user's time zone.
    pub fn game_activity(
        &self,
        game: GameId,
        utc_offset_minutes: i32,
        weeks: u32,
    ) -> Result<ActivityView> {
        activity(
            &self.shared,
            game,
            Utc::now(),
            utc_offset_minutes,
            weeks.clamp(1, 104),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    const MIN: i64 = 60_000;

    #[test]
    fn weekly_buckets_table() {
        // Tuesday 1 December 2026, 10:00 UTC. That week's Monday is 30 Nov.
        let now = t(2026, 12, 1, 10, 0);
        struct Case {
            name: &'static str,
            sessions: Vec<(DateTime<Utc>, i64)>,
            offset: i32,
            weeks: u32,
            expect: Vec<(NaiveDate, u32)>,
        }
        let cases = vec![
            Case {
                name: "no sessions: empty weeks, oldest first, ending this week",
                sessions: vec![],
                offset: 0,
                weeks: 3,
                expect: vec![
                    (date(2026, 11, 16), 0),
                    (date(2026, 11, 23), 0),
                    (date(2026, 11, 30), 0),
                ],
            },
            Case {
                name: "sessions land in the week they started; ms add up before rounding",
                sessions: vec![
                    (t(2026, 11, 30, 9, 0), 30 * MIN + 30_000),
                    (t(2026, 12, 1, 8, 0), 30 * MIN + 30_000),
                    (t(2026, 11, 29, 23, 0), 90 * MIN),
                ],
                offset: 0,
                weeks: 2,
                expect: vec![(date(2026, 11, 23), 90), (date(2026, 11, 30), 61)],
            },
            Case {
                name: "the user's time zone moves a late Sunday session into Monday",
                // 23:30 UTC Sunday is 00:30 Monday at UTC+1.
                sessions: vec![(t(2026, 11, 29, 23, 30), 20 * MIN)],
                offset: 60,
                weeks: 2,
                expect: vec![(date(2026, 11, 23), 0), (date(2026, 11, 30), 20)],
            },
            Case {
                name: "west of UTC an early Monday session is still Sunday",
                sessions: vec![(t(2026, 11, 30, 3, 0), 15 * MIN)],
                offset: -300,
                weeks: 2,
                expect: vec![(date(2026, 11, 23), 15), (date(2026, 11, 30), 0)],
            },
            Case {
                name: "sessions older than the window are left out; negative durations count as 0",
                sessions: vec![
                    (t(2026, 10, 1, 12, 0), 60 * MIN),
                    (t(2026, 12, 1, 9, 0), -5),
                ],
                offset: 0,
                weeks: 1,
                expect: vec![(date(2026, 11, 30), 0)],
            },
            Case {
                name: "zero weeks asked: nothing",
                sessions: vec![(t(2026, 12, 1, 9, 0), MIN)],
                offset: 0,
                weeks: 0,
                expect: vec![],
            },
        ];
        for c in cases {
            let got: Vec<(NaiveDate, u32)> = weekly_minutes(&c.sessions, now, c.offset, c.weeks)
                .into_iter()
                .map(|w| (w.start, w.minutes))
                .collect();
            assert_eq!(got, c.expect, "{}", c.name);
        }
    }

    #[test]
    fn twelve_weeks_are_consecutive_mondays() {
        let w = weekly_minutes(&[], t(2026, 12, 6, 23, 59), 0, 12);
        assert_eq!(w.len(), 12);
        assert_eq!(w.last().unwrap().start, date(2026, 11, 30));
        for pair in w.windows(2) {
            assert_eq!(pair[1].start - pair[0].start, Duration::weeks(1));
            assert_eq!(pair[0].start.weekday(), chrono::Weekday::Mon);
        }
    }
}
