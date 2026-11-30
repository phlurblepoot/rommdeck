//! The library's read models for screens (design 02 §2.8): Home, platform
//! folders, pages of games, game pages and library folders. Plain reads of
//! the mirror; artwork that is not cached yet is fetched in the background
//! ([`crate::art`]).

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rd_db::rusqlite::{Connection, params};
use rd_library::{query, roots};
use rd_model::{GameId, ServerId};
use rd_romm::PlaySessionQuery;

use crate::account::Account;
use crate::art::{self, HERO_WIDTH, LOGO_WIDTH, SHOT_WIDTH, TILE_WIDTH};
use crate::error::{CoreError, Result};
use crate::views::*;
use crate::{Shared, queries};

/// Games on Home's "Recently played" row (besides "Continue playing").
const RECENT: u32 = 10;
/// Games on Home's "Recently added" row.
const ADDED: u32 = 10;
/// How long a game page waits for the server the first time it opens.
const DETAIL_WAIT: Duration = Duration::from_secs(5);

/// Each game's sync badge, from the vault, the ledger and pending work.
fn badges(c: &Connection, server: ServerId) -> Result<HashMap<i64, SyncBadge>> {
    let mut out: HashMap<i64, SyncBadge> = HashMap::new();
    let ids = |sql: &str, badge: SyncBadge, out: &mut HashMap<i64, SyncBadge>| -> Result<()> {
        let mut stmt = c.prepare(sql)?;
        for id in stmt.query_map(params![server.0], |r| r.get::<_, i64>(0))? {
            out.entry(id?).or_insert(badge);
        }
        Ok(())
    };
    // Strongest first: the first badge a game gets stays.
    ids(
        "SELECT DISTINCT game_id FROM pending_conflict WHERE server_id = ?1 AND resolved_at IS NULL",
        SyncBadge::Conflict,
        &mut out,
    )?;
    ids(
        "SELECT game_id FROM sync_pending WHERE server_id = ?1 AND reason = 'offline'",
        SyncBadge::Offline,
        &mut out,
    )?;
    ids(
        "SELECT game_id FROM sync_pending WHERE server_id = ?1
           AND reason NOT IN ('offline', 'conflict', 'busy', 'deferred')
         UNION SELECT game_id FROM save_version WHERE server_id = ?1 AND is_head = 1 AND dirty = 1",
        SyncBadge::Pending,
        &mut out,
    )?;
    ids(
        "SELECT DISTINCT game_id FROM sync_ledger WHERE server_id = ?1",
        SyncBadge::Synced,
        &mut out,
    )?;
    Ok(out)
}

/// Why each failed download failed.
fn install_errors(c: &Connection, server: ServerId) -> Result<HashMap<i64, String>> {
    let mut stmt = c.prepare(
        "SELECT game_id, error FROM install WHERE server_id = ?1 AND state = 'failed' AND error IS NOT NULL",
    )?;
    let rows = stmt
        .query_map(params![server.0], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rd_db::rusqlite::Result<HashMap<i64, String>>>()?;
    Ok(rows)
}

/// Tiles for mirror rows; covers that are not cached are fetched.
pub fn tiles(s: &Shared, a: &Account, rows: Vec<GameRow>) -> Result<Vec<GameTileView>> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let (badges, errors) =
        s.with_db(|c| Ok((badges(c, a.server_id)?, install_errors(c, a.server_id)?)))?;
    Ok(rows
        .into_iter()
        .map(|game| {
            let cover = game.cover_small.as_deref();
            GameTileView {
                cover_path: a.art.get(cover, TILE_WIDTH),
                color: a
                    .art
                    .color(cover)
                    .unwrap_or_else(|| art::color_for(&game.name)),
                sync: badges.get(&game.id).copied().unwrap_or(SyncBadge::None),
                install_error: errors.get(&game.id).cloned(),
                game,
            }
        })
        .collect())
}

/// One game's tile, if the mirror has it.
pub fn game(s: &Shared, a: &Account, id: GameId) -> Result<Option<GameTileView>> {
    let row = s.with_db(|c| query::game(c, a.server_id, id).map_err(CoreError::from_anyhow))?;
    Ok(tiles(s, a, row.into_iter().collect())?.into_iter().next())
}

