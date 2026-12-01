//! The save vault (design 03 §3.6): a content-addressed blob store under the
//! vault directory, plus the `save_version` table.
//!
//! * Blobs live at `blobs/<first two hex chars>/<content hash>`, written
//!   atomically and verified when read. Several versions may share a blob.
//! * Exactly one version per line (game, slot, lineage) is the **head**: the
//!   version that should be on disk. The database enforces it with a partial
//!   unique index.
//! * Versions are ordered by row id, never by time: device clocks never decide.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rd_db::rusqlite::{self, Connection, OptionalExtension, Row, params};
use rd_model::{GameId, Lineage, SaveSource, SaveVersionId, ServerId};

use crate::clock::{db_time, parse_db_time};
use crate::error::{Result, SyncError};
use crate::hash;
use crate::history::{Retention, RetentionFacts, retention};
use crate::unit::UnitBytes;

/// One save line: (game, slot, lineage) on one server.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LineKey {
    pub server_id: ServerId,
    pub game_id: GameId,
    pub slot: String,
    pub lineage: Lineage,
}

impl LineKey {
    pub fn new(
        server_id: ServerId,
        game_id: GameId,
        slot: impl Into<String>,
        lineage: Lineage,
    ) -> Self {
        Self {
            server_id,
            game_id,
            slot: slot.into(),
            lineage,
        }
    }

    /// The same game and lineage in another slot.
    pub fn with_slot(&self, slot: impl Into<String>) -> Self {
        Self {
            slot: slot.into(),
            ..self.clone()
        }
    }
}

pub fn source_str(s: SaveSource) -> &'static str {
    match s {
        SaveSource::Session => "session",
        SaveSource::Download => "download",
        SaveSource::Adopted => "adopted",
        SaveSource::Restore => "restore",
        SaveSource::Import => "import",
    }
}

pub fn parse_source(s: &str) -> SaveSource {
    match s {
        "session" => SaveSource::Session,
        "download" => SaveSource::Download,
        "restore" => SaveSource::Restore,
        "import" => SaveSource::Import,
        _ => SaveSource::Adopted,
    }
}

/// A row of `save_version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveVersion {
    pub id: SaveVersionId,
    pub line: LineKey,
    pub content_hash: String,
    pub identity_hash: String,
    pub size: u64,
    /// Relative to the vault directory.
    pub blob_path: String,
    /// Shown to the user; never used to decide.
    pub created_at: DateTime<Utc>,
    pub source: SaveSource,
    pub origin_device: Option<String>,
    /// The `play_session` that produced it, if any.
    pub session_id: Option<i64>,
    /// Not yet confirmed on the server.
    pub dirty: bool,
    pub pinned: bool,
    pub is_head: bool,
    /// Server save id (5.4) or snapshot id (5.5), once known.
    pub server_ref: Option<String>,
    pub note: Option<String>,
    /// The version this one was derived from on this device.
    pub parent_id: Option<SaveVersionId>,
}

const COLS: &str = "id, server_id, game_id, slot, emulator, ext, content_hash, identity_hash, size, blob_path, \
                    created_at, source, origin_device, session_id, dirty, pinned, is_head, server_ref, note, parent_id";

fn from_row(r: &Row<'_>) -> rusqlite::Result<SaveVersion> {
    Ok(SaveVersion {
        id: SaveVersionId(r.get(0)?),
        line: LineKey {
            server_id: ServerId(r.get(1)?),
            game_id: GameId(r.get(2)?),
            slot: r.get(3)?,
            lineage: Lineage {
                emulator: r.get(4)?,
                ext: r.get(5)?,
            },
        },
        content_hash: r.get(6)?,
        identity_hash: r.get(7)?,
        size: r.get::<_, i64>(8)? as u64,
        blob_path: r.get(9)?,
        created_at: parse_db_time(&r.get::<_, String>(10)?),
        source: parse_source(&r.get::<_, String>(11)?),
        origin_device: r.get(12)?,
        session_id: r.get(13)?,
        dirty: r.get(14)?,
        pinned: r.get(15)?,
        is_head: r.get(16)?,
        server_ref: r.get(17)?,
        note: r.get(18)?,
        parent_id: r.get::<_, Option<i64>>(19)?.map(SaveVersionId),
    })
}

