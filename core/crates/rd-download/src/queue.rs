//! The persistent queue: `install` (one row per game) and `download` (one row
//! per file). Plain functions over a connection; the manager calls them.
//!
//! Per-file `download.state`: `queued` → `downloading` → `done`, or `paused`,
//! `failed`. A game's `install.state` follows `rd_model::InstallState`.

use std::path::{Path, PathBuf};

use chrono::{DateTime, SecondsFormat, Utc};
use rd_library::install::to_db_path;
use rd_library::{query, roots};
use rd_model::{FileCategory, GameId, InstallState, RootId, ServerId};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::plan;
use crate::{DownloadError, EnqueueOptions};

pub(crate) fn ts(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Micros, true)
}

pub(crate) fn now() -> String {
    ts(Utc::now())
}

/// SQLite integers are signed.
fn int(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

/// What an install was queued with (`install.options`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredOptions {
    #[serde(default)]
    pub categories: Vec<FileCategory>,
    #[serde(default)]
    pub play_when_ready: bool,
    #[serde(default)]
    pub make_m3u: bool,
    #[serde(default)]
    pub extract_archives: bool,
}

/// What [`enqueue`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Enqueued {
    /// A new (or retried) download was queued.
    Queued,
    /// The game was already in the queue; its priority may have changed.
    AlreadyQueued { resumed: bool },
    /// The game is installed already: nothing to do.
    AlreadyInstalled,
}

const ACTIVE_STATES: &str = "'queued', 'downloading', 'paused', 'verifying', 'extracting'";

