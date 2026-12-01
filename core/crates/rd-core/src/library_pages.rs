//! The Library pages' read models (design 05 §5.3): the folders shown with
//! the platforms (All games, the smart folders and RomM's collections), the
//! jump index of a list (L3/R3, 05 §5.1), the rows of the rows layout, and
//! the short summary the list layout's details pane shows.
//!
//! Everything is a plain read of the mirror: nothing here waits for the
//! server, so the pages can ask as focus moves. The decisions (which rows a
//! page has, where a jump lands, how keys group) are pure functions with
//! table-driven tests.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use rd_library::query::{self, CollectionRow, GameQuery, Sort};
use rd_model::GameId;

pub use rd_library::query::{JumpKind, jump_kind, letter_of};

use crate::account::Account;
use crate::art::{self, HERO_WIDTH, TILE_WIDTH};
use crate::error::{CoreError, Result};
use crate::home::SmartFolder;
use crate::home::resolve::{collection_query, smart_query};
use crate::views::{GameTileView, SyncBadge};
use crate::{Core, Shared, browse, queries};

/// Covers a folder card shows.
pub const FOLDER_COVERS: u32 = 4;
/// Genre rows the rows layout shows at most.
pub const MAX_GENRE_ROWS: usize = 8;
/// A genre needs this many games for a row of its own.
pub const GENRE_ROW_MIN: u32 = 2;

fn lib<T>(r: anyhow::Result<T>) -> Result<T> {
    r.map_err(CoreError::from_anyhow)
}

// ---------------------------------------------------------------- folders

/// What a folder on the Library page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderKind {
    /// Every game.
    AllGames,
    Smart(SmartFolder),
    /// A RomM collection by its server id; `smart` for RomM's rule-based
    /// ones.
    Collection {
        id: i64,
        smart: bool,
    },
}

/// A folder card: what it shows and the games page it opens.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryFolderView {
    pub kind: FolderKind,
    /// A collection's name; `None` for the folders the UI names.
    pub name: Option<String>,
    pub description: Option<String>,
    /// ARGB for collections; `None` for the folders the theme colours.
    pub color: Option<u32>,
    /// Games in it.
    pub count: u32,
    /// Cached covers of its first games (up to [`FOLDER_COVERS`]), in its
    /// own order; the rest are fetched in the background.
    pub cover_paths: Vec<PathBuf>,
    /// The games page it opens.
    pub query: GameQuery,
}

/// The Library page's folders, by section.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryFoldersView {
    /// All games, then the smart folders that have games.
    pub smart: Vec<LibraryFolderView>,
    /// Regular collections, then smart ones, each by name; empty ones and
    /// favourites collections (the Favourites smart folder) left out.
    pub collections: Vec<LibraryFolderView>,
}

/// The smart folders in the order the Library page shows them.
pub const SMART_FOLDERS: [SmartFolder; 5] = [
    SmartFolder::ContinuePlaying,
    SmartFolder::Favorites,
    SmartFolder::RecentlyAdded,
    SmartFolder::Installed,
    SmartFolder::NeverPlayed,
];

/// The games page a folder opens.
pub fn folder_query(kind: FolderKind) -> GameQuery {
    match kind {
        FolderKind::AllGames => GameQuery::default(),
        FolderKind::Smart(f) => smart_query(f),
        FolderKind::Collection { id, smart } => GameQuery {
            collection_id: Some(if smart { -id } else { id }),
            ..GameQuery::default()
        },
    }
}

