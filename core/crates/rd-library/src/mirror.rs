//! Writing the mirror: upserts of platforms, games (with files, per-user data
//! and the search index), collections and firmware; watermarks; removals.
//!
//! These are plain functions over a connection (or transaction) so they can
//! be tested without a server. [`crate::LibraryService`] calls them.

use std::collections::{BTreeSet, HashSet};

use chrono::{DateTime, Utc};
use rd_model::ServerId;
use rd_romm::{Collection, Firmware, Platform, Rom, RomUser};
use rusqlite::{Connection, OptionalExtension, params};

use crate::{now, parse_ts, ts};

/// Watermark entities (`sync_watermark.entity`).
pub const WM_PLATFORMS: &str = "platforms";
pub const WM_ROMS: &str = "roms";
pub const WM_COLLECTIONS: &str = "collections";
pub const WM_SMART_COLLECTIONS: &str = "smart_collections";

/// Periodic jobs (`library_job.job`).
pub const JOB_USER_DATA: &str = "user_data";
pub const JOB_FIRMWARE: &str = "firmware";

/// Collection kinds (`collection.kind`).
pub const KIND_REGULAR: &str = "regular";
pub const KIND_SMART: &str = "smart";

/// The id of the local stand-in favourites collection, used until the
/// server's favourites collection is known (RomM ids start at 1).
pub const LOCAL_FAVORITES_ID: i64 = 0;

/// What an upsert did to a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The row is new, or comes back after a removal.
    Added,
    /// The server's `updated_at` changed.
    Updated,
    /// Same `updated_at` as stored (the row is still rewritten).
    Unchanged,
}

fn opt_ts(dt: &Option<DateTime<Utc>>) -> Option<String> {
    dt.as_ref().map(ts)
}

fn json_list(items: &[String]) -> String {
    serde_json::to_string(items).unwrap_or_else(|_| "[]".into())
}

/// The newest of a set of server timestamps.
pub fn max_ts<'a>(
    items: impl IntoIterator<Item = &'a Option<DateTime<Utc>>>,
) -> Option<DateTime<Utc>> {
    items.into_iter().flatten().max().copied()
}

// ---- platforms ------------------------------------------------------------------

/// Insert or update a platform (and clear any removal mark). The shown name
/// (custom, display or plain name) goes in `display_name`.
pub fn upsert_platform(
    conn: &Connection,
    server: ServerId,
    p: &Platform,
) -> rusqlite::Result<Change> {
    let existing: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT updated_at, removed_at FROM platform WHERE server_id = ?1 AND id = ?2",
            params![server.0, p.id.0],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let updated_at = opt_ts(&p.updated_at);
    let name = if p.name.is_empty() { &p.slug } else { &p.name };
    conn.execute(
        "INSERT INTO platform (server_id, id, slug, fs_slug, name, display_name, rom_count, category,
                               generation, logo_path, updated_at, removed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL)
         ON CONFLICT (server_id, id) DO UPDATE SET
             slug = excluded.slug, fs_slug = excluded.fs_slug, name = excluded.name,
             display_name = excluded.display_name, rom_count = excluded.rom_count,
             category = excluded.category, generation = excluded.generation,
             logo_path = excluded.logo_path, updated_at = excluded.updated_at, removed_at = NULL",
        params![
            server.0,
            p.id.0,
            p.slug,
            if p.fs_slug.is_empty() { &p.slug } else { &p.fs_slug },
            name,
            p.label(),
            p.rom_count,
            p.category,
            p.generation,
            p.url_logo,
            updated_at,
        ],
    )?;
    Ok(classify(existing, &updated_at))
}

fn classify(
    existing: Option<(Option<String>, Option<String>)>,
    updated_at: &Option<String>,
) -> Change {
    match existing {
        None | Some((_, Some(_))) => Change::Added,
        Some((old, None)) if old != *updated_at => Change::Updated,
        Some(_) => Change::Unchanged,
    }
}

// ---- games ----------------------------------------------------------------------

