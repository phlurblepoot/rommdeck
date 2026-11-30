//! `pending_conflict`: conflicts are written to the database, never held only
//! in memory (design 03 §3.2 rule 9, §3.11). One open conflict per line; a
//! newer detection updates it. They are never resolved automatically; a
//! conflict whose two sides came to agree on their own is closed as obsolete.

use chrono::{DateTime, Utc};
use rd_db::rusqlite::{self, Connection, OptionalExtension, Row, params};
use rd_model::{ConflictContext, GameId, Lineage, SaveVersionId, ServerId};

use crate::clock::{db_time, parse_db_time};
use crate::error::{Result, SyncError};
use crate::vault::LineKey;

pub fn context_str(c: ConflictContext) -> &'static str {
    match c {
        ConflictContext::PreLaunch => "pre_launch",
        ConflictContext::SessionEnd => "session_end",
        ConflictContext::Background => "background",
    }
}

fn parse_context(s: &str) -> ConflictContext {
    match s {
        "pre_launch" => ConflictContext::PreLaunch,
        "session_end" => ConflictContext::SessionEnd,
        _ => ConflictContext::Background,
    }
}

/// A stored conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingConflict {
    pub id: i64,
    pub line: LineKey,
    pub context: ConflictContext,
    /// The local side: the head when the conflict was found.
    pub local_version_id: Option<SaveVersionId>,
    /// The server side: save id (5.4) or snapshot id (5.5); `None` when the
    /// server deleted the line.
    pub server_ref: Option<String>,
    pub server_hash: Option<String>,
    /// Which device produced the server side (name, else id), when known.
    pub server_device: Option<String>,
    /// When the server side was written (display only).
    pub server_time: Option<DateTime<Utc>>,
    pub detected_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
    /// `keep_mine`, `use_theirs`, `keep_both` or `obsolete`.
    pub resolution: Option<String>,
}

/// The server side of a new conflict.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerSideInfo {
    pub server_ref: Option<String>,
    pub server_hash: Option<String>,
    pub server_device: Option<String>,
    pub server_time: Option<DateTime<Utc>>,
}

const COLS: &str = "id, server_id, game_id, slot, emulator, ext, context, local_version_id, server_ref, server_hash, \
                    server_device, server_time, detected_at, resolved_at, resolution";

fn from_row(r: &Row<'_>) -> rusqlite::Result<PendingConflict> {
    Ok(PendingConflict {
        id: r.get(0)?,
        line: LineKey {
            server_id: ServerId(r.get(1)?),
            game_id: GameId(r.get(2)?),
            slot: r.get(3)?,
            lineage: Lineage {
                emulator: r.get(4)?,
                ext: r.get(5)?,
            },
        },
        context: parse_context(&r.get::<_, String>(6)?),
        local_version_id: r.get::<_, Option<i64>>(7)?.map(SaveVersionId),
        server_ref: r.get(8)?,
        server_hash: r.get(9)?,
        server_device: r.get(10)?,
        server_time: r.get::<_, Option<String>>(11)?.map(|s| parse_db_time(&s)),
        detected_at: parse_db_time(&r.get::<_, String>(12)?),
        resolved_at: r.get::<_, Option<String>>(13)?.map(|s| parse_db_time(&s)),
        resolution: r.get(14)?,
    })
}

pub fn get(conn: &Connection, id: i64) -> Result<PendingConflict> {
    conn.query_row(
        &format!("SELECT {COLS} FROM pending_conflict WHERE id = ?1"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or_else(|| SyncError::NotFound(format!("conflict {id}")))
}

/// The open conflict of a line, if any.
pub fn open_for_line(conn: &Connection, line: &LineKey) -> Result<Option<PendingConflict>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLS} FROM pending_conflict
                 WHERE server_id = ?1 AND game_id = ?2 AND slot = ?3 AND emulator = ?4 AND ext = ?5
                   AND resolved_at IS NULL
                 ORDER BY id DESC LIMIT 1"
            ),
            params![
                line.server_id.0,
                line.game_id.0,
                line.slot,
                line.lineage.emulator,
                line.lineage.ext
            ],
            from_row,
        )
        .optional()?)
}

