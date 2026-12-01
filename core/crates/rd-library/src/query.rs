//! Read models for the UI: plain SQL over the mirror, no network
//! (design 02 §2.8).
//!
//! Lists show what the user can play: games that are on the server and on
//! its disk (`missing_from_fs` games are hidden), not hidden by the user in
//! RomM, plus installed games the server no longer has (`Orphaned`, "No
//! longer on the server"). Cover fields are the server's media paths (or the
//! provider cover URL when RomM has no cover); turn them into local files
//! with `rd_media::MediaCache`.

use std::cmp::Ordering;

use rd_model::{GameId, InstallState, ServerId};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};
use serde::Serialize;

use crate::mirror::OWN_FAVORITES;
use crate::natural_cmp;

/// A platform with games, for the platform list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlatformRow {
    pub id: i64,
    pub slug: String,
    pub fs_slug: String,
    /// The name to show (custom, display or plain name).
    pub name: String,
    /// Games the lists show on this platform.
    pub game_count: u32,
    /// Of those, installed on this device.
    pub installed_count: u32,
    /// Logo URL from the server (usually a provider URL), if any.
    pub logo_path: Option<String>,
}

/// One game, as tiles and lists show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameRow {
    pub id: i64,
    pub platform_id: i64,
    pub platform_slug: String,
    pub platform_name: String,
    pub name: String,
    pub fs_name: String,
    /// Server media path of the small cover (tiles), else the provider URL.
    pub cover_small: Option<String>,
    /// Server media path of the large cover (focus, hero), else the provider URL.
    pub cover_large: Option<String>,
    pub install_state: InstallState,
    /// 0.0–1.0 while queued, downloading or paused.
    pub install_progress: Option<f32>,
    pub favorite: bool,
    /// Last played on any device (RomM) or on this one, whichever is later.
    pub last_played: Option<String>,
    pub release_year: Option<i32>,
    pub size_bytes: u64,
    pub has_multiple_files: bool,
}

/// One file of a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GameFileRow {
    pub id: i64,
    pub file_name: String,
    /// Path relative to the game's own folder (`Disc 1/game.cue`).
    pub rel_path: String,
    pub size: u64,
    pub sha1: Option<String>,
    pub md5: Option<String>,
    pub crc: Option<String>,
    /// RomM's raw category (`game`, `dlc`, `manual`, …), if any.
    pub category: Option<String>,
    /// True for what a default download takes: category `game` or none.
    pub is_game_content: bool,
}

/// A regular or smart collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CollectionRow {
    pub id: i64,
    /// The value for [`GameQuery::collection_id`]: the id for a regular
    /// collection, minus the id for a smart one (their ids overlap).
    pub query_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub is_smart: bool,
    pub is_favorite: bool,
    pub owner: Option<String>,
    /// Games the lists show in this collection.
    pub game_count: u32,
}

/// A firmware (BIOS) file on the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FirmwareRow {
    pub id: i64,
    pub platform_id: i64,
    pub file_name: String,
    pub size: u64,
    pub md5: Option<String>,
    pub sha1: Option<String>,
    pub crc: Option<String>,
    pub is_verified: bool,
}

/// List order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum Sort {
    /// By sort name (RomM's `name_sort_key`), A to Z.
    #[default]
    Name,
    /// Most recently played first; never-played games last, by name.
    LastPlayed,
    /// Newest on the server first.
    RecentlyAdded,
    /// Oldest release first; games without a date last.
    ReleaseDate,
}

/// What to list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameQuery {
    pub platform_id: Option<i64>,
    /// A regular collection's id, or minus a smart collection's id (see
    /// [`CollectionRow::query_id`]).
    pub collection_id: Option<i64>,
    /// Free text, matched as word prefixes against titles, alternative
    /// names, file names, companies, genres and platform names.
    pub search: Option<String>,
    pub installed_only: bool,
    pub favorites_only: bool,
    /// `Some(true)`: only games played on any device; `Some(false)`: only
    /// games never played (Home's smart folders).
    pub played: Option<bool>,
    /// Only games RomM lists under this genre (the rows layout's genre rows).
    pub genre: Option<String>,
    pub sort: Sort,
    /// Reverse the sort's usual order: Z to A, least recently played first,
    /// oldest added first, newest release first. Games without a value
    /// (never played, no release date) stay last either way.
    pub reverse: bool,
}