/// Metadata for a new version.
#[derive(Debug, Clone)]
pub struct NewVersion {
    pub source: SaveSource,
    pub created_at: DateTime<Utc>,
    pub origin_device: Option<String>,
    pub session_id: Option<i64>,
    pub dirty: bool,
    pub parent_id: Option<SaveVersionId>,
    pub server_ref: Option<String>,
    pub note: Option<String>,
    /// Make it the line's head.
    pub head: bool,
}

/// The content-addressed blob store.
#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn blob_rel(content_hash: &str) -> String {
        let prefix = content_hash.get(..2).unwrap_or("xx");
        format!("blobs/{prefix}/{content_hash}")
    }

    /// Store a unit's bytes; returns the blob's path relative to the vault.
    /// Idempotent: a blob already present is kept.
    pub fn put_blob(&self, unit: &UnitBytes) -> Result<String> {
        if hash::content_hash(&unit.bytes) != unit.content_hash {
            return Err(SyncError::HashMismatch {
                expected: unit.content_hash.clone(),
                actual: hash::content_hash(&unit.bytes),
            });
        }
        let rel = Self::blob_rel(&unit.content_hash);
        let path = self.root.join(&rel);
        if path.exists() {
            return Ok(rel);
        }
        let dir = path.parent().expect("blob has a parent");
        fs::create_dir_all(dir)?;
        let tmp = dir.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(&unit.bytes)?;
            f.sync_all()?;
        }
        if let Err(e) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            return Err(e.into());
        }
        Ok(rel)
    }

    /// Read a blob and check it still hashes to `content_hash`.
    pub fn read_blob(&self, rel: &str, content_hash: &str) -> Result<UnitBytes> {
        let bytes = fs::read(self.root.join(rel)).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                SyncError::MissingBlob(rel.to_owned())
            } else {
                e.into()
            }
        })?;
        let actual = hash::content_hash(&bytes);
        if actual != content_hash {
            return Err(SyncError::HashMismatch {
                expected: content_hash.to_owned(),
                actual,
            });
        }
        Ok(UnitBytes {
            bytes,
            content_hash: actual,
        })
    }

    /// The bytes of a version.
    pub fn load(&self, v: &SaveVersion) -> Result<UnitBytes> {
        self.read_blob(&v.blob_path, &v.content_hash)
    }

    /// Store `unit` as a new version of `line`.
    pub fn insert(
        &self,
        conn: &Connection,
        line: &LineKey,
        unit: &UnitBytes,
        meta: &NewVersion,
    ) -> Result<SaveVersion> {
        let blob = self.put_blob(unit)?;
        let tx = conn.unchecked_transaction()?;
        if meta.head {
            clear_head_in(&tx, line)?;
        }
        tx.execute(
            "INSERT INTO save_version (server_id, game_id, slot, emulator, ext, content_hash, identity_hash, size,
                 blob_path, created_at, source, origin_device, session_id, dirty, pinned, is_head, server_ref, note, parent_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 0, ?14, ?15, ?16, ?17)",
            params![
                line.server_id.0,
                line.game_id.0,
                line.slot,
                line.lineage.emulator,
                line.lineage.ext,
                unit.content_hash,
                unit.size() as i64,
                blob,
                db_time(meta.created_at),
                source_str(meta.source),
                meta.origin_device,
                meta.session_id,
                meta.dirty,
                meta.head,
                meta.server_ref,
                meta.note,
                meta.parent_id.map(|p| p.0),
            ],
        )?;
        let id = SaveVersionId(tx.last_insert_rowid());
        tx.commit()?;
        get(conn, id)?.ok_or_else(|| SyncError::NotFound(format!("save version {id}")))
    }

    /// Prune `line` per design 03 §3.6: keep the newest `keep` versions plus
    /// the head and every dirty, pinned and open-conflict version. Blobs no
    /// longer referenced by any version are deleted. Returns the pruned ids.
    pub fn prune(
        &self,
        conn: &Connection,
        line: &LineKey,
        keep: usize,
    ) -> Result<Vec<SaveVersionId>> {
        let all = history(conn, line)?; // newest first
        let in_conflict: Vec<i64> = open_conflict_versions(conn, line.server_id, line.game_id)?
            .into_iter()
            .map(|id| id.0)
            .collect();
        let facts: Vec<RetentionFacts> = all
            .iter()
            .map(|v| RetentionFacts::of(v, in_conflict.contains(&v.id.0)))
            .collect();
        let doomed: Vec<&SaveVersion> = all
            .iter()
            .zip(retention(&facts, keep))
            .filter(|(_, r)| *r == Retention::Prunable)
            .map(|(v, _)| v)
            .collect();
        let tx = conn.unchecked_transaction()?;
        for v in &doomed {
            // Resolved conflicts keep their history row but lose the link.
            tx.execute(
                "UPDATE pending_conflict SET local_version_id = NULL WHERE local_version_id = ?1",
                [v.id.0],
            )?;
            tx.execute(
                "UPDATE save_version SET parent_id = NULL WHERE parent_id = ?1",
                [v.id.0],
            )?;
            tx.execute("DELETE FROM save_version WHERE id = ?1", [v.id.0])?;
        }
        tx.commit()?;
        for v in &doomed {
            let still_used: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM save_version WHERE blob_path = ?1)",
                [&v.blob_path],
                |r| r.get(0),
            )?;
            if !still_used {
                let _ = fs::remove_file(self.root.join(&v.blob_path));
            }
        }
        Ok(doomed.iter().map(|v| v.id).collect())
    }
}

