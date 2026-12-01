//! Layouts in the `home_layout` table (migration 0005): one row per server
//! and size class, the tiles as JSON.

use chrono::{SecondsFormat, Utc};
use rd_db::rusqlite::{Connection, OptionalExtension, params};
use rd_model::ServerId;

use super::model::{HomeLayout, LAYOUT_VERSION, ScrollMode, SizeClass, Tile};
use crate::error::{CoreError, Result};

/// What is stored for a size class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stored {
    Layout(HomeLayout),
    /// Written by a newer RommDeck (this layout format version).
    TooNew(u32),
    /// The row cannot be read; it is replaced on the next save.
    Unreadable,
}

pub fn load(conn: &Connection, server: ServerId, class: SizeClass) -> Result<Option<Stored>> {
    let row: Option<(u32, i64, String, bool, String)> = conn
        .query_row(
            "SELECT version, zoom, scroll_mode, edited, tiles FROM home_layout
             WHERE server_id = ?1 AND size_class = ?2",
            params![server.0, class.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((version, zoom, scroll, edited, tiles)) = row else {
        return Ok(None);
    };
    if version > LAYOUT_VERSION {
        return Ok(Some(Stored::TooNew(version)));
    }
    let tiles: Vec<Tile> = match serde_json::from_str(&tiles) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!(class = class.as_str(), error = %e, "unreadable Home layout");
            return Ok(Some(Stored::Unreadable));
        }
    };
    let Some(scroll) = ScrollMode::parse(&scroll) else {
        tracing::warn!(class = class.as_str(), scroll, "unknown Home scroll mode");
        return Ok(Some(Stored::Unreadable));
    };
    Ok(Some(Stored::Layout(HomeLayout {
        version,
        zoom: zoom.clamp(0, i64::from(u8::MAX)) as u8,
        scroll,
        edited,
        tiles,
    })))
}

pub fn save(
    conn: &Connection,
    server: ServerId,
    class: SizeClass,
    layout: &HomeLayout,
) -> Result<()> {
    let tiles = serde_json::to_string(&layout.tiles)
        .map_err(|e| CoreError::Internal(format!("the Home layout cannot be stored: {e}")))?;
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    conn.execute(
        "INSERT INTO home_layout (server_id, size_class, version, zoom, scroll_mode, edited, tiles, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (server_id, size_class) DO UPDATE SET
           version = excluded.version, zoom = excluded.zoom, scroll_mode = excluded.scroll_mode,
           edited = excluded.edited, tiles = excluded.tiles, updated_at = excluded.updated_at",
        params![
            server.0,
            class.as_str(),
            layout.version,
            layout.zoom,
            layout.scroll.as_str(),
            layout.edited,
            tiles,
            now
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::grid::tests::parse;

    fn db() -> Connection {
        let conn = rd_db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO server (id, name, base_urls, client_device_identifier) VALUES (1, 't', '[]', 'd')",
            [],
        )
        .unwrap();
        conn
    }

    const S: ServerId = ServerId(1);

    #[test]
    fn layouts_round_trip_per_size_class() {
        let conn = db();
        assert_eq!(load(&conn, S, SizeClass::Handheld).unwrap(), None);
        let mut layout = HomeLayout::empty(SizeClass::Handheld);
        layout.tiles = parse("ab|c.");
        layout.scroll = ScrollMode::Paged;
        layout.zoom = 2;
        layout.edited = true;
        save(&conn, S, SizeClass::Handheld, &layout).unwrap();
        assert_eq!(
            load(&conn, S, SizeClass::Handheld).unwrap(),
            Some(Stored::Layout(layout.clone()))
        );
        // Other size classes are separate.
        assert_eq!(load(&conn, S, SizeClass::Desktop).unwrap(), None);
        // Saving again replaces.
        layout.tiles = parse("a");
        save(&conn, S, SizeClass::Handheld, &layout).unwrap();
        assert_eq!(
            load(&conn, S, SizeClass::Handheld).unwrap(),
            Some(Stored::Layout(layout))
        );
        // Signing out of the server (deleting it) deletes its layouts.
        conn.execute("DELETE FROM server WHERE id = 1", []).unwrap();
        assert_eq!(load(&conn, S, SizeClass::Handheld).unwrap(), None);
    }

    #[test]
    fn newer_and_broken_rows_are_reported() {
        let conn = db();
        let insert = |class: &str, version: u32, scroll: &str, tiles: &str| {
            conn.execute(
                "INSERT INTO home_layout (server_id, size_class, version, zoom, scroll_mode, tiles, updated_at)
                 VALUES (1, ?1, ?2, 3, ?3, ?4, 'now')",
                params![class, version, scroll, tiles],
            )
            .unwrap();
        };
        insert("handheld", LAYOUT_VERSION + 1, "paged", "[]");
        insert("tablet", LAYOUT_VERSION, "continuous", "{not json");
        insert("desktop", LAYOUT_VERSION, "sideways", "[]");
        insert("tv", LAYOUT_VERSION, "continuous", "[]");
        assert_eq!(
            load(&conn, S, SizeClass::Handheld).unwrap(),
            Some(Stored::TooNew(LAYOUT_VERSION + 1))
        );
        assert_eq!(
            load(&conn, S, SizeClass::Tablet).unwrap(),
            Some(Stored::Unreadable)
        );
        assert_eq!(
            load(&conn, S, SizeClass::Desktop).unwrap(),
            Some(Stored::Unreadable)
        );
        let Some(Stored::Layout(tv)) = load(&conn, S, SizeClass::Tv).unwrap() else {
            panic!("the TV layout should load");
        };
        assert_eq!((tv.zoom, tv.edited, tv.tiles.len()), (3, false, 0));
    }
}