/// Open conflicts of one server, optionally of one game, oldest first.
pub fn open(
    conn: &Connection,
    server_id: ServerId,
    game: Option<GameId>,
) -> Result<Vec<PendingConflict>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM pending_conflict
         WHERE server_id = ?1 AND resolved_at IS NULL AND (?2 IS NULL OR game_id = ?2)
         ORDER BY id"
    ))?;
    let rows = stmt
        .query_map(params![server_id.0, game.map(|g| g.0)], from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Store a conflict, or update the line's open one. Returns its id.
pub fn store(
    conn: &Connection,
    line: &LineKey,
    context: ConflictContext,
    local: Option<SaveVersionId>,
    server: &ServerSideInfo,
    now: DateTime<Utc>,
) -> Result<i64> {
    if let Some(existing) = open_for_line(conn, line)? {
        conn.execute(
            "UPDATE pending_conflict SET context = ?2, local_version_id = ?3, server_ref = ?4, server_hash = ?5,
                 server_device = COALESCE(?6, server_device), server_time = ?7
             WHERE id = ?1",
            params![
                existing.id,
                context_str(context),
                local.map(|v| v.0),
                server.server_ref,
                server.server_hash,
                server.server_device,
                server.server_time.map(db_time),
            ],
        )?;
        return Ok(existing.id);
    }
    conn.execute(
        "INSERT INTO pending_conflict (server_id, game_id, slot, emulator, ext, context, local_version_id,
             server_ref, server_hash, server_device, server_time, detected_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            line.server_id.0,
            line.game_id.0,
            line.slot,
            line.lineage.emulator,
            line.lineage.ext,
            context_str(context),
            local.map(|v| v.0),
            server.server_ref,
            server.server_hash,
            server.server_device,
            server.server_time.map(db_time),
            db_time(now),
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Close a conflict with the user's choice (or `obsolete`).
pub fn resolve(conn: &Connection, id: i64, resolution: &str, now: DateTime<Utc>) -> Result<()> {
    conn.execute(
        "UPDATE pending_conflict SET resolved_at = ?2, resolution = ?3 WHERE id = ?1 AND resolved_at IS NULL",
        params![id, db_time(now), resolution],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{Clock, TickingClock};

    #[test]
    fn one_open_conflict_per_line_and_resolution() {
        let conn = rd_db::open_in_memory().unwrap();
        let clock = TickingClock::seconds();
        let line = LineKey::new(
            ServerId(1),
            GameId(2),
            "autosave",
            Lineage {
                emulator: "snes9x".into(),
                ext: "srm".into(),
            },
        );
        let side = ServerSideInfo {
            server_ref: Some("5".into()),
            server_hash: Some("h".into()),
            server_device: Some("Desktop".into()),
            server_time: Some(clock.now()),
        };
        let a = store(
            &conn,
            &line,
            ConflictContext::Background,
            None,
            &side,
            clock.now(),
        )
        .unwrap();
        let b = store(
            &conn,
            &line,
            ConflictContext::PreLaunch,
            None,
            &side,
            clock.now(),
        )
        .unwrap();
        assert_eq!(a, b, "the open conflict is updated, not duplicated");
        let c = get(&conn, a).unwrap();
        assert_eq!(c.context, ConflictContext::PreLaunch);
        assert_eq!(c.server_device.as_deref(), Some("Desktop"));
        assert_eq!(open(&conn, ServerId(1), Some(GameId(2))).unwrap().len(), 1);
        resolve(&conn, a, "keep_mine", clock.now()).unwrap();
        assert!(open_for_line(&conn, &line).unwrap().is_none());
        assert_eq!(
            get(&conn, a).unwrap().resolution.as_deref(),
            Some("keep_mine")
        );
        // A new detection after resolution opens a new row.
        let d = store(
            &conn,
            &line,
            ConflictContext::SessionEnd,
            None,
            &side,
            clock.now(),
        )
        .unwrap();
        assert_ne!(d, a);
    }
}