fn folders(s: &Shared) -> Result<LibraryFoldersView> {
    let a = s.require_account()?;
    let server = a.server_id;
    let (smart, collections) = s.with_db(|c| {
        let count = |q: &GameQuery| lib(query::games(c, server, q, 0, 0)).map(|(n, _)| n);
        let covers = |q: &GameQuery| -> Result<Vec<PathBuf>> {
            let (_, rows) = lib(query::games(c, server, q, 0, FOLDER_COVERS))?;
            Ok(rows
                .iter()
                .filter_map(|r| a.art.get(r.cover_small.as_deref(), TILE_WIDTH))
                .collect())
        };
        let mut smart = Vec::new();
        let kinds =
            std::iter::once(FolderKind::AllGames).chain(SMART_FOLDERS.map(FolderKind::Smart));
        for kind in kinds {
            let q = folder_query(kind);
            let n = count(&q)?;
            if n == 0 && kind != FolderKind::AllGames {
                continue;
            }
            smart.push(LibraryFolderView {
                kind,
                name: None,
                description: None,
                color: None,
                count: n,
                cover_paths: covers(&q)?,
                query: q,
            });
        }
        let rows: Vec<CollectionRow> = lib(query::collections(c, server))?;
        let mut collections = Vec::new();
        // A favourites collection is the Favourites smart folder.
        for row in rows
            .into_iter()
            .filter(|r| r.game_count > 0 && !r.is_favorite)
        {
            let q = collection_query(&row);
            collections.push(LibraryFolderView {
                kind: FolderKind::Collection {
                    id: row.id,
                    smart: row.is_smart,
                },
                color: Some(art::color_for(&row.name)),
                cover_paths: covers(&q)?,
                name: Some(row.name),
                description: row.description.filter(|d| !d.trim().is_empty()),
                count: row.game_count,
                query: q,
            });
        }
        Ok((smart, collections))
    })?;
    Ok(LibraryFoldersView { smart, collections })
}

// ---------------------------------------------------------------- jumps

/// One run of games that share a jump key, in list order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jump {
    /// The letter, year or month (`""` for games with none).
    pub key: String,
    /// The position of its first game in the list.
    pub offset: u32,
    pub count: u32,
}

/// Where L3/R3 can jump to in one list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpIndex {
    pub kind: JumpKind,
    pub jumps: Vec<Jump>,
    /// Games in the list.
    pub total: u32,
}

/// Runs of equal keys, in order. A key that comes back later (symbols
/// sort both before A and after Z) starts a run of its own.
pub fn jump_runs(keys: impl IntoIterator<Item = String>) -> Vec<Jump> {
    let mut runs: Vec<Jump> = Vec::new();
    for (i, key) in keys.into_iter().enumerate() {
        match runs.last_mut() {
            Some(last) if last.key == key => last.count += 1,
            _ => runs.push(Jump {
                key,
                offset: i as u32,
                count: 1,
            }),
        }
    }
    runs
}

/// Where a jump from `position` lands: forward, the start of the next run;
/// back, the start of the run before the current one (or of the first run,
/// from inside it). `None` when there is nowhere to go.
pub fn jump_from(jumps: &[Jump], position: u32, forward: bool) -> Option<&Jump> {
    // The run holding `position` (the last one past the end).
    let current = jumps
        .iter()
        .rposition(|j| j.offset <= position)
        .unwrap_or(0);
    if forward {
        jumps.get(current + 1)
    } else if current > 0 {
        jumps.get(current - 1)
    } else {
        jumps.first().filter(|j| j.offset < position)
    }
}

fn jump_index(s: &Shared, q: &GameQuery) -> Result<JumpIndex> {
    let a = s.require_account()?;
    let keys = s.with_db(|c| lib(query::jump_keys(c, a.server_id, q)))?;
    let total = keys.len() as u32;
    Ok(JumpIndex {
        kind: query::jump_kind(q.sort),
        jumps: jump_runs(keys),
        total,
    })
}

// ---------------------------------------------------------------- rows

/// What a row of the rows layout holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    /// Played games, latest first.
    ContinuePlaying,
    Installed,
    /// One genre.
    Genre(String),
    /// Newest on the server first.
    RecentlyAdded,
    /// Everything on the page, in its own order.
    All,
}

/// A row: its games are the ones `query` lists.
#[derive(Debug, Clone, PartialEq)]
pub struct RowPlan {
    pub kind: RowKind,
    pub query: GameQuery,
    /// Games in the row.
    pub total: u32,
}

/// What the rows are chosen from: counts within the page's games.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RowFacts {
    pub total: u32,
    /// Played on any device.
    pub played: u32,
    pub installed: u32,
    /// Genres with their games, most first.
    pub genres: Vec<(String, u32)>,
}