/// Insert or update a game: its row, its files (when `with_files`; list calls
/// without `with_files=true` send none), the user's data (placeholders are
/// skipped) and its search entry. A game that comes back after a removal
/// loses its removal mark, and an install orphaned by that removal is
/// installed again.
pub fn upsert_game(
    conn: &Connection,
    server: ServerId,
    rom: &Rom,
    with_files: bool,
) -> rusqlite::Result<Change> {
    let existing: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT updated_at, removed_at FROM game WHERE server_id = ?1 AND id = ?2",
            params![server.0, rom.id.0],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let updated_at = opt_ts(&rom.updated_at);
    let change = classify(existing.clone(), &updated_at);

    // A game can arrive before its platform (a delta without the platform).
    let platform_name = rom
        .platform_display_name
        .clone()
        .unwrap_or_else(|| rom.platform_slug.clone());
    conn.execute(
        "INSERT OR IGNORE INTO platform (server_id, id, slug, fs_slug, name, display_name)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![
            server.0,
            rom.platform_id.0,
            rom.platform_slug,
            if rom.platform_fs_slug.is_empty() {
                &rom.platform_slug
            } else {
                &rom.platform_fs_slug
            },
            platform_name,
        ],
    )?;

    let meta = &rom.metadatum;
    let mut companies: Vec<String> = Vec::new();
    for c in meta
        .companies
        .iter()
        .chain(&meta.developers)
        .chain(&meta.publishers)
    {
        if !companies.contains(c) {
            companies.push(c.clone());
        }
    }
    let sibling_key = (!rom.sibling_roms.is_empty()).then(|| {
        rom.sibling_roms
            .iter()
            .map(|s| s.id.0)
            .chain([rom.id.0])
            .min()
            .unwrap_or(rom.id.0)
            .to_string()
    });
    let fs_name_no_ext = if rom.fs_name_no_ext.is_empty() {
        &rom.fs_name
    } else {
        &rom.fs_name_no_ext
    };
    conn.execute(
        "INSERT INTO game (server_id, id, platform_id, name, sort_name, slug, fs_name, fs_name_no_ext,
                           fs_extension, summary, release_date, alternative_names, genres, franchises,
                           companies, regions, languages, tags, cover_small, cover_large, cover_url,
                           screenshots, ra_id, title_id, save_target, has_multiple_files, fs_size_bytes,
                           missing_from_fs, sibling_key, updated_at, created_at, removed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19,
                 ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, NULL)
         ON CONFLICT (server_id, id) DO UPDATE SET
             platform_id = excluded.platform_id, name = excluded.name, sort_name = excluded.sort_name,
             slug = excluded.slug, fs_name = excluded.fs_name, fs_name_no_ext = excluded.fs_name_no_ext,
             fs_extension = excluded.fs_extension, summary = excluded.summary,
             release_date = excluded.release_date, alternative_names = excluded.alternative_names,
             genres = excluded.genres, franchises = excluded.franchises, companies = excluded.companies,
             regions = excluded.regions, languages = excluded.languages, tags = excluded.tags,
             cover_small = excluded.cover_small, cover_large = excluded.cover_large,
             cover_url = excluded.cover_url, screenshots = excluded.screenshots, ra_id = excluded.ra_id,
             title_id = excluded.title_id, save_target = excluded.save_target,
             has_multiple_files = excluded.has_multiple_files, fs_size_bytes = excluded.fs_size_bytes,
             missing_from_fs = excluded.missing_from_fs, sibling_key = excluded.sibling_key,
             updated_at = excluded.updated_at, created_at = excluded.created_at, removed_at = NULL",
        params![
            server.0,
            rom.id.0,
            rom.platform_id.0,
            rom.display_name(),
            rom.sort_name(),
            rom.slug,
            rom.fs_name,
            fs_name_no_ext,
            Some(&rom.fs_extension).filter(|e| !e.is_empty()),
            rom.summary,
            meta.first_release_date,
            json_list(&rom.alternative_names),
            json_list(&meta.genres),
            json_list(&meta.franchises),
            json_list(&companies),
            json_list(&rom.regions),
            json_list(&rom.languages),
            json_list(&rom.tags),
            rom.path_cover_small,
            rom.path_cover_large,
            rom.url_cover,
            json_list(&rom.merged_screenshots),
            rom.ra_id,
            rom.title_id,
            rom.save_target,
            rom.has_multiple_files,
            rom.fs_size_bytes,
            rom.missing_from_fs,
            sibling_key,
            updated_at,
            opt_ts(&rom.created_at),
        ],
    )?;

    if with_files {
        conn.execute(
            "DELETE FROM game_file WHERE server_id = ?1 AND game_id = ?2",
            params![server.0, rom.id.0],
        )?;
        let mut insert = conn.prepare_cached(
            "INSERT OR REPLACE INTO game_file (server_id, id, game_id, file_name, rel_path, size, crc, md5,
                                               sha1, category, is_top_level)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?;
        for f in &rom.files {
            insert.execute(params![
                server.0,
                f.id.0,
                rom.id.0,
                f.file_name,
                rom.file_rel_path(f),
                f.file_size_bytes.max(0),
                f.crc_hash.as_deref().map(str::to_lowercase),
                f.md5_hash.as_deref().map(str::to_lowercase),
                f.sha1_hash.as_deref().map(str::to_lowercase),
                f.category,
                f.is_top_level,
            ])?;
        }
    }

    if let Some(user) = rom.rom_user.as_ref().filter(|u| !u.is_placeholder()) {
        upsert_game_user(conn, server, rom.id.0, user)?;
    }

    // Search index: one row per game, rowid derived from (server, game).
    let rowid = fts_rowid(server, rom.id.0);
    conn.execute("DELETE FROM game_fts WHERE rowid = ?1", params![rowid])?;
    let platform_text: Option<String> = conn
        .query_row(
            "SELECT trim(COALESCE(display_name, '') || ' ' || name || ' ' || slug)
             FROM platform WHERE server_id = ?1 AND id = ?2",
            params![server.0, rom.platform_id.0],
            |r| r.get(0),
        )
        .optional()?;
    conn.execute(
        "INSERT INTO game_fts (rowid, name, alternative_names, fs_name, companies, genres, platform,
                               server_id, game_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            rowid,
            rom.display_name(),
            rom.alternative_names.join(" "),
            rom.fs_name,
            companies.join(" "),
            meta.genres.join(" "),
            platform_text.unwrap_or_default(),
            server.0,
            rom.id.0,
        ],
    )?;

    if matches!(existing, Some((_, Some(_)))) {
        conn.execute(
            "UPDATE install SET state = 'installed'
             WHERE server_id = ?1 AND game_id = ?2 AND state = 'orphaned'",
            params![server.0, rom.id.0],
        )?;
    }
    Ok(change)
}