/// Queue a game: pick its files, lay them out under the root, check the free
/// space, and write the rows.
pub(crate) fn enqueue(
    conn: &Connection,
    server: ServerId,
    game: GameId,
    root: RootId,
    options: &EnqueueOptions,
) -> anyhow::Result<Enqueued> {
    let row: Option<(String, bool, Option<String>, String)> = conn
        .query_row(
            "SELECT g.fs_name_no_ext, g.has_multiple_files, g.removed_at,
                    COALESCE(NULLIF(p.fs_slug, ''), p.slug, '')
             FROM game g LEFT JOIN platform p ON p.server_id = g.server_id AND p.id = g.platform_id
             WHERE g.server_id = ?1 AND g.id = ?2",
            params![server.0, game.0],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((fs_name_no_ext, multi, removed_at, fs_slug)) = row else {
        return Err(DownloadError::UnknownGame(game.0).into());
    };
    if removed_at.is_some() {
        return Err(DownloadError::NotOnServer(game.0).into());
    }

    let current: Option<String> = conn
        .query_row(
            "SELECT state FROM install WHERE server_id = ?1 AND game_id = ?2",
            params![server.0, game.0],
            |r| r.get(0),
        )
        .optional()?;
    let current = current.as_deref().and_then(InstallState::parse);
    let priority = if options.play_when_ready {
        top_priority(conn, server)?.max(options.priority)
    } else {
        options.priority
    };
    match current {
        Some(InstallState::Installed | InstallState::Orphaned) => {
            return Ok(Enqueued::AlreadyInstalled);
        }
        Some(
            InstallState::Queued
            | InstallState::Downloading
            | InstallState::Paused
            | InstallState::Verifying
            | InstallState::Extracting,
        ) => {
            conn.execute(
                "UPDATE download SET priority = MAX(priority, ?3) WHERE server_id = ?1 AND game_id = ?2",
                params![server.0, game.0, priority],
            )?;
            let mut resumed = false;
            if options.play_when_ready {
                let mut stored = stored_options(conn, server, game)?;
                stored.play_when_ready = true;
                conn.execute(
                    "UPDATE install SET options = ?3 WHERE server_id = ?1 AND game_id = ?2",
                    params![server.0, game.0, serde_json::to_string(&stored)?],
                )?;
                // "Play now" on a paused download resumes it.
                resumed = resume(conn, server, game)?;
            }
            return Ok(Enqueued::AlreadyQueued { resumed });
        }
        _ => {}
    }

    let root_row = roots::get(conn, root)?.ok_or(DownloadError::UnknownRoot(root.0))?;
    let files = query::game_files(conn, server, game)?;
    let chosen = plan::select_files(&files, &options.include_categories);
    if chosen.is_empty() {
        return Err(DownloadError::NothingToDownload(game.0).into());
    }
    let layout = plan::layout(&fs_slug, &fs_name_no_ext, multi, &chosen);
    let root_path = PathBuf::from(&root_row.path);
    let total: u64 = chosen.iter().map(|f| f.size).sum();
    let on_disk: u64 = layout
        .files
        .iter()
        .map(|rel| part_len(&part_path(&root_path.join(rel))))
        .sum();
    let needed = plan::space_needed(total.saturating_sub(on_disk));
    let available = roots::free_bytes(&root_path)?;
    if needed > available {
        return Err(DownloadError::NotEnoughSpace { needed, available }.into());
    }

    let when = now();
    let mut keep: Vec<i64> = Vec::new();
    for (file, rel) in chosen.iter().zip(&layout.files) {
        let target = root_path.join(rel);
        let target_str = target.to_string_lossy().into_owned();
        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM download WHERE server_id = ?1 AND game_id = ?2 AND file_id = ?3 AND target_path = ?4",
                params![server.0, game.0, file.id, target_str],
                |r| r.get(0),
            )
            .optional()?;
        let id = match existing {
            Some(id) => {
                conn.execute(
                    "UPDATE download SET state = 'queued', priority = ?2, attempts = 0, error = NULL,
                                         next_attempt_at = NULL, size = ?3, sha1 = ?4, md5 = ?5, crc = ?6,
                                         rel_path = ?7, updated_at = ?8
                     WHERE id = ?1",
                    params![
                        id,
                        priority,
                        int(file.size),
                        file.sha1,
                        file.md5,
                        file.crc,
                        to_db_path(rel),
                        when
                    ],
                )?;
                id
            }
            None => {
                conn.execute(
                    "INSERT INTO download (server_id, game_id, file_id, file_name, target_path, size, sha1, md5,
                                           crc, state, priority, rel_path, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'queued', ?10, ?11, ?12, ?12)",
                    params![
                        server.0,
                        game.0,
                        file.id,
                        file.file_name,
                        target_str,
                        int(file.size),
                        file.sha1,
                        file.md5,
                        file.crc,
                        priority,
                        to_db_path(rel),
                        when
                    ],
                )?;
                conn.last_insert_rowid()
            }
        };
        keep.push(id);
    }
    // Rows from an earlier attempt with other files are dropped.
    let mut stmt = conn.prepare("SELECT id FROM download WHERE server_id = ?1 AND game_id = ?2")?;
    let all: Vec<i64> = stmt
        .query_map(params![server.0, game.0], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in all.into_iter().filter(|id| !keep.contains(id)) {
        conn.execute("DELETE FROM download WHERE id = ?1", params![id])?;
    }

    let stored = StoredOptions {
        categories: options.include_categories.clone(),
        play_when_ready: options.play_when_ready,
        make_m3u: options.policy.make_m3u,
        extract_archives: options.policy.extract_archives,
    };
    conn.execute(
        "INSERT INTO install (server_id, game_id, root_id, rel_path, linked_path, state, files, size_bytes,
                              installed_at, error, options)
         VALUES (?1, ?2, ?3, ?4, NULL, 'queued', '[]', ?5, NULL, NULL, ?6)
         ON CONFLICT (server_id, game_id) DO UPDATE SET
             root_id = excluded.root_id, rel_path = excluded.rel_path, linked_path = NULL,
             state = 'queued', files = '[]', size_bytes = excluded.size_bytes, installed_at = NULL,
             error = NULL, options = excluded.options",
        params![
            server.0,
            game.0,
            root.0,
            to_db_path(&layout.install_rel),
            int(total),
            serde_json::to_string(&stored)?
        ],
    )?;
    Ok(Enqueued::Queued)
}

fn top_priority(conn: &Connection, server: ServerId) -> rusqlite::Result<i32> {
    let max: Option<i32> = conn.query_row(
        "SELECT MAX(priority) FROM download WHERE server_id = ?1",
        params![server.0],
        |r| r.get(0),
    )?;
    Ok(max.map_or(1, |m| m.saturating_add(1)))
}