fn clear_head_in(conn: &Connection, line: &LineKey) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE save_version SET is_head = 0
         WHERE server_id = ?1 AND game_id = ?2 AND slot = ?3 AND emulator = ?4 AND ext = ?5 AND is_head = 1",
        params![
            line.server_id.0,
            line.game_id.0,
            line.slot,
            line.lineage.emulator,
            line.lineage.ext
        ],
    )?;
    Ok(())
}

/// Versions of a game that an open conflict holds (retention keeps them).
pub fn open_conflict_versions(
    conn: &Connection,
    server_id: ServerId,
    game_id: GameId,
) -> Result<Vec<SaveVersionId>> {
    let mut stmt = conn.prepare(
        "SELECT local_version_id FROM pending_conflict
         WHERE resolved_at IS NULL AND local_version_id IS NOT NULL
           AND server_id = ?1 AND game_id = ?2",
    )?;
    let ids = stmt
        .query_map(params![server_id.0, game_id.0], |r| {
            Ok(SaveVersionId(r.get(0)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// One version by id.
pub fn get(conn: &Connection, id: SaveVersionId) -> Result<Option<SaveVersion>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLS} FROM save_version WHERE id = ?1"),
            [id.0],
            from_row,
        )
        .optional()?)
}

/// The line's head, if any.
pub fn head(conn: &Connection, line: &LineKey) -> Result<Option<SaveVersion>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLS} FROM save_version
                 WHERE server_id = ?1 AND game_id = ?2 AND slot = ?3 AND emulator = ?4 AND ext = ?5 AND is_head = 1"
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

/// Make `id` the head of its line (exactly one head per line).
pub fn set_head(conn: &Connection, id: SaveVersionId) -> Result<SaveVersion> {
    let v = get(conn, id)?.ok_or_else(|| SyncError::NotFound(format!("save version {id}")))?;
    let tx = conn.unchecked_transaction()?;
    clear_head_in(&tx, &v.line)?;
    tx.execute("UPDATE save_version SET is_head = 1 WHERE id = ?1", [id.0])?;
    tx.commit()?;
    Ok(SaveVersion { is_head: true, ..v })
}

/// The line has no head: nothing should be on disk (after following a deletion).
pub fn clear_head(conn: &Connection, line: &LineKey) -> Result<()> {
    clear_head_in(conn, line)?;
    Ok(())
}