/// The `game_fts` rowid of a game.
pub fn fts_rowid(server: ServerId, game: i64) -> i64 {
    (server.0 << 32) | (game & 0xFFFF_FFFF)
}

/// Insert or update the user's data for a game.
pub fn upsert_game_user(
    conn: &Connection,
    server: ServerId,
    game: i64,
    u: &RomUser,
) -> rusqlite::Result<()> {
    let status = u
        .status
        .and_then(|s| serde_json::to_value(s).ok())
        .and_then(|v| v.as_str().map(str::to_owned));
    conn.execute(
        "INSERT INTO game_user (server_id, game_id, rating, difficulty, completion, status, backlogged,
                                now_playing, hidden, last_played, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT (server_id, game_id) DO UPDATE SET
             rating = excluded.rating, difficulty = excluded.difficulty,
             completion = excluded.completion, status = excluded.status,
             backlogged = excluded.backlogged, now_playing = excluded.now_playing,
             hidden = excluded.hidden, last_played = excluded.last_played,
             updated_at = excluded.updated_at",
        params![
            server.0,
            game,
            u.rating,
            u.difficulty,
            u.completion,
            status,
            u.backlogged,
            u.now_playing,
            u.hidden,
            opt_ts(&u.last_played),
            opt_ts(&u.updated_at),
        ],
    )?;
    Ok(())
}

// ---- collections ----------------------------------------------------------------