pub(crate) fn stored_options(
    conn: &Connection,
    server: ServerId,
    game: GameId,
) -> anyhow::Result<StoredOptions> {
    let json: Option<Option<String>> = conn
        .query_row(
            "SELECT options FROM install WHERE server_id = ?1 AND game_id = ?2",
            params![server.0, game.0],
            |r| r.get(0),
        )
        .optional()?;
    Ok(json
        .flatten()
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

/// After a restart: transfers that were running are queued again.
pub(crate) fn recover(conn: &Connection, server: ServerId) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE download SET state = 'queued' WHERE server_id = ?1 AND state = 'downloading'",
        params![server.0],
    )?;
    conn.execute(
        "UPDATE install SET state = 'queued'
         WHERE server_id = ?1 AND state IN ('downloading', 'verifying', 'extracting')",
        params![server.0],
    )?;
    Ok(())
}

/// Take the next game to download: highest priority first, then the oldest,
/// skipping those waiting out a retry back-off. Marks it `Downloading`.
pub(crate) fn claim_next(
    conn: &Connection,
    server: ServerId,
    now: DateTime<Utc>,
) -> rusqlite::Result<Option<i64>> {
    let game: Option<i64> = conn
        .query_row(
            "SELECT i.game_id,
                    COALESCE(MAX(d.priority), 0) AS p,
                    COALESCE(MIN(d.id), 0) AS first,
                    MAX(CASE WHEN d.state != 'done' THEN d.next_attempt_at END) AS due
             FROM install i
             LEFT JOIN download d ON d.server_id = i.server_id AND d.game_id = i.game_id
             WHERE i.server_id = ?1 AND i.state = 'queued'
             GROUP BY i.game_id
             HAVING due IS NULL OR due <= ?2
             ORDER BY p DESC, first ASC
             LIMIT 1",
            params![server.0, ts(now)],
            |r| r.get(0),
        )
        .optional()?;
    let Some(game) = game else { return Ok(None) };
    conn.execute(
        "UPDATE install SET state = 'downloading' WHERE server_id = ?1 AND game_id = ?2 AND state = 'queued'",
        params![server.0, game],
    )?;
    conn.execute(
        "UPDATE download SET state = 'downloading', updated_at = ?3
         WHERE server_id = ?1 AND game_id = ?2 AND state = 'queued'",
        params![server.0, game, ts(now)],
    )?;
    Ok(Some(game))
}

/// When the earliest back-off ends, if any download is waiting for one.
pub(crate) fn next_due(
    conn: &Connection,
    server: ServerId,
) -> rusqlite::Result<Option<DateTime<Utc>>> {
    let due: Option<String> = conn.query_row(
        "SELECT MIN(d.next_attempt_at) FROM download d
         JOIN install i ON i.server_id = d.server_id AND i.game_id = d.game_id
         WHERE d.server_id = ?1 AND i.state = 'queued' AND d.next_attempt_at IS NOT NULL",
        params![server.0],
        |r| r.get(0),
    )?;
    Ok(due.as_deref().and_then(rd_romm::time::parse_datetime))
}

/// One file of a running job.
#[derive(Debug, Clone)]
pub(crate) struct FileJob {
    pub download_id: i64,
    pub file_id: i64,
    pub file_name: String,
    pub target: PathBuf,
    /// Relative to the root, `/`-separated.
    pub rel_path: String,
    pub size: u64,
    pub sha1: Option<String>,
    pub md5: Option<String>,
    pub crc: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub done: bool,
}

/// Everything a worker needs to run one game.
#[derive(Debug, Clone)]
pub(crate) struct Job {
    pub game: i64,
    pub root: PathBuf,
    pub install_rel: String,
    pub fs_name_no_ext: String,
    pub options: StoredOptions,
    pub files: Vec<FileJob>,
}

