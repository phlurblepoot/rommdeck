//! Device-local settings in the `setting` table (design 03 §3.17: these never
//! sync). Values are JSON.

use chrono::{SecondsFormat, Utc};
use rd_db::rusqlite::{Connection, OptionalExtension, params};
use rd_model::{GameId, ServerId};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::Result;

/// The random UUID that identifies this install to RomM
/// (`client_device_identifier`, design 02 §2.3).
pub const INSTALL_ID: &str = "install_id";
/// The device name shown in RomM, when the user changed it.
pub const DEVICE_NAME: &str = "device_name";

const LOCAL: &str = "local";

/// Whether a setting may later sync to the user's other devices (design 03
/// §3.17). Sync itself arrives in Milestone 4; the scope is recorded now so
/// that stored values are ready for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// This device only (hardware, accessibility, paths).
    Local,
    /// The user's choice, shared by their devices once sync exists.
    Synced,
}

impl Scope {
    fn as_str(self) -> &'static str {
        match self {
            Scope::Local => LOCAL,
            Scope::Synced => "synced",
        }
    }
}

pub fn get<T: DeserializeOwned>(conn: &Connection, key: &str) -> Result<Option<T>> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(raw.and_then(|v| match serde_json::from_str(&v) {
        Ok(v) => Some(v),
        Err(e) => {
            tracing::warn!(key, error = %e, "ignoring an unreadable setting");
            None
        }
    }))
}

pub fn set<T: Serialize>(conn: &Connection, key: &str, value: &T) -> Result<()> {
    let json = serde_json::to_string(value).map_err(|e| {
        crate::error::CoreError::Internal(format!("setting {key} cannot be stored: {e}"))
    })?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    conn.execute(
        "INSERT INTO setting (key, value, scope, updated_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, json, LOCAL, now],
    )?;
    Ok(())
}

/// Like [`set`], recording the setting's sync [`Scope`] too. The time only
/// changes when the value does, so that a later sync's last-writer-wins
/// merge (03 §3.17) sees real changes only.
pub fn set_scoped<T: Serialize>(
    conn: &Connection,
    key: &str,
    value: &T,
    scope: Scope,
) -> Result<()> {
    let json = serde_json::to_string(value).map_err(|e| {
        crate::error::CoreError::Internal(format!("setting {key} cannot be stored: {e}"))
    })?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    conn.execute(
        "INSERT INTO setting (key, value, scope, updated_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, scope = excluded.scope,
           updated_at = CASE WHEN setting.value = excluded.value
                             THEN setting.updated_at ELSE excluded.updated_at END",
        params![key, json, scope.as_str(), now],
    )?;
    Ok(())
}

/// Every setting whose key starts with `prefix`, as (key without the prefix,
/// value), in key order. Unreadable values are skipped with a warning.
pub fn get_prefixed<T: DeserializeOwned>(
    conn: &Connection,
    prefix: &str,
) -> Result<Vec<(String, T)>> {
    let mut stmt = conn.prepare(
        "SELECT key, value FROM setting WHERE substr(key, 1, length(?1)) = ?1 ORDER BY key",
    )?;
    let rows = stmt.query_map([prefix], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (key, raw) = row?;
        match serde_json::from_str(&raw) {
            Ok(v) => out.push((key[prefix.len()..].to_owned(), v)),
            Err(e) => tracing::warn!(key, error = %e, "ignoring an unreadable setting"),
        }
    }
    Ok(out)
}

/// Deletes every setting whose key starts with `prefix`.
pub fn delete_prefixed(conn: &Connection, prefix: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM setting WHERE substr(key, 1, length(?1)) = ?1",
        [prefix],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, key: &str) -> Result<()> {
    conn.execute("DELETE FROM setting WHERE key = ?1", [key])?;
    Ok(())
}