pub(crate) const GAME_COLUMNS: &str = "
    g.id, g.platform_id, COALESCE(p.slug, ''), COALESCE(NULLIF(p.display_name, ''), p.name, ''),
    g.name, g.fs_name,
    COALESCE(NULLIF(g.cover_small, ''), NULLIF(g.cover_url, '')),
    COALESCE(NULLIF(g.cover_large, ''), NULLIF(g.cover_small, ''), NULLIF(g.cover_url, '')),
    i.state,
    (SELECT CAST(SUM(CASE WHEN d.state = 'done' THEN d.size ELSE d.received END) AS REAL) / SUM(d.size)
       FROM download d WHERE d.server_id = g.server_id AND d.game_id = g.id AND d.size > 0),
    EXISTS (SELECT 1 FROM collection_game cg JOIN collection c
              ON c.server_id = cg.server_id AND c.kind = cg.kind AND c.id = cg.collection_id
            WHERE cg.server_id = g.server_id AND cg.game_id = g.id AND OWN_FAVORITES),
    CASE WHEN gu.last_played IS NULL THEN i.last_played_local
         WHEN i.last_played_local IS NULL OR gu.last_played >= i.last_played_local THEN gu.last_played
         ELSE i.last_played_local END,
    CAST(strftime('%Y', g.release_date / 1000, 'unixepoch') AS INTEGER),
    g.fs_size_bytes, g.has_multiple_files";

pub(crate) const GAME_FROM: &str = "
    FROM game g
    LEFT JOIN platform p ON p.server_id = g.server_id AND p.id = g.platform_id
    LEFT JOIN install i ON i.server_id = g.server_id AND i.game_id = g.id
    LEFT JOIN game_user gu ON gu.server_id = g.server_id AND gu.game_id = g.id";

/// Games the lists show.
pub(crate) const VISIBLE: &str = "g.missing_from_fs = 0 AND COALESCE(gu.hidden, 0) = 0
    AND (g.removed_at IS NULL OR i.state = 'orphaned')";

pub(crate) const FAVORITE: &str = "EXISTS (SELECT 1 FROM collection_game cg JOIN collection c
      ON c.server_id = cg.server_id AND c.kind = cg.kind AND c.id = cg.collection_id
    WHERE cg.server_id = g.server_id AND cg.game_id = g.id AND OWN_FAVORITES)";

/// The `last_played` column of [`GAME_COLUMNS`] (12th).
pub(crate) const LAST_PLAYED: &str = "CASE WHEN gu.last_played IS NULL THEN i.last_played_local
         WHEN i.last_played_local IS NULL OR gu.last_played >= i.last_played_local THEN gu.last_played
         ELSE i.last_played_local END";

pub(crate) fn sql(s: &str) -> String {
    s.replace("OWN_FAVORITES", OWN_FAVORITES)
}

pub(crate) fn game_row(r: &Row<'_>) -> rusqlite::Result<GameRow> {
    let state: Option<String> = r.get(8)?;
    Ok(GameRow {
        id: r.get(0)?,
        platform_id: r.get(1)?,
        platform_slug: r.get(2)?,
        platform_name: r.get(3)?,
        name: r.get(4)?,
        fs_name: r.get(5)?,
        cover_small: r.get(6)?,
        cover_large: r.get(7)?,
        install_state: state
            .as_deref()
            .and_then(InstallState::parse)
            .unwrap_or(InstallState::NotInstalled),
        install_progress: r
            .get::<_, Option<f64>>(9)?
            .map(|p| p.clamp(0.0, 1.0) as f32),
        favorite: r.get(10)?,
        last_played: r.get(11)?,
        release_year: r.get(12)?,
        size_bytes: r.get::<_, i64>(13)?.max(0) as u64,
        has_multiple_files: r.get(14)?,
    })
}