/// Insert or update a collection and replace its membership with the
/// server's. Storing the server's favourites collection drops the local
/// stand-in. Call [`crate::intents`]' overlay afterwards so pending
/// favourites stay visible.
pub fn upsert_collection(
    conn: &Connection,
    server: ServerId,
    c: &Collection,
) -> rusqlite::Result<Change> {
    let kind = if c.is_smart { KIND_SMART } else { KIND_REGULAR };
    let existing: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT updated_at, removed_at FROM collection WHERE server_id = ?1 AND kind = ?2 AND id = ?3",
            params![server.0, kind, c.id.0],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let updated_at = opt_ts(&c.updated_at);
    conn.execute(
        "INSERT INTO collection (server_id, kind, id, name, description, is_favorite, is_public, owner,
                                 updated_at, removed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL)
         ON CONFLICT (server_id, kind, id) DO UPDATE SET
             name = excluded.name, description = excluded.description,
             is_favorite = excluded.is_favorite, is_public = excluded.is_public,
             owner = excluded.owner, updated_at = excluded.updated_at, removed_at = NULL",
        params![
            server.0,
            kind,
            c.id.0,
            c.name,
            c.description,
            c.is_favorite,
            c.is_public,
            c.owner_username,
            updated_at,
        ],
    )?;
    conn.execute(
        "DELETE FROM collection_game WHERE server_id = ?1 AND kind = ?2 AND collection_id = ?3",
        params![server.0, kind, c.id.0],
    )?;
    let mut insert = conn.prepare_cached(
        "INSERT OR IGNORE INTO collection_game (server_id, kind, collection_id, game_id) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for game in &c.rom_ids {
        insert.execute(params![server.0, kind, c.id.0, game.0])?;
    }
    if c.is_favorite && !c.is_smart && c.id.0 != LOCAL_FAVORITES_ID && is_own(conn, server, c)? {
        drop_local_favorites(conn, server)?;
    }
    Ok(classify(existing, &updated_at))
}

/// True when a collection belongs to the signed-in user (or the user is unknown).
fn is_own(conn: &Connection, server: ServerId, c: &Collection) -> rusqlite::Result<bool> {
    let (username, user_id) = server_user(conn, server)?;
    Ok(match (&username, user_id, &c.owner_username, c.user_id) {
        (_, Some(me), _, Some(owner)) => me == owner,
        (Some(me), _, Some(owner), _) => me == owner,
        _ => true,
    })
}

/// The signed-in user's name and id from the `server` row.
pub fn server_user(
    conn: &Connection,
    server: ServerId,
) -> rusqlite::Result<(Option<String>, Option<i64>)> {
    Ok(conn
        .query_row(
            "SELECT username, user_id FROM server WHERE id = ?1",
            params![server.0],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or((None, None)))
}

/// SQL condition over a `collection c` that picks the signed-in user's
/// favourites collections (owned by the `server` row's username; any owner
/// when the username is unknown).
pub(crate) const OWN_FAVORITES: &str =
    "c.kind = 'regular' AND c.is_favorite = 1 AND c.removed_at IS NULL
     AND (c.owner IS NULL OR c.owner = (SELECT username FROM server WHERE id = c.server_id)
          OR (SELECT username FROM server WHERE id = c.server_id) IS NULL)";

/// The ids of the signed-in user's favourites collections in the mirror
/// (the server's, and the local stand-in when there is one).
pub fn favorite_collection_ids(conn: &Connection, server: ServerId) -> rusqlite::Result<Vec<i64>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT c.id FROM collection c WHERE c.server_id = ?1 AND {OWN_FAVORITES} ORDER BY c.id DESC"
    ))?;
    stmt.query_map(params![server.0], |r| r.get(0))?.collect()
}