/// This install's stable UUID, created on first use.
pub fn install_id(conn: &Connection) -> Result<String> {
    if let Some(id) = get::<String>(conn, INSTALL_ID)?.filter(|s| !s.is_empty()) {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().to_string();
    set(conn, INSTALL_ID, &id)?;
    Ok(id)
}

fn slot_key(server: ServerId, game: GameId) -> String {
    format!("save_slot/{}/{}", server.0, game.0)
}

/// The save line a game plays on, when it is not `autosave` (a named
/// playthrough chosen by the user).
pub fn save_slot(conn: &Connection, server: ServerId, game: GameId) -> Result<Option<String>> {
    Ok(get::<String>(conn, &slot_key(server, game))?.filter(|s| !s.trim().is_empty()))
}

pub fn set_save_slot(
    conn: &Connection,
    server: ServerId,
    game: GameId,
    slot: Option<&str>,
) -> Result<()> {
    match slot.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => set(conn, &slot_key(server, game), &s),
        None => delete(conn, &slot_key(server, game)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_id_is_created_once() {
        let conn = rd_db::open_in_memory().unwrap();
        let a = install_id(&conn).unwrap();
        let b = install_id(&conn).unwrap();
        assert_eq!(a, b);
        assert!(uuid::Uuid::parse_str(&a).is_ok());
    }

    #[test]
    fn values_round_trip_and_delete() {
        let conn = rd_db::open_in_memory().unwrap();
        assert_eq!(get::<String>(&conn, DEVICE_NAME).unwrap(), None);
        set(&conn, DEVICE_NAME, &"Thor").unwrap();
        set(&conn, DEVICE_NAME, &"AYN Thor").unwrap();
        assert_eq!(
            get::<String>(&conn, DEVICE_NAME).unwrap().as_deref(),
            Some("AYN Thor")
        );
        delete(&conn, DEVICE_NAME).unwrap();
        assert_eq!(get::<String>(&conn, DEVICE_NAME).unwrap(), None);
    }

    fn scope_and_time(conn: &Connection, key: &str) -> (String, String) {
        conn.query_row(
            "SELECT scope, updated_at FROM setting WHERE key = ?1",
            [key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
    }

    #[test]
    fn scoped_values_record_their_scope_and_real_changes() {
        let conn = rd_db::open_in_memory().unwrap();
        set_scoped(&conn, "ui.x", &1, Scope::Synced).unwrap();
        let (scope, first) = scope_and_time(&conn, "ui.x");
        assert_eq!(scope, "synced");
        std::thread::sleep(std::time::Duration::from_millis(3));
        set_scoped(&conn, "ui.x", &1, Scope::Synced).unwrap();
        assert_eq!(
            scope_and_time(&conn, "ui.x").1,
            first,
            "same value, same time"
        );
        set_scoped(&conn, "ui.x", &2, Scope::Local).unwrap();
        let (scope, later) = scope_and_time(&conn, "ui.x");
        assert_eq!(scope, "local");
        assert!(later > first);
        assert_eq!(get::<i32>(&conn, "ui.x").unwrap(), Some(2));
    }

    #[test]
    fn prefixed_reads_and_deletes() {
        let conn = rd_db::open_in_memory().unwrap();
        set(&conn, "ui.layout/games", &"grid").unwrap();
        set(&conn, "ui.layout/games/snes", &"list").unwrap();
        set(&conn, "ui.layout_other", &"x").unwrap();
        set(&conn, "ui.layout/bad", &"x").unwrap();
        // An unreadable value is skipped.
        conn.execute(
            "UPDATE setting SET value = 'not json' WHERE key = 'ui.layout/bad'",
            [],
        )
        .unwrap();
        let got: Vec<(String, String)> = get_prefixed(&conn, "ui.layout/").unwrap();
        assert_eq!(
            got,
            vec![
                ("games".to_owned(), "grid".to_owned()),
                ("games/snes".to_owned(), "list".to_owned()),
            ]
        );
        // `%` and `_` are not wildcards.
        assert!(
            get_prefixed::<String>(&conn, "ui.layout%")
                .unwrap()
                .is_empty()
        );
        delete_prefixed(&conn, "ui.layout/").unwrap();
        assert!(
            get_prefixed::<String>(&conn, "ui.layout/")
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            get::<String>(&conn, "ui.layout_other").unwrap().as_deref(),
            Some("x")
        );
    }

    #[test]
    fn save_slots_are_per_game() {
        let conn = rd_db::open_in_memory().unwrap();
        let (s, g) = (ServerId(1), GameId(7));
        assert_eq!(save_slot(&conn, s, g).unwrap(), None);
        set_save_slot(&conn, s, g, Some("speedrun")).unwrap();
        assert_eq!(save_slot(&conn, s, g).unwrap().as_deref(), Some("speedrun"));
        assert_eq!(save_slot(&conn, s, GameId(8)).unwrap(), None);
        set_save_slot(&conn, s, g, Some("  ")).unwrap();
        assert_eq!(save_slot(&conn, s, g).unwrap(), None);
    }
}
