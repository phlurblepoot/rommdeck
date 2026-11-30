//! Play sessions (design 03 §3.15): recorded in `play_session`, which doubles
//! as the upload outbox and as the crash-recovery record (§3.18, "RommDeck
//! killed mid-session"). Uploads go in batches of at most 100, with start and
//! end times in whole seconds UTC so a retry is de-duplicated by the server.

use chrono::{DateTime, Utc};
use rd_db::rusqlite::{self, Connection, OptionalExtension, Row, params};
use rd_model::{GameId, ServerId};

use crate::clock::{db_time, parse_db_time, whole_seconds};
use crate::error::{Result, SyncError};
use crate::server::PlaySessionEntry;

/// RomM's batch limit for `POST /api/play-sessions`.
pub const BATCH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaySessionRow {
    pub id: i64,
    pub server_id: ServerId,
    pub game_id: GameId,
    pub player_id: String,
    pub started_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub duration_ms: Option<i64>,
    pub end_reason: Option<String>,
    pub save_work_done: bool,
    pub uploaded_at: Option<DateTime<Utc>>,
}

const COLS: &str = "id, server_id, game_id, player_id, started_at, last_seen_at, ended_at, duration_ms, end_reason, \
                    save_work_done, uploaded_at";

fn from_row(r: &Row<'_>) -> rusqlite::Result<PlaySessionRow> {
    Ok(PlaySessionRow {
        id: r.get(0)?,
        server_id: ServerId(r.get(1)?),
        game_id: GameId(r.get(2)?),
        player_id: r.get(3)?,
        started_at: parse_db_time(&r.get::<_, String>(4)?),
        last_seen_at: parse_db_time(&r.get::<_, String>(5)?),
        ended_at: r.get::<_, Option<String>>(6)?.map(|s| parse_db_time(&s)),
        duration_ms: r.get(7)?,
        end_reason: r.get(8)?,
        save_work_done: r.get(9)?,
        uploaded_at: r.get::<_, Option<String>>(10)?.map(|s| parse_db_time(&s)),
    })
}

/// Start recording a session. Returns its id.
pub fn begin(
    conn: &Connection,
    server_id: ServerId,
    game: GameId,
    player_id: &str,
    process_ref: Option<&str>,
    now: DateTime<Utc>,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO play_session (server_id, game_id, player_id, process_ref, started_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![server_id.0, game.0, player_id, process_ref, db_time(now)],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Record that the session is still alive (for crash recovery).
pub fn heartbeat(conn: &Connection, id: i64, now: DateTime<Utc>) -> Result<()> {
    conn.execute(
        "UPDATE play_session SET last_seen_at = ?2 WHERE id = ?1 AND ended_at IS NULL",
        params![id, db_time(now)],
    )?;
    Ok(())
}

/// Close a session. `active_ms` counts active play only (screen off and sleep
/// excluded), as measured by the session tracker.
pub fn end(
    conn: &Connection,
    id: i64,
    ended_at: DateTime<Utc>,
    active_ms: i64,
    reason: &str,
) -> Result<()> {
    conn.execute(
        "UPDATE play_session SET ended_at = ?2, last_seen_at = ?2, duration_ms = ?3, end_reason = ?4
         WHERE id = ?1 AND ended_at IS NULL",
        params![id, db_time(ended_at), active_ms.max(0), reason],
    )?;
    Ok(())
}

pub fn get(conn: &Connection, id: i64) -> Result<PlaySessionRow> {
    conn.query_row(
        &format!("SELECT {COLS} FROM play_session WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| SyncError::NotFound(format!("play session {id}")))
}

/// Sessions still open, i.e. running, or left open by a crash.
pub fn open_sessions(conn: &Connection, server_id: ServerId) -> Result<Vec<PlaySessionRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM play_session WHERE server_id = ?1 AND ended_at IS NULL ORDER BY id"
    ))?;
    let rows = stmt
        .query_map([server_id.0], from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Close every open session as `recovered`, ending it at its last heartbeat.
pub fn close_crashed(conn: &Connection, server_id: ServerId) -> Result<Vec<i64>> {
    let open = open_sessions(conn, server_id)?;
    for s in &open {
        let ms = (s.last_seen_at - s.started_at).num_milliseconds().max(0);
        conn.execute(
            "UPDATE play_session SET ended_at = last_seen_at, duration_ms = ?2, end_reason = 'recovered'
             WHERE id = ?1",
            params![s.id, ms],
        )?;
    }
    Ok(open.iter().map(|s| s.id).collect())
}

/// Ended sessions whose save work (cache, push) has not completed.
pub fn awaiting_save_work(conn: &Connection, server_id: ServerId) -> Result<Vec<PlaySessionRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM play_session
         WHERE server_id = ?1 AND ended_at IS NOT NULL AND save_work_done = 0 ORDER BY id"
    ))?;
    let rows = stmt
        .query_map([server_id.0], from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn mark_save_work_done(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "UPDATE play_session SET save_work_done = 1 WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

/// Whether this device ever played the game (any recorded session).
pub fn has_played(conn: &Connection, server_id: ServerId, game: GameId) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM play_session WHERE server_id = ?1 AND game_id = ?2)",
        params![server_id.0, game.0],
        |r| r.get(0),
    )?)
}

