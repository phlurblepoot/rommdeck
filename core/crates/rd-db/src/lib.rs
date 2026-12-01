//! SQLite schema, migrations and connection handling for RommDeck's local database.
//!
//! Migrations are forward-only and numbered (`migrations/NNNN_name.sql`). The
//! database is never wiped: opening a database whose schema is newer than this
//! build understands is an error, and the data is left untouched (design 01 §1.5).
//!
//! Adding a migration: append a new `(version, sql)` entry to [`MIGRATIONS`]
//! with a higher number. Never edit a migration that has shipped. Numbers are
//! reserved per change, so a branch may skip one that another branch adds
//! (for example 1 and 3 without 2): versions only have to increase.

use std::path::Path;

use rusqlite::Connection;

pub use rusqlite;

/// Every migration, in increasing version order. The number is the schema
/// version it produces; gaps are allowed (see the module docs).
pub const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("../migrations/0001_init.sql")),
    (2, include_str!("../migrations/0002_sync.sql")),
    (3, include_str!("../migrations/0003_emu.sql")),
    (4, include_str!("../migrations/0004_library.sql")),
    (5, include_str!("../migrations/0005_home.sql")),
];

/// The schema version this build writes.
pub const SCHEMA_VERSION: u32 = MIGRATIONS[MIGRATIONS.len() - 1].0;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error(
        "the database was created by a newer RommDeck (schema {found}, this build understands up to {supported}); \
         update RommDeck. Your data has not been changed."
    )]
    TooNew { found: u32, supported: u32 },
}

pub type Result<T> = std::result::Result<T, DbError>;

/// Open (or create) the database at `path`, apply pending migrations and set pragmas.
pub fn open(path: impl AsRef<Path>) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    configure(&conn)?;
    migrate(&mut conn)?;
    Ok(conn)
}

/// An in-memory database with the full schema, for tests.
pub fn open_in_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 5_000)?;
    Ok(())
}

/// Apply every migration newer than the database's `user_version`, each in its own transaction.
pub fn migrate(conn: &mut Connection) -> Result<()> {
    let current: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > SCHEMA_VERSION {
        return Err(DbError::TooNew {
            found: current,
            supported: SCHEMA_VERSION,
        });
    }
    for (version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > current) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
        tracing::info!(version, "applied database migration");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_database_reaches_latest_schema() {
        let conn = open_in_memory().unwrap();
        let v: u32 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        let tables: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            tables > 15,
            "expected the full schema, found {tables} tables"
        );
    }

    #[test]
    fn newer_schema_is_refused_without_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        {
            let conn = open(&path).unwrap();
            conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
                .unwrap();
        }
        match open(&path) {
            Err(DbError::TooNew { found, supported }) => {
                assert_eq!(found, SCHEMA_VERSION + 1);
                assert_eq!(supported, SCHEMA_VERSION);
            }
            other => panic!("expected TooNew, got {other:?}"),
        }
    }

    #[test]
    fn migration_versions_increase() {
        assert!(
            MIGRATIONS.windows(2).all(|w| w[0].0 < w[1].0),
            "migration versions must be strictly increasing"
        );
    }

    #[test]
    fn migrate_is_idempotent() {
        let mut conn = open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        migrate(&mut conn).unwrap();
    }

    #[test]
    fn only_one_head_per_save_line() {
        let conn = open_in_memory().unwrap();
        let insert = "INSERT INTO save_version (server_id, game_id, slot, emulator, ext, content_hash, identity_hash, size, blob_path, created_at, source, is_head)
                      VALUES (1, 1, 'autosave', 'snes9x', 'srm', ?1, ?1, 8, 'x', '2026-01-01T00:00:00Z', 'session', 1)";
        conn.execute(insert, ["a"]).unwrap();
        assert!(
            conn.execute(insert, ["b"]).is_err(),
            "a second head in the same line must be rejected"
        );
    }
}