impl Job {
    pub fn total(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

pub(crate) fn load_job(conn: &Connection, server: ServerId, game: i64) -> anyhow::Result<Job> {
    let (root, install_rel, options, fs_name): (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = conn
        .query_row(
            "SELECT r.path, i.rel_path, i.options, g.fs_name_no_ext
             FROM install i
             JOIN library_root r ON r.id = i.root_id
             LEFT JOIN game g ON g.server_id = i.server_id AND g.id = i.game_id
             WHERE i.server_id = ?1 AND i.game_id = ?2",
            params![server.0, game],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| {
            anyhow::anyhow!("the install of game {game} or its library folder is gone")
        })?;
    let mut stmt = conn.prepare(
        "SELECT id, file_id, file_name, target_path, COALESCE(rel_path, ''), size, sha1, md5, crc, etag,
                last_modified, state
         FROM download WHERE server_id = ?1 AND game_id = ?2 ORDER BY id",
    )?;
    let mut files = stmt
        .query_map(params![server.0, game], |r| {
            Ok(FileJob {
                download_id: r.get(0)?,
                file_id: r.get(1)?,
                file_name: r.get(2)?,
                target: PathBuf::from(r.get::<_, String>(3)?),
                rel_path: r.get(4)?,
                size: r.get::<_, i64>(5)?.max(0) as u64,
                sha1: r.get(6)?,
                md5: r.get(7)?,
                crc: r.get(8)?,
                etag: r.get(9)?,
                last_modified: r.get(10)?,
                done: r.get::<_, String>(11)? == "done",
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    files.sort_by(|a, b| {
        query::file_order(&a.rel_path, &b.rel_path).then(a.download_id.cmp(&b.download_id))
    });
    Ok(Job {
        game,
        root: PathBuf::from(root),
        install_rel: install_rel.unwrap_or_default(),
        fs_name_no_ext: fs_name.unwrap_or_default(),
        options: options
            .and_then(|o| serde_json::from_str(&o).ok())
            .unwrap_or_default(),
        files,
    })
}

/// Move a game from one state to another; false when it is not in `from`
/// any more (paused, cancelled or uninstalled meanwhile).
pub(crate) fn transition(
    conn: &Connection,
    server: ServerId,
    game: i64,
    from: &[InstallState],
    to: InstallState,
) -> rusqlite::Result<bool> {
    let from: Vec<String> = from.iter().map(|s| format!("'{}'", s.as_str())).collect();
    let n = conn.execute(
        &format!(
            "UPDATE install SET state = ?3 WHERE server_id = ?1 AND game_id = ?2 AND state IN ({})",
            from.join(", ")
        ),
        params![server.0, game, to.as_str()],
    )?;
    Ok(n > 0)
}

/// Record progress of a running file; false when the transfer was stopped
/// from outside (the row is no longer `downloading`).
pub(crate) fn record_progress(
    conn: &Connection,
    download_id: i64,
    received: u64,
) -> rusqlite::Result<bool> {
    let n = conn.execute(
        "UPDATE download SET received = ?2, updated_at = ?3 WHERE id = ?1 AND state = 'downloading'",
        params![download_id, int(received), now()],
    )?;
    Ok(n > 0)
}

pub(crate) fn record_validator(
    conn: &Connection,
    download_id: i64,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE download SET etag = ?2, last_modified = ?3 WHERE id = ?1",
        params![download_id, etag, last_modified],
    )?;
    Ok(())
}

pub(crate) fn mark_file_done(
    conn: &Connection,
    download_id: i64,
    size: u64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE download SET state = 'done', received = ?2, error = NULL, updated_at = ?3 WHERE id = ?1",
        params![download_id, int(size), now()],
    )?;
    Ok(())
}

/// A file must be fetched again from scratch (it failed verification).
pub(crate) fn reset_file(conn: &Connection, download_id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE download SET received = 0, etag = NULL, last_modified = NULL WHERE id = ?1",
        params![download_id],
    )?;
    Ok(())
}

/// Count a failed attempt; returns the attempts so far.
pub(crate) fn add_attempt(conn: &Connection, server: ServerId, game: i64) -> rusqlite::Result<u32> {
    conn.execute(
        "UPDATE download SET attempts = attempts + 1 WHERE server_id = ?1 AND game_id = ?2",
        params![server.0, game],
    )?;
    conn.query_row(
        "SELECT COALESCE(MAX(attempts), 0) FROM download WHERE server_id = ?1 AND game_id = ?2",
        params![server.0, game],
        |r| r.get(0),
    )
}

/// Put a running game back in the queue until `due`.
pub(crate) fn requeue(
    conn: &Connection,
    server: ServerId,
    game: i64,
    due: DateTime<Utc>,
    error: &str,
) -> rusqlite::Result<bool> {
    conn.execute(
        "UPDATE download SET state = 'queued', next_attempt_at = ?3, error = ?4
         WHERE server_id = ?1 AND game_id = ?2 AND state = 'downloading'",
        params![server.0, game, ts(due), error],
    )?;
    let n = conn.execute(
        "UPDATE install SET state = 'queued', error = ?3
         WHERE server_id = ?1 AND game_id = ?2 AND state IN ('downloading', 'verifying', 'extracting')",
        params![server.0, game, error],
    )?;
    Ok(n > 0)
}

/// Give up on a running game.
pub(crate) fn fail(
    conn: &Connection,
    server: ServerId,
    game: i64,
    error: &str,
) -> rusqlite::Result<bool> {
    conn.execute(
        "UPDATE download SET state = 'failed', error = ?3
         WHERE server_id = ?1 AND game_id = ?2 AND state IN ('queued', 'downloading')",
        params![server.0, game, error],
    )?;
    let n = conn.execute(
        "UPDATE install SET state = 'failed', error = ?3
         WHERE server_id = ?1 AND game_id = ?2 AND state IN ('queued', 'downloading', 'verifying', 'extracting')",
        params![server.0, game, error],
    )?;
    Ok(n > 0)
}

/// Set a queued game's priority (reordering the queue); false when the game
/// has no download rows.
pub(crate) fn set_priority(
    conn: &Connection,
    server: ServerId,
    game: GameId,
    priority: i32,
) -> rusqlite::Result<bool> {
    let n = conn.execute(
        "UPDATE download SET priority = ?3 WHERE server_id = ?1 AND game_id = ?2",
        params![server.0, game.0, priority],
    )?;
    Ok(n > 0)
}

/// The games waiting to download, queued or paused, in the order they
/// will start: highest priority first, then the oldest (see [`crate::order`]).
pub(crate) fn waiting_order(conn: &Connection, server: ServerId) -> rusqlite::Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT i.game_id, COALESCE(MAX(d.priority), 0) AS p, COALESCE(MIN(d.id), 0) AS first
         FROM install i
         LEFT JOIN download d ON d.server_id = i.server_id AND d.game_id = i.game_id
         WHERE i.server_id = ?1 AND i.state IN ('queued', 'paused')
         GROUP BY i.game_id
         ORDER BY p DESC, first ASC",
    )?;
    stmt.query_map(params![server.0], |r| r.get(0))?.collect()
}

/// Move a waiting game to position `to` of the waiting order and store the
/// order as priorities. False when the game is not waiting (running,
/// failed, installed or unknown).
pub(crate) fn move_waiting(
    conn: &Connection,
    server: ServerId,
    game: GameId,
    to: usize,
) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let order = waiting_order(&tx, server)?;
    let Some(order) = crate::order::moved(&order, game.0, to) else {
        return Ok(false);
    };
    for (g, priority) in crate::order::priorities(&order) {
        tx.execute(
            "UPDATE download SET priority = ?3 WHERE server_id = ?1 AND game_id = ?2",
            params![server.0, g, priority],
        )?;
    }
    tx.commit()?;
    Ok(true)
}

/// Pause a queued or running game; false when it was neither.
pub(crate) fn pause(conn: &Connection, server: ServerId, game: GameId) -> rusqlite::Result<bool> {
    let n = conn.execute(
        "UPDATE install SET state = 'paused'
         WHERE server_id = ?1 AND game_id = ?2 AND state IN ('queued', 'downloading')",
        params![server.0, game.0],
    )?;
    if n > 0 {
        conn.execute(
            "UPDATE download SET state = 'paused'
             WHERE server_id = ?1 AND game_id = ?2 AND state IN ('queued', 'downloading')",
            params![server.0, game.0],
        )?;
    }
    Ok(n > 0)
}

/// Queue a paused or failed game again (a failed one starts its retries
/// over); false when it was neither.
pub(crate) fn resume(conn: &Connection, server: ServerId, game: GameId) -> rusqlite::Result<bool> {
    let n = conn.execute(
        "UPDATE install SET state = 'queued', error = NULL
         WHERE server_id = ?1 AND game_id = ?2 AND state IN ('paused', 'failed')",
        params![server.0, game.0],
    )?;
    if n > 0 {
        conn.execute(
            "UPDATE download SET state = 'queued', next_attempt_at = NULL, error = NULL, attempts = 0
             WHERE server_id = ?1 AND game_id = ?2 AND state IN ('paused', 'failed', 'queued')",
            params![server.0, game.0],
        )?;
    }
    Ok(n > 0)
}

/// Forget a game's download: its rows go, and the files written so far are
/// returned so the caller can delete them. An install that was not complete
/// is removed; a finished one is left alone. Returns `None` if nothing was
/// queued.
pub(crate) fn cancel(
    conn: &Connection,
    server: ServerId,
    game: GameId,
) -> anyhow::Result<Option<(PathBuf, Vec<PathBuf>)>> {
    let row: Option<(String, Option<String>)> = conn
        .query_row(
            "SELECT i.state, r.path FROM install i LEFT JOIN library_root r ON r.id = i.root_id
             WHERE i.server_id = ?1 AND i.game_id = ?2",
            params![server.0, game.0],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((state, root)) = row else {
        return Ok(None);
    };
    let in_queue = matches!(
        InstallState::parse(&state),
        Some(
            InstallState::Queued
                | InstallState::Downloading
                | InstallState::Paused
                | InstallState::Verifying
                | InstallState::Extracting
                | InstallState::Failed
        )
    );
    if !in_queue {
        return Ok(None);
    }
    let mut stmt =
        conn.prepare("SELECT target_path FROM download WHERE server_id = ?1 AND game_id = ?2")?;
    let mut paths = Vec::new();
    for target in stmt
        .query_map(params![server.0, game.0], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?
    {
        let target = PathBuf::from(target);
        paths.push(part_path(&target));
        paths.push(target);
    }
    conn.execute(
        "DELETE FROM download WHERE server_id = ?1 AND game_id = ?2",
        params![server.0, game.0],
    )?;
    conn.execute(
        "DELETE FROM install WHERE server_id = ?1 AND game_id = ?2",
        params![server.0, game.0],
    )?;
    Ok(Some((PathBuf::from(root.unwrap_or_default()), paths)))
}

/// One row of [`crate::DownloadManager::queue`], before live progress.
pub(crate) struct QueueRow {
    pub game_id: i64,
    pub state: InstallState,
    pub error: Option<String>,
    pub received: u64,
    pub total: u64,
}

/// The queue in the order the UI shows it: running games, then the waiting
/// ones (queued and paused, in their order), then failed ones.
pub(crate) fn list(conn: &Connection, server: ServerId) -> rusqlite::Result<Vec<QueueRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT i.game_id, i.state, i.error,
                COALESCE(SUM(CASE WHEN d.state = 'done' THEN d.size ELSE d.received END), 0),
                COALESCE(SUM(d.size), i.size_bytes),
                COALESCE(MAX(d.priority), 0) AS p, COALESCE(MIN(d.id), 0) AS first,
                CASE WHEN i.state IN ('downloading', 'verifying', 'extracting') THEN 0
                     WHEN i.state IN ('queued', 'paused') THEN 1 ELSE 2 END AS rank
         FROM install i
         LEFT JOIN download d ON d.server_id = i.server_id AND d.game_id = i.game_id
         WHERE i.server_id = ?1 AND i.state IN ({ACTIVE_STATES}, 'failed')
         GROUP BY i.game_id
         ORDER BY rank, p DESC, first ASC"
    ))?;
    stmt.query_map(params![server.0], |r| {
        Ok(QueueRow {
            game_id: r.get(0)?,
            state: InstallState::parse(&r.get::<_, String>(1)?).unwrap_or(InstallState::Failed),
            error: r.get(2)?,
            received: r.get::<_, i64>(3)?.max(0) as u64,
            total: r.get::<_, i64>(4)?.max(0) as u64,
        })
    })?
    .collect()
}

/// The finished install: its files, size and date; the queue rows go.
pub(crate) fn finish(
    conn: &Connection,
    server: ServerId,
    game: i64,
    install_rel: &str,
    files: &[rd_library::install::InstalledFile],
) -> anyhow::Result<bool> {
    let size: u64 = files.iter().map(|f| f.size).sum();
    let n = conn.execute(
        "UPDATE install SET state = 'installed', rel_path = ?3, files = ?4, size_bytes = ?5,
                            installed_at = ?6, error = NULL
         WHERE server_id = ?1 AND game_id = ?2 AND state IN ('verifying', 'extracting')",
        params![
            server.0,
            game,
            install_rel,
            serde_json::to_string(files)?,
            int(size),
            now()
        ],
    )?;
    if n > 0 {
        conn.execute(
            "DELETE FROM download WHERE server_id = ?1 AND game_id = ?2",
            params![server.0, game],
        )?;
    }
    Ok(n > 0)
}

/// The part file of a target: `<target>.part`, next to it on the same volume.
pub fn part_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

pub(crate) fn part_len(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}