/// The rows of a page whose games `base` lists (Argosy's rows, 05 §5.3):
/// Continue playing, Installed, a row per genre (the largest
/// [`MAX_GENRE_ROWS`] with at least [`GENRE_ROW_MIN`] games), Recently
/// added, then everything. A filtering row is left out when it is empty or
/// holds every game (it would repeat the last row); Recently added is left
/// out when the page is already in that order.
pub fn plan_rows(base: &GameQuery, facts: &RowFacts) -> Vec<RowPlan> {
    let mut rows = Vec::new();
    if facts.total == 0 {
        return rows;
    }
    let mut filter = |kind: RowKind, query: GameQuery, count: u32| {
        if count > 0 && count < facts.total {
            rows.push(RowPlan {
                kind,
                query,
                total: count,
            });
        }
    };
    if base.played != Some(false) {
        filter(
            RowKind::ContinuePlaying,
            GameQuery {
                played: Some(true),
                sort: Sort::LastPlayed,
                reverse: false,
                ..base.clone()
            },
            facts.played,
        );
    }
    if !base.installed_only {
        filter(
            RowKind::Installed,
            GameQuery {
                installed_only: true,
                ..base.clone()
            },
            facts.installed,
        );
    }
    if base.genre.is_none() {
        for (genre, count) in facts
            .genres
            .iter()
            .filter(|(_, n)| *n >= GENRE_ROW_MIN)
            .take(MAX_GENRE_ROWS)
        {
            filter(
                RowKind::Genre(genre.clone()),
                GameQuery {
                    genre: Some(genre.clone()),
                    ..base.clone()
                },
                *count,
            );
        }
    }
    if base.sort != Sort::RecentlyAdded || base.reverse {
        rows.push(RowPlan {
            kind: RowKind::RecentlyAdded,
            query: GameQuery {
                sort: Sort::RecentlyAdded,
                reverse: false,
                ..base.clone()
            },
            total: facts.total,
        });
    }
    rows.push(RowPlan {
        kind: RowKind::All,
        query: base.clone(),
        total: facts.total,
    });
    rows
}

fn rows(s: &Shared, base: &GameQuery) -> Result<Vec<RowPlan>> {
    let a = s.require_account()?;
    let server = a.server_id;
    let facts = s.with_db(|c| {
        let count = |q: GameQuery| lib(query::games(c, server, &q, 0, 0)).map(|(n, _)| n);
        Ok(RowFacts {
            total: count(base.clone())?,
            played: count(GameQuery {
                played: Some(true),
                ..base.clone()
            })?,
            installed: count(GameQuery {
                installed_only: true,
                ..base.clone()
            })?,
            genres: lib(query::genre_counts(
                c,
                server,
                base,
                (MAX_GENRE_ROWS * 2) as u32,
            ))?,
        })
    })?;
    Ok(plan_rows(base, &facts))
}

// ---------------------------------------------------------------- summary

/// What the list layout's details pane shows about the focused game, from
/// the mirror and the vault only (the game page asks the server).
#[derive(Debug, Clone, PartialEq)]
pub struct GameSummaryView {
    pub tile: GameTileView,
    pub summary: Option<String>,
    pub release_year: Option<i32>,
    pub genres: Vec<String>,
    /// Across all devices when the server's figure is known, else on this
    /// one.
    pub playtime_minutes: u32,
    /// The save status: the game's sync badge.
    pub save: SyncBadge,
    /// Save lines (slots) in the vault.
    pub save_slots: u32,
    /// When a save last agreed with the server.
    pub last_synced: Option<DateTime<Utc>>,
    /// The cached large cover, if any (not fetched from here).
    pub hero_path: Option<PathBuf>,
}

/// The playtime a game page and the details pane show.
pub(crate) fn playtime(s: &Shared, a: &Account, id: GameId) -> Result<u32> {
    let (all, unsent) = s.with_db(|c| browse::local_minutes(c, a.server_id, id))?;
    let server = a
        .server_playtime
        .lock()
        .ok()
        .and_then(|p| p.get(&id).copied());
    Ok(match server {
        Some(m) => m + unsent,
        None => all,
    })
}

fn game_summary(s: &Shared, id: GameId) -> Result<GameSummaryView> {
    let a = s.require_account()?;
    let (row, text) = s.with_db(|c| {
        Ok((
            lib(query::game(c, a.server_id, id))?,
            lib(query::game_text(c, a.server_id, id))?,
        ))
    })?;
    let row = row.ok_or(CoreError::UnknownGame(id.0))?;
    let text = text.unwrap_or_default();
    let hero_path = a.art.cached(row.cover_large.as_deref(), HERO_WIDTH);
    let release_year = row.release_year;
    let tile = browse::tiles(s, &a, vec![row])?
        .into_iter()
        .next()
        .ok_or(CoreError::UnknownGame(id.0))?;
    let saves = queries::game_saves(s, id)?;
    Ok(GameSummaryView {
        save: tile.sync,
        save_slots: saves.len() as u32,
        last_synced: saves.iter().filter_map(|l| l.last_synced).max(),
        playtime_minutes: playtime(s, &a, id)?,
        summary: text.summary,
        genres: text.genres,
        release_year,
        hero_path,
        tile,
    })
}