/// Platforms that have games to show and are not removed, by name.
pub fn platforms(conn: &Connection, server: ServerId) -> anyhow::Result<Vec<PlatformRow>> {
    let mut stmt = conn.prepare_cached(&sql(&format!(
        "SELECT pl.id, pl.slug, pl.fs_slug, COALESCE(NULLIF(pl.display_name, ''), pl.name),
                (SELECT COUNT(*) {GAME_FROM} WHERE g.server_id = pl.server_id AND g.platform_id = pl.id AND {VISIBLE}),
                (SELECT COUNT(*) {GAME_FROM} WHERE g.server_id = pl.server_id AND g.platform_id = pl.id AND {VISIBLE}
                   AND i.state IN ('installed', 'orphaned')),
                pl.logo_path
         FROM platform pl
         WHERE pl.server_id = ?1 AND pl.removed_at IS NULL"
    )))?;
    let mut rows = stmt
        .query_map(params![server.0], |r| {
            Ok(PlatformRow {
                id: r.get(0)?,
                slug: r.get(1)?,
                fs_slug: r.get(2)?,
                name: r.get(3)?,
                game_count: r.get(4)?,
                installed_count: r.get(5)?,
                logo_path: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.retain(|p| p.game_count > 0);
    rows.sort_by(|a, b| natural_cmp(&a.name, &b.name).then(a.id.cmp(&b.id)));
    Ok(rows)
}

/// The `WHERE` clause and arguments that pick the games `q` lists (the
/// server is `?1`).
pub(crate) fn filter(server: ServerId, q: &GameQuery) -> (String, Vec<Value>) {
    let mut conds = vec![format!("g.server_id = ?1 AND {VISIBLE}")];
    let mut args: Vec<Value> = vec![Value::Integer(server.0)];
    fn push(args: &mut Vec<Value>, v: Value) -> usize {
        args.push(v);
        args.len()
    }
    if let Some(platform) = q.platform_id {
        conds.push(format!(
            "g.platform_id = ?{}",
            push(&mut args, Value::Integer(platform))
        ));
    }
    if let Some(collection) = q.collection_id {
        let (kind, id) = if collection < 0 {
            ("smart", -collection)
        } else {
            ("regular", collection)
        };
        let n = push(&mut args, Value::Integer(id));
        conds.push(format!(
            "EXISTS (SELECT 1 FROM collection_game cg WHERE cg.server_id = g.server_id
               AND cg.kind = '{kind}' AND cg.collection_id = ?{n} AND cg.game_id = g.id)"
        ));
    }
    if let Some(search) = q.search.as_deref().and_then(fts_query) {
        let n = push(&mut args, Value::Text(search));
        conds.push(format!(
            "g.id IN (SELECT game_id FROM game_fts WHERE game_fts MATCH ?{n} AND server_id = ?1)"
        ));
    }
    if q.installed_only {
        conds.push("i.state IN ('installed', 'orphaned')".into());
    }
    if q.favorites_only {
        conds.push(FAVORITE.into());
    }
    match q.played {
        Some(true) => conds.push(format!("({LAST_PLAYED}) IS NOT NULL")),
        Some(false) => conds.push(format!("({LAST_PLAYED}) IS NULL")),
        None => {}
    }
    if let Some(genre) = q.genre.as_deref().filter(|g| !g.is_empty()) {
        let n = push(&mut args, Value::Text(genre.to_owned()));
        conds.push(format!(
            "EXISTS (SELECT 1 FROM json_each(g.genres) WHERE json_each.value = ?{n})"
        ));
    }
    (sql(&conds.join(" AND ")), args)
}

/// A page of games and the total that match `q`.
pub fn games(
    conn: &Connection,
    server: ServerId,
    q: &GameQuery,
    offset: u32,
    limit: u32,
) -> anyhow::Result<(u32, Vec<GameRow>)> {
    let (where_clause, mut args) = filter(server, q);
    let total: u32 = conn.query_row(
        &format!("SELECT COUNT(*) {GAME_FROM} WHERE {where_clause}"),
        params_from_iter(args.iter()),
        |r| r.get(0),
    )?;
    if limit == 0 {
        return Ok((total, Vec::new()));
    }
    let order = order_by(q.sort, q.reverse);
    args.push(Value::Integer(i64::from(limit)));
    let n_limit = args.len();
    args.push(Value::Integer(i64::from(offset)));
    let n_offset = args.len();
    let mut stmt = conn.prepare(&sql(&format!(
        "SELECT {GAME_COLUMNS} {GAME_FROM} WHERE {where_clause} ORDER BY {order} LIMIT ?{n_limit} OFFSET ?{n_offset}"
    )))?;
    let rows = stmt
        .query_map(params_from_iter(args.iter()), game_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok((total, rows))
}

fn order_by(sort: Sort, reverse: bool) -> String {
    // The sort's own direction, and its opposite when reversed.
    let (asc, desc) = if reverse {
        ("DESC", "ASC")
    } else {
        ("ASC", "DESC")
    };
    match sort {
        Sort::Name => format!("g.sort_name COLLATE NOCASE {asc}, g.id {asc}"),
        Sort::LastPlayed => format!(
            "({LAST_PLAYED}) IS NULL, ({LAST_PLAYED}) {desc}, g.sort_name COLLATE NOCASE, g.id"
        ),
        Sort::RecentlyAdded => {
            format!("g.created_at IS NULL, g.created_at {desc}, g.id {desc}")
        }
        Sort::ReleaseDate => format!(
            "g.release_date IS NULL, g.release_date {asc}, g.sort_name COLLATE NOCASE, g.id"
        ),
    }
}

/// What the jumps of a list (L3/R3, design 05 §5.1) step through: the
/// sort's own groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum JumpKind {
    /// By name: the first letter (`A`–`Z`, `#` for digits and symbols).
    Letter,
    /// By release date: the year (`1994`), empty when there is none.
    Year,
    /// By last played or date added: the month (`2026-11`), empty when
    /// never played.
    Month,
}

/// The kind of jumps a sort has.
pub fn jump_kind(sort: Sort) -> JumpKind {
    match sort {
        Sort::Name => JumpKind::Letter,
        Sort::ReleaseDate => JumpKind::Year,
        Sort::LastPlayed | Sort::RecentlyAdded => JumpKind::Month,
    }
}

/// The letter a sort name files under: its first character upper-cased
/// when it is a letter, `#` for digits, symbols and empty names. Letters
/// outside A–Z keep their own (`É`), as the sort puts them after Z.
pub fn letter_of(sort_name: &str) -> String {
    match sort_name.trim_start().chars().next() {
        Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
        _ => "#".to_owned(),
    }
}

/// Each game's jump key for `q`, in list order: what [`jump_kind`] groups
/// by. The UI's jump index is built from these (`rd_core`).
pub fn jump_keys(
    conn: &Connection,
    server: ServerId,
    q: &GameQuery,
) -> anyhow::Result<Vec<String>> {
    let (where_clause, args) = filter(server, q);
    let key = match q.sort {
        Sort::Name => "g.sort_name".to_owned(),
        Sort::ReleaseDate => {
            "COALESCE(strftime('%Y', g.release_date / 1000, 'unixepoch'), '')".to_owned()
        }
        Sort::LastPlayed => format!("COALESCE(substr(({LAST_PLAYED}), 1, 7), '')"),
        Sort::RecentlyAdded => "COALESCE(substr(g.created_at, 1, 7), '')".to_owned(),
    };
    let order = order_by(q.sort, q.reverse);
    let mut stmt = conn.prepare(&sql(&format!(
        "SELECT {key} {GAME_FROM} WHERE {where_clause} ORDER BY {order}"
    )))?;
    let keys = stmt
        .query_map(params_from_iter(args.iter()), |r| {
            r.get::<_, Option<String>>(0)
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let letters = q.sort == Sort::Name;
    Ok(keys
        .into_iter()
        .map(|k| {
            let k = k.unwrap_or_default();
            if letters { letter_of(&k) } else { k }
        })
        .collect())
}

/// The genres of the games `q` lists, with how many games each has: the
/// most games first, then by name. At most `limit`.
pub fn genre_counts(
    conn: &Connection,
    server: ServerId,
    q: &GameQuery,
    limit: u32,
) -> anyhow::Result<Vec<(String, u32)>> {
    let (where_clause, mut args) = filter(server, q);
    args.push(Value::Integer(i64::from(limit)));
    let n_limit = args.len();
    let mut stmt = conn.prepare(&sql(&format!(
        "SELECT j.value, COUNT(*) {GAME_FROM}, json_each(g.genres) j
         WHERE {where_clause} AND j.type = 'text' AND trim(j.value) != ''
         GROUP BY j.value ORDER BY COUNT(*) DESC, j.value COLLATE NOCASE LIMIT ?{n_limit}"
    )))?;
    let rows = stmt
        .query_map(params_from_iter(args.iter()), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// What the mirror knows to describe a game without asking the server:
/// its summary and genres.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct GameText {
    pub summary: Option<String>,
    pub genres: Vec<String>,
}

/// A game's summary and genres from the mirror, if it has the game.
pub fn game_text(
    conn: &Connection,
    server: ServerId,
    game: GameId,
) -> anyhow::Result<Option<GameText>> {
    let row: Option<(Option<String>, String)> = conn
        .query_row(
            "SELECT summary, genres FROM game WHERE server_id = ?1 AND id = ?2",
            params![server.0, game.0],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.map(|(summary, genres)| GameText {
        summary: summary.filter(|s| !s.trim().is_empty()),
        genres: serde_json::from_str(&genres).unwrap_or_default(),
    }))
}

/// Turn what the user typed into an FTS5 query: every word must match as a
/// prefix (`zel twi` finds "The Legend of Zelda: Twilight Princess"). FTS
/// syntax characters are dropped, so no input can break the query. `None`
/// when there is nothing to search for.
pub fn fts_query(input: &str) -> Option<String> {
    let words: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| format!("\"{w}\"*"))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// One game, whether or not the lists show it (removed, hidden or missing
/// games included), if the mirror has it.
pub fn game(conn: &Connection, server: ServerId, game: GameId) -> anyhow::Result<Option<GameRow>> {
    let mut stmt = conn.prepare_cached(&sql(&format!(
        "SELECT {GAME_COLUMNS} {GAME_FROM} WHERE g.server_id = ?1 AND g.id = ?2"
    )))?;
    Ok(stmt
        .query_row(params![server.0, game.0], game_row)
        .optional()?)
}

/// The games with these ids that the lists show, in the order of `ids`.
/// Ids of games that are removed, hidden, missing on the server's disk or
/// not in the mirror are left out.
pub fn visible_games(
    conn: &Connection,
    server: ServerId,
    ids: &[i64],
) -> anyhow::Result<Vec<GameRow>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare_cached(&sql(&format!(
        "SELECT {GAME_COLUMNS} {GAME_FROM}
         WHERE g.server_id = ?1 AND {VISIBLE}
           AND g.id IN (SELECT value FROM json_each(?2))"
    )))?;
    let json = serde_json::to_string(ids)?;
    let mut rows: Vec<GameRow> = stmt
        .query_map(params![server.0, json], game_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let order = |id: i64| ids.iter().position(|i| *i == id).unwrap_or(usize::MAX);
    rows.sort_by_key(|r| order(r.id));
    Ok(rows)
}

/// A game's files in natural order of their paths.
pub fn game_files(
    conn: &Connection,
    server: ServerId,
    game: GameId,
) -> anyhow::Result<Vec<GameFileRow>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, file_name, rel_path, size, sha1, md5, crc, category
         FROM game_file WHERE server_id = ?1 AND game_id = ?2",
    )?;
    let mut rows = stmt
        .query_map(params![server.0, game.0], |r| {
            let category: Option<String> = r.get(7)?;
            Ok(GameFileRow {
                id: r.get(0)?,
                file_name: r.get(1)?,
                rel_path: r.get(2)?,
                size: r.get::<_, i64>(3)?.max(0) as u64,
                sha1: r.get(4)?,
                md5: r.get(5)?,
                crc: r.get(6)?,
                is_game_content: is_game_category(category.as_deref()),
                category,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.sort_by(|a, b| file_order(&a.rel_path, &b.rel_path).then(a.id.cmp(&b.id)));
    Ok(rows)
}

/// The order of a game's files: natural order of their relative paths.
pub fn file_order(a: &str, b: &str) -> Ordering {
    natural_cmp(a, b)
}

/// True for the categories a default download takes (`game` or none).
pub fn is_game_category(category: Option<&str>) -> bool {
    matches!(category, None | Some("game") | Some(""))
}

/// Recently played games (on any device), newest first.
pub fn recently_played(
    conn: &Connection,
    server: ServerId,
    limit: u32,
) -> anyhow::Result<Vec<GameRow>> {
    let mut stmt = conn.prepare_cached(&sql(&format!(
        "SELECT {GAME_COLUMNS} {GAME_FROM}
         WHERE g.server_id = ?1 AND {VISIBLE} AND ({LAST_PLAYED}) IS NOT NULL
         ORDER BY ({LAST_PLAYED}) DESC, g.id LIMIT ?2"
    )))?;
    Ok(stmt
        .query_map(params![server.0, limit], game_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

/// Games most recently added to the server, newest first.
pub fn recently_added(
    conn: &Connection,
    server: ServerId,
    limit: u32,
) -> anyhow::Result<Vec<GameRow>> {
    let mut stmt = conn.prepare_cached(&sql(&format!(
        "SELECT {GAME_COLUMNS} {GAME_FROM}
         WHERE g.server_id = ?1 AND {VISIBLE}
         ORDER BY {} LIMIT ?2",
        order_by(Sort::RecentlyAdded, false)
    )))?;
    Ok(stmt
        .query_map(params![server.0, limit], game_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

/// The cached `GET /api/roms/{id}` response, if the game page was opened before.
pub fn detail_json(
    conn: &Connection,
    server: ServerId,
    game: GameId,
) -> anyhow::Result<Option<serde_json::Value>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT json FROM game_detail_cache WHERE server_id = ?1 AND game_id = ?2",
            params![server.0, game.0],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match json {
        Some(text) => Some(serde_json::from_str(&text)?),
        None => None,
    })
}

/// Collections with games to show: regular ones first, then smart ones, each by name.
pub fn collections(conn: &Connection, server: ServerId) -> anyhow::Result<Vec<CollectionRow>> {
    let mut stmt = conn.prepare_cached(&sql(&format!(
        "SELECT c.id, c.kind, c.name, c.description, c.is_favorite, c.owner,
                (SELECT COUNT(*) {GAME_FROM}
                   JOIN collection_game cg ON cg.server_id = g.server_id AND cg.game_id = g.id
                 WHERE cg.server_id = c.server_id AND cg.kind = c.kind AND cg.collection_id = c.id
                   AND {VISIBLE})
         FROM collection c
         WHERE c.server_id = ?1 AND c.removed_at IS NULL AND c.id > 0"
    )))?;
    let mut rows = stmt
        .query_map(params![server.0], |r| {
            let id: i64 = r.get(0)?;
            let kind: String = r.get(1)?;
            let is_smart = kind == "smart";
            Ok(CollectionRow {
                id,
                query_id: if is_smart { -id } else { id },
                name: r.get(2)?,
                description: r.get(3)?,
                is_smart,
                is_favorite: r.get(4)?,
                owner: r.get(5)?,
                game_count: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.sort_by(|a, b| {
        a.is_smart
            .cmp(&b.is_smart)
            .then_with(|| natural_cmp(&a.name, &b.name))
            .then(a.id.cmp(&b.id))
    });
    Ok(rows)
}

/// The server's firmware files, optionally for one platform, by file name.
pub fn firmware(
    conn: &Connection,
    server: ServerId,
    platform_id: Option<i64>,
) -> anyhow::Result<Vec<FirmwareRow>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id, platform_id, file_name, size, md5, sha1, crc, is_verified FROM firmware
         WHERE server_id = ?1 AND (?2 IS NULL OR platform_id = ?2) AND missing_from_fs = 0
         ORDER BY file_name COLLATE NOCASE, id",
    )?;
    Ok(stmt
        .query_map(params![server.0, platform_id], |r| {
            Ok(FirmwareRow {
                id: r.get(0)?,
                platform_id: r.get(1)?,
                file_name: r.get(2)?,
                size: r.get::<_, i64>(3)?.max(0) as u64,
                md5: r.get(4)?,
                sha1: r.get(5)?,
                crc: r.get(6)?,
                is_verified: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}