/// Every version of the line, newest first.
pub fn history(conn: &Connection, line: &LineKey) -> Result<Vec<SaveVersion>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM save_version
         WHERE server_id = ?1 AND game_id = ?2 AND slot = ?3 AND emulator = ?4 AND ext = ?5
         ORDER BY id DESC"
    ))?;
    let rows = stmt
        .query_map(
            params![
                line.server_id.0,
                line.game_id.0,
                line.slot,
                line.lineage.emulator,
                line.lineage.ext
            ],
            from_row,
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Every version of every line of a game, newest first.
pub fn game_history(
    conn: &Connection,
    server_id: ServerId,
    game_id: GameId,
) -> Result<Vec<SaveVersion>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM save_version WHERE server_id = ?1 AND game_id = ?2 ORDER BY id DESC"
    ))?;
    let rows = stmt
        .query_map(params![server_id.0, game_id.0], from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// The newest version of the line with this content hash.
pub fn find_by_hash(
    conn: &Connection,
    line: &LineKey,
    content_hash: &str,
) -> Result<Option<SaveVersion>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLS} FROM save_version
                 WHERE server_id = ?1 AND game_id = ?2 AND slot = ?3 AND emulator = ?4 AND ext = ?5
                   AND content_hash = ?6
                 ORDER BY id DESC LIMIT 1"
            ),
            params![
                line.server_id.0,
                line.game_id.0,
                line.slot,
                line.lineage.emulator,
                line.lineage.ext,
                content_hash
            ],
            from_row,
        )
        .optional()?)
}

/// A version written during a session that is newer than `than`, with this hash.
pub fn newer_session_version(
    conn: &Connection,
    line: &LineKey,
    content_hash: &str,
    than: SaveVersionId,
) -> Result<Option<SaveVersion>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLS} FROM save_version
                 WHERE server_id = ?1 AND game_id = ?2 AND slot = ?3 AND emulator = ?4 AND ext = ?5
                   AND content_hash = ?6 AND source = 'session' AND id > ?7
                 ORDER BY id DESC LIMIT 1"
            ),
            params![
                line.server_id.0,
                line.game_id.0,
                line.slot,
                line.lineage.emulator,
                line.lineage.ext,
                content_hash,
                than.0
            ],
            from_row,
        )
        .optional()?)
}

/// Pin or unpin a version: pinned versions are kept forever.
pub fn set_pinned(conn: &Connection, id: SaveVersionId, pinned: bool) -> Result<()> {
    let n = conn.execute(
        "UPDATE save_version SET pinned = ?2 WHERE id = ?1",
        params![id.0, pinned],
    )?;
    if n == 0 {
        return Err(SyncError::NotFound(format!("save version {id}")));
    }
    Ok(())
}

/// The server confirmed version `id` (an upload succeeded): it is clean, and so
/// is every dirty ancestor it supersedes on this device (the progress it
/// contains). Versions in an open conflict stay as they are.
pub fn mark_confirmed(
    conn: &Connection,
    id: SaveVersionId,
    server_ref: Option<&str>,
) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE save_version SET dirty = 0, server_ref = COALESCE(?2, server_ref) WHERE id = ?1",
        params![id.0, server_ref],
    )?;
    let mut cursor: Option<i64> = tx.query_row(
        "SELECT parent_id FROM save_version WHERE id = ?1",
        [id.0],
        |r| r.get(0),
    )?;
    let mut guard = 0;
    while let Some(pid) = cursor {
        guard += 1;
        if guard > 100_000 {
            break;
        }
        let row: Option<(bool, Option<i64>)> = tx
            .query_row(
                "SELECT dirty, parent_id FROM save_version WHERE id = ?1",
                [pid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((dirty, parent)) = row else { break };
        if !dirty {
            break;
        }
        let in_conflict: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pending_conflict WHERE resolved_at IS NULL AND local_version_id = ?1)",
            [pid],
            |r| r.get(0),
        )?;
        if in_conflict {
            break;
        }
        tx.execute("UPDATE save_version SET dirty = 0 WHERE id = ?1", [pid])?;
        cursor = parent;
    }
    tx.commit()?;
    Ok(())
}

/// Mark one version clean without touching its ancestors (its bytes reached
/// the server some other way, e.g. as a "Keep both" copy).
pub fn mark_clean(conn: &Connection, id: SaveVersionId) -> Result<()> {
    conn.execute("UPDATE save_version SET dirty = 0 WHERE id = ?1", [id.0])?;
    Ok(())
}