pub fn platforms(s: &Shared) -> Result<Vec<PlatformView>> {
    let a = s.require_account()?;
    let rows = s.with_db(|c| query::platforms(c, a.server_id).map_err(CoreError::from_anyhow))?;
    Ok(rows
        .into_iter()
        .map(|platform| PlatformView {
            logo_path: a.art.get(platform.logo_path.as_deref(), LOGO_WIDTH),
            color: art::platform_color(&platform.slug),
            platform,
        })
        .collect())
}

pub fn home(s: &Shared) -> Result<HomeView> {
    let a = s.require_account()?;
    let (recent, added) = s.with_db(|c| {
        Ok((
            query::recently_played(c, a.server_id, RECENT + 1).map_err(CoreError::from_anyhow)?,
            query::recently_added(c, a.server_id, ADDED).map_err(CoreError::from_anyhow)?,
        ))
    })?;
    let mut recent = tiles(s, &a, recent)?.into_iter();
    Ok(HomeView {
        continue_playing: recent.next(),
        recently_played: recent.collect(),
        recently_added: tiles(s, &a, added)?,
        platforms: platforms(s)?,
        sync_progress: s.library_progress(),
    })
}

/// A page of games and the total that match.
pub fn games(
    s: &Shared,
    q: &GameQuery,
    offset: u32,
    limit: u32,
) -> Result<(u32, Vec<GameTileView>)> {
    let a = s.require_account()?;
    let (total, rows) = s.with_db(|c| {
        query::games(c, a.server_id, q, offset, limit).map_err(CoreError::from_anyhow)
    })?;
    Ok((total, tiles(s, &a, rows)?))
}

