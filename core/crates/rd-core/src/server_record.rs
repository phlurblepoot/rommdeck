//! The `server` table (design 02 §2.1): one row per RomM server this install
//! has paired with. v1 uses one server at a time (proposal P1): the current
//! one is the row holding a token reference. The token itself lives only in
//! the OS keystore, under [`ServerRecord::token_ref`].

use chrono::{SecondsFormat, Utc};
use rd_db::rusqlite::{self, Connection, OptionalExtension, Row, params};
use rd_model::ServerId;
use serde_json::Value;

use crate::error::Result;

#[derive(Debug, Clone, PartialEq)]
pub struct ServerRecord {
    pub id: ServerId,
    /// The host name, for display.
    pub name: String,
    /// Addresses, preferred first.
    pub base_urls: Vec<String>,
    pub version: Option<String>,
    /// The whole heartbeat, as last seen.
    pub capabilities: Value,
    pub user_id: Option<i64>,
    pub username: Option<String>,
    /// The device id RomM assigned to this install.
    pub device_id: Option<String>,
    /// This install's UUID (`client_device_identifier`).
    pub client_device_identifier: String,
    /// The keystore key of the token; `None` when signed out.
    pub token_ref: Option<String>,
    pub paired_at: Option<String>,
    pub last_refresh_at: Option<String>,
    pub last_full_sync_at: Option<String>,
}

impl ServerRecord {
    /// The preferred address.
    pub fn url(&self) -> Option<&str> {
        self.base_urls.first().map(String::as_str)
    }

    /// The keystore key for a server's token.
    pub fn token_key(id: ServerId) -> String {
        format!("romm-token/{}", id.0)
    }
}

const COLS: &str = "id, name, base_urls, version, capabilities, user_id, username, device_id, \
                    client_device_identifier, token_ref, paired_at, last_refresh_at, last_full_sync_at";

fn from_row(r: &Row<'_>) -> rusqlite::Result<ServerRecord> {
    let urls: String = r.get(2)?;
    let caps: String = r.get(4)?;
    Ok(ServerRecord {
        id: ServerId(r.get(0)?),
        name: r.get(1)?,
        base_urls: serde_json::from_str(&urls).unwrap_or_default(),
        version: r.get(3)?,
        capabilities: serde_json::from_str(&caps).unwrap_or(Value::Null),
        user_id: r.get(5)?,
        username: r.get(6)?,
        device_id: r.get(7)?,
        client_device_identifier: r.get(8)?,
        token_ref: r.get(9)?,
        paired_at: r.get(10)?,
        last_refresh_at: r.get(11)?,
        last_full_sync_at: r.get(12)?,
    })
}

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn get(conn: &Connection, id: ServerId) -> Result<Option<ServerRecord>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLS} FROM server WHERE id = ?1"),
            [id.0],
            from_row,
        )
        .optional()?)
}

/// The server RommDeck is signed in to: the most recently paired row that
/// still holds a token reference.
pub fn current(conn: &Connection) -> Result<Option<ServerRecord>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLS} FROM server WHERE token_ref IS NOT NULL
                 ORDER BY paired_at DESC, id DESC LIMIT 1"
            ),
            [],
            from_row,
        )
        .optional()?)
}

/// The most recently paired server, signed in or not (installs and the vault
/// stay keyed by its id after a sign-out).
pub fn latest(conn: &Connection) -> Result<Option<ServerRecord>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLS} FROM server ORDER BY paired_at DESC, id DESC LIMIT 1"),
            [],
            from_row,
        )
        .optional()?)
}

/// The row for an address, so pairing again with the same server keeps its
/// id (and with it the installs, ledger and vault).
pub fn find_by_url(conn: &Connection, url: &str) -> Result<Option<ServerRecord>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLS} FROM server ORDER BY id"))?;
    let rows = stmt
        .query_map([], from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let wanted = url.trim_end_matches('/');
    Ok(rows.into_iter().find(|r| {
        r.base_urls
            .iter()
            .any(|u| u.trim_end_matches('/') == wanted)
    }))
}

