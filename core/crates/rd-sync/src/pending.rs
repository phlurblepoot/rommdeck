//! `sync_pending`: games with sync work that could not finish. Drives the
//! "sync pending" badge, the Sync center and the 24-hour banner (§3.18), and
//! tells background reconcile what to retry.

use chrono::{DateTime, Utc};
use rd_db::rusqlite::{self, Connection, params};
use rd_model::{GameId, ServerId};

use crate::clock::{db_time, parse_db_time};
use crate::error::Result;

/// Why a game's sync is pending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingReason {
    /// The server did not answer (or not within the budget).
    Offline,
    /// The server answered with something RommDeck cannot act on; its state is
    /// unknown, so no server action was taken.
    ServerUnknown(String),
    /// 401: reconnect needed.
    Unauthorized,
    /// The save location cannot be read.
    Unreadable(String),
    UploadFailed(String),
    DownloadFailed(String),
    /// The download could not be written; the original was put back.
    WriteFailed(String),
    /// The game is (or may be) running; disk writes wait.
    Deferred,
    /// Another sync of this game held its lock past the budget.
    Busy,
    /// An open conflict waits for the user.
    Conflict,
    /// A local error (database, vault).
    Local(String),
}

impl PendingReason {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Offline => "offline",
            Self::ServerUnknown(_) => "server_unknown",
            Self::Unauthorized => "unauthorized",
            Self::Unreadable(_) => "unreadable",
            Self::UploadFailed(_) => "upload_failed",
            Self::DownloadFailed(_) => "download_failed",
            Self::WriteFailed(_) => "write_failed",
            Self::Deferred => "deferred",
            Self::Busy => "busy",
            Self::Conflict => "conflict",
            Self::Local(_) => "local",
        }
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::ServerUnknown(d)
            | Self::Unreadable(d)
            | Self::UploadFailed(d)
            | Self::DownloadFailed(d)
            | Self::WriteFailed(d)
            | Self::Local(d) => Some(d),
            _ => None,
        }
    }
}

/// A row of `sync_pending`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingGame {
    pub game_id: GameId,
    pub reason: String,
    pub detail: Option<String>,
    pub since: DateTime<Utc>,
    pub attempts: i64,
}

pub fn mark(
    conn: &Connection,
    server_id: ServerId,
    game: GameId,
    reason: &PendingReason,
    now: DateTime<Utc>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO sync_pending (server_id, game_id, reason, detail, since, attempts, last_attempt_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 1, ?5)
         ON CONFLICT(server_id, game_id) DO UPDATE SET reason = excluded.reason, detail = excluded.detail,
             attempts = attempts + 1, last_attempt_at = excluded.last_attempt_at",
        params![server_id.0, game.0, reason.code(), reason.detail(), db_time(now)],
    )?;
    Ok(())
}

pub fn clear(conn: &Connection, server_id: ServerId, game: GameId) -> Result<()> {
    conn.execute(
        "DELETE FROM sync_pending WHERE server_id = ?1 AND game_id = ?2",
        params![server_id.0, game.0],
    )?;
    Ok(())
}

pub fn list(conn: &Connection, server_id: ServerId) -> Result<Vec<PendingGame>> {
    let mut stmt = conn.prepare(
        "SELECT game_id, reason, detail, since, attempts FROM sync_pending WHERE server_id = ?1 ORDER BY since, game_id",
    )?;
    let rows = stmt
        .query_map([server_id.0], |r| {
            Ok(PendingGame {
                game_id: GameId(r.get(0)?),
                reason: r.get(1)?,
                detail: r.get(2)?,
                since: parse_db_time(&r.get::<_, String>(3)?),
                attempts: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn get(conn: &Connection, server_id: ServerId, game: GameId) -> Result<Option<PendingGame>> {
    Ok(list(conn, server_id)?
        .into_iter()
        .find(|p| p.game_id == game))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{Clock, TickingClock};

    #[test]
    fn mark_keeps_the_first_time_and_counts_attempts() {
        let conn = rd_db::open_in_memory().unwrap();
        let clock = TickingClock::seconds();
        let first = clock.now();
        mark(
            &conn,
            ServerId(1),
            GameId(9),
            &PendingReason::Offline,
            first,
        )
        .unwrap();
        mark(
            &conn,
            ServerId(1),
            GameId(9),
            &PendingReason::UploadFailed("500".into()),
            clock.now(),
        )
        .unwrap();
        let p = get(&conn, ServerId(1), GameId(9)).unwrap().unwrap();
        assert_eq!(p.reason, "upload_failed");
        assert_eq!(p.detail.as_deref(), Some("500"));
        assert_eq!(p.since, crate::clock::parse_db_time(&db_time(first)));
        assert_eq!(p.attempts, 2);
        clear(&conn, ServerId(1), GameId(9)).unwrap();
        assert!(list(&conn, ServerId(1)).unwrap().is_empty());
    }
}