/// Minutes of play on this device: all of it, and what the server has not
/// been sent yet.
fn local_minutes(c: &Connection, server: ServerId, game: GameId) -> Result<(u32, u32)> {
    let (all, unsent): (i64, i64) = c.query_row(
        "SELECT COALESCE(SUM(duration_ms), 0), COALESCE(SUM(CASE WHEN uploaded_at IS NULL THEN duration_ms END), 0)
         FROM play_session
         WHERE server_id = ?1 AND game_id = ?2 AND ended_at IS NOT NULL
           AND COALESCE(end_reason, '') != 'discarded'",
        params![server.0, game.0],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let min = |ms: i64| (ms.max(0) / 60_000) as u32;
    Ok((min(all), min(unsent)))
}

/// The first time a game page opens in a run, its detail and play time
/// come from the server (when it answers in time); later opens use the cache.
async fn fetch_once(s: &Shared, a: &Account, id: GameId) {
    let first = a.details_fetched.lock().is_ok_and(|mut f| f.insert(id));
    if !first || !s.is_online() {
        return;
    }
    let sessions = PlaySessionQuery {
        rom_id: Some(id),
        ..PlaySessionQuery::default()
    };
    let (detail, played) = tokio::join!(
        tokio::time::timeout(DETAIL_WAIT, a.library.service().fetch_detail(id)),
        tokio::time::timeout(DETAIL_WAIT, a.client.play_sessions(&sessions)),
    );
    let ok = match detail {
        Ok(Ok(_)) => true,
        Ok(Err(e)) => {
            let e = CoreError::from_anyhow(e);
            if e.is_offline() {
                s.set_online(false);
            }
            tracing::debug!(game = id.0, error = %e, "game detail not fetched");
            false
        }
        Err(_) => false,
    };
    if let Ok(Ok(list)) = played {
        let ms: i64 = list.iter().map(|p| p.duration_ms.max(0)).sum();
        if let Ok(mut p) = a.server_playtime.lock() {
            p.insert(id, (ms / 60_000) as u32);
        }
    }
    if !ok && let Ok(mut f) = a.details_fetched.lock() {
        // Try again next time.
        f.remove(&id);
    }
}

pub async fn game_detail(s: &Arc<Shared>, id: GameId) -> Result<GameDetailView> {
    let a = s.require_account()?;
    fetch_once(s, &a, id).await;
    let (row, detail, files, (local_all, local_unsent)) = s.with_db(|c| {
        let row = query::game(c, a.server_id, id).map_err(CoreError::from_anyhow)?;
        let detail = query::detail_json(c, a.server_id, id).map_err(CoreError::from_anyhow)?;
        let files = query::game_files(c, a.server_id, id).map_err(CoreError::from_anyhow)?;
        Ok((row, detail, files, local_minutes(c, a.server_id, id)?))
    })?;
    let row = row.ok_or(CoreError::UnknownGame(id.0))?;
    let rom: Option<rd_romm::Rom> = detail.and_then(|d| serde_json::from_value(d).ok());
    let hero_path = a.art.get(row.cover_large.as_deref(), HERO_WIDTH);
    let screenshot_paths = rom
        .as_ref()
        .map(|r| {
            r.merged_screenshots
                .iter()
                .filter_map(|p| a.art.get(Some(p), SHOT_WIDTH))
                .collect()
        })
        .unwrap_or_default();
    let server_minutes = a
        .server_playtime
        .lock()
        .ok()
        .and_then(|p| p.get(&id).copied());
    let playtime_minutes = match server_minutes {
        Some(m) => m + local_unsent,
        None => local_all,
    };
    let (summary, genres, companies, regions) = match rom {
        Some(r) => (
            r.summary.filter(|s| !s.trim().is_empty()),
            r.metadatum.genres,
            r.metadatum.companies,
            r.regions,
        ),
        None => (None, Vec::new(), Vec::new(), Vec::new()),
    };
    let size_bytes = row.size_bytes;
    let release_year = row.release_year;
    let tile = tiles(s, &a, vec![row])?
        .into_iter()
        .next()
        .ok_or(CoreError::UnknownGame(id.0))?;
    Ok(GameDetailView {
        tile,
        summary,
        release_year,
        genres,
        companies,
        regions,
        size_bytes,
        file_count: files.iter().filter(|f| f.is_game_content).count() as u32,
        hero_path,
        screenshot_paths,
        playtime_minutes,
        player: queries::game_player(s, id)?,
        saves: queries::game_saves(s, id)?,
    })
}

/// The library folders, with free space and what installed games use.
pub fn roots(s: &Shared) -> Result<Vec<RootView>> {
    let rows = s.with_db(|c| {
        let rows = roots::list(c).map_err(CoreError::from_anyhow)?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let used: i64 = c.query_row(
                "SELECT COALESCE(SUM(size_bytes), 0) FROM install
                 WHERE root_id = ?1 AND state IN ('installed', 'orphaned', 'missing')",
                [r.id],
                |row| row.get(0),
            )?;
            out.push((r, used.max(0) as u64));
        }
        Ok(out)
    })?;
    Ok(rows
        .into_iter()
        .map(|(r, used_by_games)| RootView {
            free_bytes: roots::free_bytes(Path::new(&r.path)).unwrap_or(0),
            id: r.id,
            path: r.path,
            used_by_games,
        })
        .collect())
}

/// Add a library folder (created when missing).
pub fn add_root(s: &Shared, path: &str) -> Result<i64> {
    let path = path.trim();
    if path.is_empty() {
        return Err(CoreError::Invalid("the folder path is empty".into()));
    }
    std::fs::create_dir_all(path)?;
    let id = s.with_db(|c| roots::add(c, path).map_err(CoreError::from_anyhow))?;
    Ok(id.0)
}

/// Ask for the covers of the games a user is likely to look at next:
/// installed ones and the Home rows.
pub fn prefetch_likely(s: &Shared, a: &Account) -> Result<()> {
    let rows = s.with_db(|c| {
        let mut rows =
            query::recently_played(c, a.server_id, RECENT + 1).map_err(CoreError::from_anyhow)?;
        rows.extend(query::recently_added(c, a.server_id, ADDED).map_err(CoreError::from_anyhow)?);
        let installed = GameQuery {
            installed_only: true,
            ..GameQuery::default()
        };
        rows.extend(
            query::games(c, a.server_id, &installed, 0, 200)
                .map_err(CoreError::from_anyhow)?
                .1,
        );
        Ok(rows)
    })?;
    a.art.request(
        rows.into_iter()
            .filter_map(|r| r.cover_small.map(|p| (p, TILE_WIDTH))),
    );
    Ok(())
}
