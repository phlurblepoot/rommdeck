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