/// Mark or unmark a game as a favourite in the mirror only. Without a known
/// favourites collection, a local stand-in (id 0) holds the membership.
pub fn set_local_favorite(
    conn: &Connection,
    server: ServerId,
    game: i64,
    favorite: bool,
) -> rusqlite::Result<()> {
    let ids = favorite_collection_ids(conn, server)?;
    if favorite {
        let target = match ids.iter().copied().find(|id| *id != LOCAL_FAVORITES_ID) {
            Some(id) => id,
            None => {
                conn.execute(
                    "INSERT OR IGNORE INTO collection (server_id, kind, id, name, is_favorite)
                     VALUES (?1, 'regular', ?2, 'Favourites', 1)",
                    params![server.0, LOCAL_FAVORITES_ID],
                )?;
                LOCAL_FAVORITES_ID
            }
        };
        conn.execute(
            "INSERT OR IGNORE INTO collection_game (server_id, kind, collection_id, game_id)
             VALUES (?1, 'regular', ?2, ?3)",
            params![server.0, target, game],
        )?;
    } else {
        for id in ids {
            conn.execute(
                "DELETE FROM collection_game
                 WHERE server_id = ?1 AND kind = 'regular' AND collection_id = ?2 AND game_id = ?3",
                params![server.0, id, game],
            )?;
        }
    }
    Ok(())
}

fn drop_local_favorites(conn: &Connection, server: ServerId) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM collection_game WHERE server_id = ?1 AND kind = 'regular' AND collection_id = ?2",
        params![server.0, LOCAL_FAVORITES_ID],
    )?;
    conn.execute(
        "DELETE FROM collection WHERE server_id = ?1 AND kind = 'regular' AND id = ?2",
        params![server.0, LOCAL_FAVORITES_ID],
    )?;
    Ok(())
}

// ---- firmware -------------------------------------------------------------------

/// Replace the firmware list with the server's.
pub fn replace_firmware(
    conn: &Connection,
    server: ServerId,
    list: &[Firmware],
) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM firmware WHERE server_id = ?1",
        params![server.0],
    )?;
    let mut insert = conn.prepare_cached(
        "INSERT OR REPLACE INTO firmware (server_id, id, platform_id, file_name, file_path, size, crc, md5,
                                          sha1, is_verified, missing_from_fs, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    )?;
    for f in list {
        insert.execute(params![
            server.0,
            f.id.0,
            f.platform_id.0,
            f.file_name,
            f.file_path,
            f.file_size_bytes.max(0),
            f.crc_hash.as_deref().map(str::to_lowercase),
            f.md5_hash.as_deref().map(str::to_lowercase),
            f.sha1_hash.as_deref().map(str::to_lowercase),
            f.is_verified,
            f.missing_from_fs,
            opt_ts(&f.updated_at),
        ])?;
    }
    Ok(())
}

// ---- watermarks, jobs and the server row ------------------------------------------

/// The newest server `updated_at` seen for an entity.
pub fn watermark(
    conn: &Connection,
    server: ServerId,
    entity: &str,
) -> rusqlite::Result<Option<DateTime<Utc>>> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM sync_watermark WHERE server_id = ?1 AND entity = ?2",
            params![server.0, entity],
            |r| r.get(0),
        )
        .optional()?;
    Ok(value.as_deref().and_then(parse_ts))
}

/// Raise an entity's watermark to `value` (never lowers it).
pub fn bump_watermark(
    conn: &Connection,
    server: ServerId,
    entity: &str,
    value: Option<DateTime<Utc>>,
) -> rusqlite::Result<()> {
    let Some(value) = value else { return Ok(()) };
    if watermark(conn, server, entity)?.is_some_and(|old| old >= value) {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO sync_watermark (server_id, entity, value) VALUES (?1, ?2, ?3)
         ON CONFLICT (server_id, entity) DO UPDATE SET value = excluded.value",
        params![server.0, entity, ts(&value)],
    )?;
    Ok(())
}

/// When a periodic job last ran.
pub fn job_last_run(
    conn: &Connection,
    server: ServerId,
    job: &str,
) -> rusqlite::Result<Option<DateTime<Utc>>> {
    let value: Option<String> = conn
        .query_row(
            "SELECT last_run_at FROM library_job WHERE server_id = ?1 AND job = ?2",
            params![server.0, job],
            |r| r.get(0),
        )
        .optional()?;
    Ok(value.as_deref().and_then(parse_ts))
}

/// Record that a periodic job ran now.
pub fn mark_job(conn: &Connection, server: ServerId, job: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO library_job (server_id, job, last_run_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (server_id, job) DO UPDATE SET last_run_at = excluded.last_run_at",
        params![server.0, job, now()],
    )?;
    Ok(())
}