// ---------------------------------------------------------------- commands

impl Core {
    /// The Library page's folders: All games, the smart folders and the
    /// collections, with counts and a few covers.
    pub fn library_folders(&self) -> Result<LibraryFoldersView> {
        folders(&self.shared)
    }

    /// Where L3/R3 can jump to in the list `query` gives.
    pub fn library_jump_index(&self, query: &GameQuery) -> Result<JumpIndex> {
        jump_index(&self.shared, query)
    }

    /// The rows layout's rows for a page whose games `query` lists.
    pub fn library_rows(&self, query: &GameQuery) -> Result<Vec<RowPlan>> {
        rows(&self.shared, query)
    }

    /// The details pane's summary of one game, without asking the server.
    pub fn game_summary(&self, game: GameId) -> Result<GameSummaryView> {
        game_summary(&self.shared, game)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jumps(spec: &[(&str, u32)]) -> Vec<Jump> {
        let mut offset = 0;
        spec.iter()
            .map(|(key, count)| {
                let j = Jump {
                    key: (*key).to_owned(),
                    offset,
                    count: *count,
                };
                offset += count;
                j
            })
            .collect()
    }

    /// Keys in list order, and the runs they make.
    type RunCase = (&'static [&'static str], &'static [(&'static str, u32)]);

    #[test]
    fn keys_group_into_runs() {
        let cases: &[RunCase] = &[
            (&[], &[]),
            (&["A"], &[("A", 1)]),
            (
                &["A", "A", "B", "C", "C", "C"],
                &[("A", 2), ("B", 1), ("C", 3)],
            ),
            // Symbols sort before A and after Z: two runs of "#".
            (
                &["#", "A", "Z", "#", "#"],
                &[("#", 1), ("A", 1), ("Z", 1), ("#", 2)],
            ),
            (&["1994", "1994", "", ""], &[("1994", 2), ("", 2)]),
        ];
        for (keys, want) in cases {
            let got = jump_runs(keys.iter().map(|k| (*k).to_owned()));
            assert_eq!(got, jumps(want), "{keys:?}");
        }
    }

    #[test]
    fn jumps_land_on_the_next_or_previous_run() {
        // A: 0–2, B: 3, C: 4–8, D: 9–10.
        let index = jumps(&[("A", 3), ("B", 1), ("C", 5), ("D", 2)]);
        // (position, forward, landing key)
        let cases: &[(u32, bool, Option<&str>)] = &[
            (0, true, Some("B")),
            (2, true, Some("B")),
            (3, true, Some("C")),
            (6, true, Some("D")),
            (9, true, None),
            (10, true, None),
            (10, false, Some("C")),
            (9, false, Some("C")),
            (6, false, Some("B")),
            (4, false, Some("B")),
            (3, false, Some("A")),
            // Inside the first run: back to its start, then nowhere.
            (2, false, Some("A")),
            (0, false, None),
            // Past the end (a list that shrank): from the last run.
            (40, true, None),
            (40, false, Some("C")),
        ];
        for (position, forward, want) in cases {
            let got = jump_from(&index, *position, *forward).map(|j| j.key.as_str());
            assert_eq!(got, *want, "from {position}, forward: {forward}");
        }
        assert_eq!(jump_from(&[], 0, true), None);
        assert_eq!(jump_from(&[], 0, false), None);
    }

    fn facts(total: u32, played: u32, installed: u32, genres: &[(&str, u32)]) -> RowFacts {
        RowFacts {
            total,
            played,
            installed,
            genres: genres.iter().map(|(g, n)| ((*g).to_owned(), *n)).collect(),
        }
    }

    fn kinds(rows: &[RowPlan]) -> Vec<String> {
        rows.iter()
            .map(|r| match &r.kind {
                RowKind::ContinuePlaying => "continue".to_owned(),
                RowKind::Installed => "installed".to_owned(),
                RowKind::Genre(g) => format!("genre:{g}"),
                RowKind::RecentlyAdded => "added".to_owned(),
                RowKind::All => "all".to_owned(),
            })
            .collect()
    }

    #[test]
    fn rows_follow_the_page() {
        let platform = GameQuery {
            platform_id: Some(2),
            ..GameQuery::default()
        };
        let played = smart_query(SmartFolder::ContinuePlaying);
        let installed = smart_query(SmartFolder::Installed);
        let added = smart_query(SmartFolder::RecentlyAdded);
        let never = smart_query(SmartFolder::NeverPlayed);
        let many: Vec<(String, u32)> = (0..12).map(|i| (format!("G{i}"), 20 - i as u32)).collect();
        let many: Vec<(&str, u32)> = many.iter().map(|(g, n)| (g.as_str(), *n)).collect();
        let cases: Vec<(&str, &GameQuery, RowFacts, Vec<&str>)> = vec![
            (
                "a platform",
                &platform,
                facts(40, 6, 10, &[("RPG", 12), ("Racing", 2), ("Puzzle", 1)]),
                vec![
                    "continue",
                    "installed",
                    "genre:RPG",
                    "genre:Racing",
                    "added",
                    "all",
                ],
            ),
            (
                "nothing played or installed",
                &platform,
                facts(40, 0, 0, &[]),
                vec!["added", "all"],
            ),
            (
                "everything installed: no Installed row",
                &platform,
                facts(5, 2, 5, &[("RPG", 5)]),
                vec!["continue", "added", "all"],
            ),
            (
                "Continue playing: no Continue playing row",
                &played,
                facts(8, 8, 3, &[("RPG", 4)]),
                vec!["installed", "genre:RPG", "added", "all"],
            ),
            (
                "Installed: no Installed row",
                &installed,
                facts(8, 2, 8, &[]),
                vec!["continue", "added", "all"],
            ),
            (
                "Recently added: no second Recently added",
                &added,
                facts(8, 2, 3, &[]),
                vec!["continue", "installed", "all"],
            ),
            (
                "Never played: no Continue playing",
                &never,
                facts(8, 0, 3, &[]),
                vec!["installed", "added", "all"],
            ),
            (
                "at most eight genres",
                &platform,
                facts(100, 0, 0, &many),
                vec![
                    "genre:G0", "genre:G1", "genre:G2", "genre:G3", "genre:G4", "genre:G5",
                    "genre:G6", "genre:G7", "added", "all",
                ],
            ),
            ("empty", &platform, facts(0, 0, 0, &[]), vec![]),
        ];
        for (name, base, f, want) in cases {
            assert_eq!(kinds(&plan_rows(base, &f)), want, "{name}");
        }
    }

    #[test]
    fn row_queries_narrow_the_page() {
        let base = GameQuery {
            platform_id: Some(3),
            favorites_only: true,
            sort: Sort::Name,
            reverse: true,
            ..GameQuery::default()
        };
        let rows = plan_rows(&base, &facts(10, 4, 3, &[("RPG", 5)]));
        let by = |k: RowKind| rows.iter().find(|r| r.kind == k).unwrap();
        let cont = by(RowKind::ContinuePlaying);
        assert_eq!(
            (
                cont.query.played,
                cont.query.sort,
                cont.query.reverse,
                cont.total
            ),
            (Some(true), Sort::LastPlayed, false, 4)
        );
        assert!(cont.query.favorites_only && cont.query.platform_id == Some(3));
        let inst = by(RowKind::Installed);
        assert!(inst.query.installed_only && inst.query.reverse);
        let rpg = by(RowKind::Genre("RPG".into()));
        assert_eq!(rpg.query.genre.as_deref(), Some("RPG"));
        assert_eq!(rpg.total, 5);
        let added = by(RowKind::RecentlyAdded);
        assert_eq!(
            (added.query.sort, added.query.reverse),
            (Sort::RecentlyAdded, false)
        );
        assert_eq!(by(RowKind::All).query, base);
    }

    #[test]
    fn folders_open_their_games() {
        assert_eq!(folder_query(FolderKind::AllGames), GameQuery::default());
        assert_eq!(
            folder_query(FolderKind::Smart(SmartFolder::Favorites)),
            smart_query(SmartFolder::Favorites)
        );
        assert_eq!(
            folder_query(FolderKind::Collection {
                id: 4,
                smart: false
            })
            .collection_id,
            Some(4)
        );
        assert_eq!(
            folder_query(FolderKind::Collection { id: 4, smart: true }).collection_id,
            Some(-4),
            "smart collections are asked for by minus their id"
        );
    }
}