/// The upload entry of a session row.
pub fn entry(row: &PlaySessionRow) -> Option<PlaySessionEntry> {
    let ended = row.ended_at?;
    Some(PlaySessionEntry {
        rom_id: row.game_id,
        save_slot: None,
        start_time: whole_seconds(row.started_at),
        end_time: whole_seconds(ended)
            .max(whole_seconds(row.started_at) + chrono::Duration::seconds(1)), // RomM needs end > start
        duration_ms: row.duration_ms.unwrap_or(0),
    })
}

/// The next sessions to upload, oldest first: ended, not uploaded, not
/// discarded, with play time. `game` narrows to one game.
pub fn outbox(
    conn: &Connection,
    server_id: ServerId,
    game: Option<GameId>,
    limit: usize,
) -> Result<Vec<PlaySessionRow>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM play_session
         WHERE server_id = ?1 AND uploaded_at IS NULL AND ended_at IS NOT NULL
           AND COALESCE(duration_ms, 0) > 0 AND COALESCE(end_reason, '') != 'discarded'
           AND (?2 IS NULL OR game_id = ?2)
         ORDER BY id LIMIT ?3"
    ))?;
    let rows = stmt
        .query_map(
            params![server_id.0, game.map(|g| g.0), limit as i64],
            from_row,
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn mark_uploaded(conn: &Connection, ids: &[i64], now: DateTime<Utc>) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    for id in ids {
        tx.execute(
            "UPDATE play_session SET uploaded_at = ?2 WHERE id = ?1",
            params![id, db_time(now)],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{Clock, TickingClock};

    #[test]
    fn lifecycle_recovery_and_outbox() {
        let conn = rd_db::open_in_memory().unwrap();
        let clock = TickingClock::seconds();
        let a = begin(
            &conn,
            ServerId(1),
            GameId(5),
            "retroarch:snes9x",
            None,
            clock.now(),
        )
        .unwrap();
        heartbeat(&conn, a, clock.now()).unwrap();
        let b = begin(
            &conn,
            ServerId(1),
            GameId(6),
            "retroarch:mgba",
            None,
            clock.now(),
        )
        .unwrap();
        end(&conn, b, clock.now(), 1500, "exited").unwrap();
        assert!(has_played(&conn, ServerId(1), GameId(5)).unwrap());
        assert!(!has_played(&conn, ServerId(1), GameId(7)).unwrap());
        assert_eq!(open_sessions(&conn, ServerId(1)).unwrap().len(), 1);
        // A crash leaves `a` open; recovery ends it at its last heartbeat.
        assert_eq!(close_crashed(&conn, ServerId(1)).unwrap(), vec![a]);
        let ra = get(&conn, a).unwrap();
        assert_eq!(ra.end_reason.as_deref(), Some("recovered"));
        assert_eq!(ra.ended_at, Some(ra.last_seen_at));
        assert_eq!(ra.duration_ms, Some(1000));
        assert_eq!(awaiting_save_work(&conn, ServerId(1)).unwrap().len(), 2);
        mark_save_work_done(&conn, a).unwrap();
        assert_eq!(awaiting_save_work(&conn, ServerId(1)).unwrap().len(), 1);
        let out = outbox(&conn, ServerId(1), None, BATCH).unwrap();
        assert_eq!(out.iter().map(|r| r.id).collect::<Vec<_>>(), vec![a, b]);
        let e = entry(&out[0]).unwrap();
        assert_eq!(e.start_time.timestamp_subsec_nanos(), 0);
        mark_uploaded(&conn, &[a], clock.now()).unwrap();
        assert_eq!(outbox(&conn, ServerId(1), None, BATCH).unwrap().len(), 1);
        assert_eq!(
            outbox(&conn, ServerId(1), Some(GameId(5)), BATCH)
                .unwrap()
                .len(),
            0
        );
    }
}