// ---- removals ---------------------------------------------------------------------

/// What to do with games the server no longer lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovalPlan {
    /// Nothing is missing.
    Nothing,
    /// Mark these as removed.
    Apply(Vec<i64>),
    /// More than 20% of the library would vanish: ask the user first.
    Hold(Vec<i64>),
}

/// Decide which games to mark removed: those in the mirror (`local`, not yet
/// removed) that are missing from the server's identifiers. If more than
/// 20% of the library would disappear at once, hold them back unless
/// `allow_mass_removal` (the user confirmed).
pub fn plan_removals(
    local: &BTreeSet<i64>,
    remote: &HashSet<i64>,
    allow_mass_removal: bool,
) -> RemovalPlan {
    let gone: Vec<i64> = local
        .iter()
        .copied()
        .filter(|id| !remote.contains(id))
        .collect();
    if gone.is_empty() {
        RemovalPlan::Nothing
    } else if !allow_mass_removal && gone.len() * 5 > local.len() {
        RemovalPlan::Hold(gone)
    } else {
        RemovalPlan::Apply(gone)
    }
}

/// The ids of the games in the mirror that are not marked removed.
pub fn live_game_ids(conn: &Connection, server: ServerId) -> rusqlite::Result<BTreeSet<i64>> {
    let mut stmt =
        conn.prepare("SELECT id FROM game WHERE server_id = ?1 AND removed_at IS NULL")?;
    stmt.query_map(params![server.0], |r| r.get(0))?.collect()
}

/// Mark games removed. Installed copies become `Orphaned` ("No longer on the
/// server"); their files are never touched. Returns how many were marked.
pub fn mark_games_removed(
    conn: &Connection,
    server: ServerId,
    ids: &[i64],
) -> rusqlite::Result<u32> {
    let when = now();
    let mut mark = conn.prepare_cached(
        "UPDATE game SET removed_at = ?3 WHERE server_id = ?1 AND id = ?2 AND removed_at IS NULL",
    )?;
    let mut orphan = conn.prepare_cached(
        "UPDATE install SET state = 'orphaned' WHERE server_id = ?1 AND game_id = ?2 AND state = 'installed'",
    )?;
    let mut n = 0;
    for id in ids {
        n += mark.execute(params![server.0, id, when])? as u32;
        orphan.execute(params![server.0, id])?;
    }
    Ok(n)
}

/// Mark platforms the server no longer lists as removed.
pub fn mark_platforms_removed(
    conn: &Connection,
    server: ServerId,
    remote: &HashSet<i64>,
) -> rusqlite::Result<u32> {
    let mut stmt =
        conn.prepare("SELECT id FROM platform WHERE server_id = ?1 AND removed_at IS NULL")?;
    let local: Vec<i64> = stmt
        .query_map(params![server.0], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let when = now();
    let mut n = 0;
    for id in local.into_iter().filter(|id| !remote.contains(id)) {
        n += conn.execute(
            "UPDATE platform SET removed_at = ?3 WHERE server_id = ?1 AND id = ?2",
            params![server.0, id, when],
        )? as u32;
    }
    Ok(n)
}

/// Mark collections of one kind the server no longer lists as removed. The
/// local favourites stand-in is left alone.
pub fn mark_collections_removed(
    conn: &Connection,
    server: ServerId,
    kind: &str,
    remote: &HashSet<i64>,
) -> rusqlite::Result<u32> {
    let mut stmt = conn.prepare(
        "SELECT id FROM collection WHERE server_id = ?1 AND kind = ?2 AND removed_at IS NULL AND id > 0",
    )?;
    let local: Vec<i64> = stmt
        .query_map(params![server.0, kind], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let when = now();
    let mut n = 0;
    for id in local.into_iter().filter(|id| !remote.contains(id)) {
        n += conn.execute(
            "UPDATE collection SET removed_at = ?4 WHERE server_id = ?1 AND kind = ?2 AND id = ?3",
            params![server.0, kind, id, when],
        )? as u32;
    }
    Ok(n)
}
