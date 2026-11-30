//! The ledger (design 03 §3.7): what this device and the server last agreed on,
//! per line. It moves **only** on confirmed transfers (§3.2 rule 7): after an
//! upload succeeded, after a download was written, re-hashed and acknowledged,
//! or when both sides were seen to hold the same bytes. A plain fetch never
//! moves it. Only [`record_agreement`] writes it; callers invoke it at exactly
//! those points.

use chrono::{DateTime, Utc};
use rd_db::rusqlite::{self, Connection, OptionalExtension, params};

use crate::clock::{db_time, parse_db_time};
use crate::error::Result;
use crate::vault::LineKey;

/// `sync_ledger.kind` for battery saves; states use `state:<name>`.
pub const KIND_SAVE: &str = "save";

/// Which server API the line is tracked through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerKind {
    /// RomM 5.4 `/api/saves` slots.
    Slot,
    /// RomM 5.5 channels and snapshots.
    Channel,
}

impl ServerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Slot => "slot",
            Self::Channel => "channel",
        }
    }
    fn parse(s: &str) -> Self {
        if s == "channel" {
            Self::Channel
        } else {
            Self::Slot
        }
    }
}

/// One ledger row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    pub server_kind: ServerKind,
    /// Server save id (5.4) or channel id (5.5).
    pub server_ref: Option<String>,
    /// A: what this device had when it last agreed with the server.
    pub agreed_local_hash: String,
    /// B (5.4): the server's hash at that moment. On 5.5 the hash of the save
    /// in the held snapshot.
    pub agreed_server_hash: Option<String>,
    /// B (5.5): the snapshot this device holds.
    pub held_snapshot_id: Option<String>,
    /// Display only.
    pub agreed_at: DateTime<Utc>,
}

impl LedgerEntry {
    /// The server marker B compares against S: the held snapshot on 5.5, the
    /// agreed server hash on 5.4.
    pub fn server_marker(&self) -> Option<&str> {
        match self.server_kind {
            ServerKind::Channel => self.held_snapshot_id.as_deref(),
            ServerKind::Slot => self.agreed_server_hash.as_deref(),
        }
    }
}

/// Read the ledger row of a line.
pub fn get(conn: &Connection, line: &LineKey, kind: &str) -> Result<Option<LedgerEntry>> {
    Ok(conn
        .query_row(
            "SELECT server_kind, server_ref, agreed_local_hash, agreed_server_hash, held_snapshot_id, agreed_at
             FROM sync_ledger
             WHERE server_id = ?1 AND game_id = ?2 AND slot = ?3 AND emulator = ?4 AND ext = ?5 AND kind = ?6
               AND agreed_local_hash IS NOT NULL",
            params![
                line.server_id.0,
                line.game_id.0,
                line.slot,
                line.lineage.emulator,
                line.lineage.ext,
                kind
            ],
            |r| {
                Ok(LedgerEntry {
                    server_kind: ServerKind::parse(&r.get::<_, String>(0)?),
                    server_ref: r.get(1)?,
                    agreed_local_hash: r.get(2)?,
                    agreed_server_hash: r.get(3)?,
                    held_snapshot_id: r.get(4)?,
                    agreed_at: parse_db_time(&r.get::<_, Option<String>>(5)?.unwrap_or_default()),
                })
            },
        )
        .optional()?)
}

/// Record that this device and the server agree. Call only on a confirmed
/// transfer or an observed equality (see the module docs).
pub fn record_agreement(
    conn: &Connection,
    line: &LineKey,
    kind: &str,
    entry: &LedgerEntry,
) -> Result<()> {
    conn.execute(
        "INSERT INTO sync_ledger (server_id, game_id, slot, emulator, ext, kind, server_kind, server_ref,
             agreed_local_hash, agreed_server_hash, held_snapshot_id, agreed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
         ON CONFLICT(server_id, game_id, slot, emulator, ext, kind) DO UPDATE SET
             server_kind = excluded.server_kind, server_ref = excluded.server_ref,
             agreed_local_hash = excluded.agreed_local_hash, agreed_server_hash = excluded.agreed_server_hash,
             held_snapshot_id = excluded.held_snapshot_id, agreed_at = excluded.agreed_at",
        params![
            line.server_id.0,
            line.game_id.0,
            line.slot,
            line.lineage.emulator,
            line.lineage.ext,
            kind,
            entry.server_kind.as_str(),
            entry.server_ref,
            entry.agreed_local_hash,
            entry.agreed_server_hash,
            entry.held_snapshot_id,
            db_time(entry.agreed_at),
        ],
    )?;
    Ok(())
}

/// Forget the line's agreement (the server deleted the line and this device
/// followed). Also a confirmed outcome, never a guess.
pub fn forget(conn: &Connection, line: &LineKey, kind: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM sync_ledger
         WHERE server_id = ?1 AND game_id = ?2 AND slot = ?3 AND emulator = ?4 AND ext = ?5 AND kind = ?6",
        params![
            line.server_id.0,
            line.game_id.0,
            line.slot,
            line.lineage.emulator,
            line.lineage.ext,
            kind
        ],
    )?;
    Ok(())
}

/// All ledger rows of a game, for diagnostics.
pub fn count_for_game(conn: &Connection, line: &LineKey) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT count(*) FROM sync_ledger WHERE server_id = ?1 AND game_id = ?2",
        params![line.server_id.0, line.game_id.0],
        |r| r.get(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{Clock, TickingClock};
    use rd_model::{GameId, Lineage, ServerId};

    #[test]
    fn round_trip_update_and_forget() {
        let conn = rd_db::open_in_memory().unwrap();
        let clock = TickingClock::seconds();
        let line = LineKey::new(
            ServerId(1),
            GameId(3),
            "autosave",
            Lineage {
                emulator: "mgba".into(),
                ext: "srm".into(),
            },
        );
        assert_eq!(get(&conn, &line, KIND_SAVE).unwrap(), None);
        let mut e = LedgerEntry {
            server_kind: ServerKind::Slot,
            server_ref: Some("10".into()),
            agreed_local_hash: "aa".into(),
            agreed_server_hash: Some("aa".into()),
            held_snapshot_id: None,
            agreed_at: crate::clock::whole_seconds(clock.now()),
        };
        record_agreement(&conn, &line, KIND_SAVE, &e).unwrap();
        assert_eq!(get(&conn, &line, KIND_SAVE).unwrap().as_ref(), Some(&e));
        assert_eq!(e.server_marker(), Some("aa"));
        e.agreed_local_hash = "bb".into();
        e.agreed_server_hash = Some("bb".into());
        record_agreement(&conn, &line, KIND_SAVE, &e).unwrap();
        assert_eq!(
            get(&conn, &line, KIND_SAVE)
                .unwrap()
                .unwrap()
                .agreed_local_hash,
            "bb"
        );
        assert_eq!(count_for_game(&conn, &line).unwrap(), 1);
        forget(&conn, &line, KIND_SAVE).unwrap();
        assert_eq!(get(&conn, &line, KIND_SAVE).unwrap(), None);
    }
}
