//! Offline intents for favourites (design 02 §2.9, 03 §3.16).
//!
//! A local change is applied to the mirror at once and recorded in
//! `pending_intent`; intents are replayed in order when the server is
//! reachable. The server stays the truth: a refresh replaces the mirror's
//! membership with the server's, then pending intents are laid over it again
//! so the user's unsent changes stay visible.

use rd_model::ServerId;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::mirror;
use crate::now;

/// `pending_intent.kind` of a favourite change.
pub(crate) const KIND_FAVORITE: &str = "favorite";

/// Payload of a favourite intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FavoriteIntent {
    pub game_id: i64,
    pub favorite: bool,
}

/// One pending intent this crate replays.
#[derive(Debug, Clone)]
pub(crate) struct PendingIntent {
    pub id: i64,
    pub favorite: FavoriteIntent,
}

/// Apply a favourite change to the mirror and record it as an intent,
/// replacing any unsent favourite intent for the same game (only the latest
/// matters). Returns the intent id.
pub(crate) fn record_favorite(
    conn: &Connection,
    server: ServerId,
    intent: FavoriteIntent,
) -> rusqlite::Result<i64> {
    mirror::set_local_favorite(conn, server, intent.game_id, intent.favorite)?;
    conn.execute(
        "DELETE FROM pending_intent
         WHERE server_id = ?1 AND kind = ?2 AND json_extract(payload, '$.game_id') = ?3",
        params![server.0, KIND_FAVORITE, intent.game_id],
    )?;
    conn.execute(
        "INSERT INTO pending_intent (server_id, kind, payload, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![
            server.0,
            KIND_FAVORITE,
            serde_json::to_string(&intent).unwrap_or_default(),
            now()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// The favourite intents waiting to be sent, oldest first. Intents of other
/// kinds (owned by other crates) are left alone.
pub(crate) fn pending(conn: &Connection, server: ServerId) -> rusqlite::Result<Vec<PendingIntent>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, payload FROM pending_intent WHERE server_id = ?1 AND kind = ?2 ORDER BY id",
    )?;
    let rows = stmt
        .query_map(params![server.0, KIND_FAVORITE], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut out = Vec::with_capacity(rows.len());
    for (id, payload) in rows {
        match serde_json::from_str(&payload) {
            Ok(favorite) => out.push(PendingIntent { id, favorite }),
            Err(e) => {
                tracing::warn!(id, error = %e, "dropping an unreadable favourite intent");
                delete(conn, id)?;
            }
        }
    }
    Ok(out)
}

pub(crate) fn delete(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM pending_intent WHERE id = ?1", params![id])?;
    Ok(())
}

pub(crate) fn note_failure(conn: &Connection, id: i64, error: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE pending_intent SET attempts = attempts + 1, last_error = ?2 WHERE id = ?1",
        params![id, error],
    )?;
    Ok(())
}

/// Lay the pending favourite intents over the mirror again (after the
/// server's membership replaced it).
pub(crate) fn overlay(conn: &Connection, server: ServerId) -> rusqlite::Result<()> {
    for intent in pending(conn, server)? {
        mirror::set_local_favorite(
            conn,
            server,
            intent.favorite.game_id,
            intent.favorite.favorite,
        )?;
    }
    Ok(())
}