pub fn set_server_ref(conn: &Connection, id: SaveVersionId, server_ref: &str) -> Result<()> {
    conn.execute(
        "UPDATE save_version SET server_ref = ?2 WHERE id = ?1",
        params![id.0, server_ref],
    )?;
    Ok(())
}

/// Every line of a game that has versions in the vault.
pub fn lines_of_game(
    conn: &Connection,
    server_id: ServerId,
    game_id: GameId,
) -> Result<Vec<LineKey>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT slot, emulator, ext FROM save_version WHERE server_id = ?1 AND game_id = ?2 ORDER BY slot",
    )?;
    let rows = stmt
        .query_map(params![server_id.0, game_id.0], |r| {
            Ok(LineKey {
                server_id,
                game_id,
                slot: r.get(0)?,
                lineage: Lineage {
                    emulator: r.get(1)?,
                    ext: r.get(2)?,
                },
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Games with a dirty head: local progress not yet on the server.
pub fn games_with_dirty_head(conn: &Connection, server_id: ServerId) -> Result<Vec<GameId>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT game_id FROM save_version WHERE server_id = ?1 AND is_head = 1 AND dirty = 1 ORDER BY game_id",
    )?;
    let rows = stmt
        .query_map([server_id.0], |r| Ok(GameId(r.get(0)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::{Clock, TickingClock};

    fn line() -> LineKey {
        LineKey::new(
            ServerId(1),
            GameId(7),
            "autosave",
            Lineage {
                emulator: "snes9x".into(),
                ext: "srm".into(),
            },
        )
    }

    fn unit(b: &[u8]) -> UnitBytes {
        UnitBytes {
            bytes: b.to_vec(),
            content_hash: hash::content_hash(b),
        }
    }

    fn meta(
        clock: &TickingClock,
        dirty: bool,
        head: bool,
        parent: Option<SaveVersionId>,
    ) -> NewVersion {
        NewVersion {
            source: SaveSource::Session,
            created_at: clock.now(),
            origin_device: Some("dev".into()),
            session_id: None,
            dirty,
            parent_id: parent,
            server_ref: None,
            note: None,
            head,
        }
    }

    #[test]
    fn blobs_are_content_addressed_and_verified() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::new(dir.path());
        let u = unit(b"hello");
        let rel = vault.put_blob(&u).unwrap();
        assert_eq!(
            rel,
            format!("blobs/{}/{}", &u.content_hash[..2], u.content_hash)
        );
        assert_eq!(vault.put_blob(&u).unwrap(), rel, "idempotent");
        assert_eq!(vault.read_blob(&rel, &u.content_hash).unwrap(), u);
        // Corruption is detected on read.
        fs::write(dir.path().join(&rel), b"tampered").unwrap();
        assert!(matches!(
            vault.read_blob(&rel, &u.content_hash),
            Err(SyncError::HashMismatch { .. })
        ));
    }

    #[test]
    fn exactly_one_head_per_line() {
        let dir = tempfile::tempdir().unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        let vault = Vault::new(dir.path());
        let clock = TickingClock::seconds();
        let l = line();
        let a = vault
            .insert(&conn, &l, &unit(b"a"), &meta(&clock, true, true, None))
            .unwrap();
        let b = vault
            .insert(
                &conn,
                &l,
                &unit(b"b"),
                &meta(&clock, true, true, Some(a.id)),
            )
            .unwrap();
        assert_eq!(head(&conn, &l).unwrap().unwrap().id, b.id);
        set_head(&conn, a.id).unwrap();
        assert_eq!(head(&conn, &l).unwrap().unwrap().id, a.id);
        let heads = history(&conn, &l)
            .unwrap()
            .iter()
            .filter(|v| v.is_head)
            .count();
        assert_eq!(heads, 1);
        // Another slot is another line with its own head.
        let other = l.with_slot("hardcore");
        vault
            .insert(&conn, &other, &unit(b"c"), &meta(&clock, true, true, None))
            .unwrap();
        assert_eq!(head(&conn, &l).unwrap().unwrap().id, a.id);
        clear_head(&conn, &l).unwrap();
        assert!(head(&conn, &l).unwrap().is_none());
    }

    #[test]
    fn history_pin_and_confirm_ancestors() {
        let dir = tempfile::tempdir().unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        let vault = Vault::new(dir.path());
        let clock = TickingClock::seconds();
        let l = line();
        let v1 = vault
            .insert(&conn, &l, &unit(b"1"), &meta(&clock, false, true, None))
            .unwrap();
        let v2 = vault
            .insert(
                &conn,
                &l,
                &unit(b"2"),
                &meta(&clock, true, false, Some(v1.id)),
            )
            .unwrap();
        // An unrelated dirty version (e.g. a conflict loser) is not an ancestor.
        let stray = vault
            .insert(
                &conn,
                &l,
                &unit(b"x"),
                &meta(&clock, true, false, Some(v1.id)),
            )
            .unwrap();
        let v3 = vault
            .insert(
                &conn,
                &l,
                &unit(b"3"),
                &meta(&clock, true, true, Some(v2.id)),
            )
            .unwrap();
        let ids: Vec<_> = history(&conn, &l).unwrap().iter().map(|v| v.id).collect();
        assert_eq!(ids, vec![v3.id, stray.id, v2.id, v1.id]);
        mark_confirmed(&conn, v3.id, Some("42")).unwrap();
        let v3r = get(&conn, v3.id).unwrap().unwrap();
        assert!(!v3r.dirty);
        assert_eq!(v3r.server_ref.as_deref(), Some("42"));
        assert!(
            !get(&conn, v2.id).unwrap().unwrap().dirty,
            "superseded ancestor is confirmed"
        );
        assert!(
            get(&conn, stray.id).unwrap().unwrap().dirty,
            "a non-ancestor stays dirty"
        );
        set_pinned(&conn, v1.id, true).unwrap();
        assert!(get(&conn, v1.id).unwrap().unwrap().pinned);
        assert_eq!(
            find_by_hash(&conn, &l, &hash::md5_hex(b"2"))
                .unwrap()
                .unwrap()
                .id,
            v2.id
        );
    }

    #[test]
    fn prune_keeps_last_n_plus_dirty_pinned_conflict_and_head() {
        let dir = tempfile::tempdir().unwrap();
        let conn = rd_db::open_in_memory().unwrap();
        let vault = Vault::new(dir.path());
        let clock = TickingClock::seconds();
        let l = line();
        let mut ids = Vec::new();
        for i in 0..8u8 {
            let dirty = i == 1;
            let v = vault
                .insert(
                    &conn,
                    &l,
                    &unit(&[i; 4]),
                    &meta(&clock, dirty, i == 7, None),
                )
                .unwrap();
            ids.push(v.id);
        }
        set_pinned(&conn, ids[0], true).unwrap();
        conn.execute(
            "INSERT INTO pending_conflict (server_id, game_id, slot, emulator, ext, context, local_version_id, detected_at)
             VALUES (1, 7, 'autosave', 'snes9x', 'srm', 'background', ?1, 'now')",
            [ids[2].0],
        )
        .unwrap();
        // A resolved conflict does not protect its version, but loses the link.
        conn.execute(
            "INSERT INTO pending_conflict (server_id, game_id, slot, emulator, ext, context, local_version_id, detected_at, resolved_at)
             VALUES (1, 7, 'autosave', 'snes9x', 'srm', 'background', ?1, 'now', 'now')",
            [ids[3].0],
        )
        .unwrap();
        let blob3 = get(&conn, ids[3]).unwrap().unwrap().blob_path;
        let pruned = vault.prune(&conn, &l, 3).unwrap();
        // Kept: newest 3 (5,6,7), pinned 0, dirty 1, open conflict 2.
        assert_eq!(pruned, vec![ids[4], ids[3]]);
        let left: Vec<_> = history(&conn, &l).unwrap().iter().map(|v| v.id).collect();
        assert_eq!(left, vec![ids[7], ids[6], ids[5], ids[2], ids[1], ids[0]]);
        assert!(
            !dir.path().join(blob3).exists(),
            "unreferenced blob deleted"
        );
    }
}