/// Insert a new row (when `record.id` is 0) or update an existing one.
/// Returns the row id.
pub fn save(conn: &Connection, record: &ServerRecord) -> Result<ServerId> {
    let urls = serde_json::to_string(&record.base_urls).unwrap_or_else(|_| "[]".into());
    let caps = record.capabilities.to_string();
    if record.id.0 == 0 {
        conn.execute(
            "INSERT INTO server (name, base_urls, version, capabilities, user_id, username, device_id,
                 client_device_identifier, token_ref, paired_at, last_refresh_at, last_full_sync_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                record.name,
                urls,
                record.version,
                caps,
                record.user_id,
                record.username,
                record.device_id,
                record.client_device_identifier,
                record.token_ref,
                record.paired_at,
                record.last_refresh_at,
                record.last_full_sync_at
            ],
        )?;
        Ok(ServerId(conn.last_insert_rowid()))
    } else {
        conn.execute(
            "UPDATE server SET name = ?2, base_urls = ?3, version = ?4, capabilities = ?5, user_id = ?6,
                 username = ?7, device_id = ?8, client_device_identifier = ?9, token_ref = ?10,
                 paired_at = ?11, last_refresh_at = ?12, last_full_sync_at = ?13
             WHERE id = ?1",
            params![
                record.id.0,
                record.name,
                urls,
                record.version,
                caps,
                record.user_id,
                record.username,
                record.device_id,
                record.client_device_identifier,
                record.token_ref,
                record.paired_at,
                record.last_refresh_at,
                record.last_full_sync_at
            ],
        )?;
        Ok(record.id)
    }
}

/// Record a fresh heartbeat.
pub fn set_capabilities(
    conn: &Connection,
    id: ServerId,
    version: &str,
    capabilities: &Value,
) -> Result<()> {
    conn.execute(
        "UPDATE server SET version = ?2, capabilities = ?3 WHERE id = ?1",
        params![id.0, version, capabilities.to_string()],
    )?;
    Ok(())
}

/// Sign-out: forget the token reference, keep everything else.
pub fn clear_token(conn: &Connection, id: ServerId) -> Result<()> {
    conn.execute("UPDATE server SET token_ref = NULL WHERE id = ?1", [id.0])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(url: &str) -> ServerRecord {
        ServerRecord {
            id: ServerId(0),
            name: "romm.local".into(),
            base_urls: vec![url.into()],
            version: Some("5.4.1".into()),
            capabilities: serde_json::json!({"SYSTEM": {"VERSION": "5.4.1"}}),
            user_id: Some(1),
            username: Some("admin".into()),
            device_id: Some("dev-1".into()),
            client_device_identifier: "uuid".into(),
            token_ref: None,
            paired_at: Some(now()),
            last_refresh_at: None,
            last_full_sync_at: None,
        }
    }

    #[test]
    fn insert_update_and_find() {
        let conn = rd_db::open_in_memory().unwrap();
        assert_eq!(current(&conn).unwrap(), None);
        let mut r = record("http://romm.local:8080");
        let id = save(&conn, &r).unwrap();
        // Not signed in yet: no current server, but it is the latest one.
        assert_eq!(current(&conn).unwrap(), None);
        assert_eq!(latest(&conn).unwrap().unwrap().id, id);
        r.id = id;
        r.token_ref = Some(ServerRecord::token_key(id));
        assert_eq!(save(&conn, &r).unwrap(), id);
        let cur = current(&conn).unwrap().unwrap();
        assert_eq!(cur, r);
        assert_eq!(
            find_by_url(&conn, "http://romm.local:8080/")
                .unwrap()
                .unwrap()
                .id,
            id
        );
        assert_eq!(find_by_url(&conn, "http://other").unwrap(), None);
        set_capabilities(&conn, id, "5.5.0", &serde_json::json!({})).unwrap();
        assert_eq!(
            get(&conn, id).unwrap().unwrap().version.as_deref(),
            Some("5.5.0")
        );
        clear_token(&conn, id).unwrap();
        assert_eq!(current(&conn).unwrap(), None);
        assert_eq!(
            get(&conn, id).unwrap().unwrap().device_id.as_deref(),
            Some("dev-1")
        );
    }
}
