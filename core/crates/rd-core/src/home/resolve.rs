//! What each tile shows now (design 05 §5.2), read from the mirror: games
//! with their badges, folders with a colour and a count, and widget content.
//! Tiles whose game, platform or collection is gone resolve to nothing.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use rd_db::rusqlite::Connection;
use rd_library::query::{self, CollectionRow, GameQuery, Sort};
use rd_model::ServerId;

use super::model::{ScrollMode, SizeClass, SmartFolder, Tile, TileContent, TileSize, WidgetKind};
use crate::account::Account;
use crate::error::{CoreError, Result};
use crate::views::{DownloadView, GameTileView, PlatformView, SyncBadge, SyncProgress};
use crate::{Shared, art, browse, downloads, queries};

/// Games the Recently played widget shows.
pub const RECENT_WIDGET_GAMES: u32 = 8;

/// A folder tile: what it shows and the Library page it opens.
#[derive(Debug, Clone, PartialEq)]
pub struct FolderView {
    /// The platform's or collection's name. `None` for smart folders, which
    /// the UI names in the user's language.
    pub name: Option<String>,
    /// The platform's slug, for platform art.
    pub slug: Option<String>,
    /// ARGB. `None` for smart folders, which the theme colours.
    pub color: Option<u32>,
    pub logo_path: Option<PathBuf>,
    /// Games in it.
    pub count: u32,
    /// The Library page it opens.
    pub query: GameQuery,
}

/// What a widget shows.
#[derive(Debug, Clone, PartialEq)]
pub enum WidgetView {
    /// The most recently played game, if any.
    ContinuePlaying { game: Option<GameTileView> },
    /// Recently played games, newest first; without the one Continue
    /// playing shows when that widget is on Home too.
    RecentlyPlayed {
        games: Vec<GameTileView>,
        /// The Library page it opens (every played game, latest first).
        query: GameQuery,
    },
    /// The download queue: how many, and the first.
    Downloads {
        active: u32,
        current: Option<Box<DownloadView>>,
    },
    SyncStatus {
        online: bool,
        /// Games with saves waiting to sync (offline or pending).
        waiting: u32,
        /// Games with an open save conflict.
        conflicts: u32,
    },
    /// The UI draws the time.
    Clock,
    RommStats {
        games: u32,
        platforms: u32,
        collections: u32,
        installed: u32,
        server_version: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum TileView {
    Game(Box<GameTileView>),
    Folder(FolderView),
    Widget(WidgetView),
}

/// A tile on Home: where it is and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeTileView {
    pub tile: Tile,
    /// The size a resize steps to, `None` when the tile has one size.
    pub next_size: Option<TileSize>,
    pub view: TileView,
}

/// One size class's Home, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeLayoutView {
    pub class: SizeClass,
    pub zoom: u8,
    pub rows: u32,
    pub scroll: ScrollMode,
    /// Columns per page in Page Mode at this zoom.
    pub page_columns: u32,
    /// Columns the tiles span; whole pages in Page Mode.
    pub columns: u32,
    /// False while it is the untouched first-run layout.
    pub edited: bool,
    pub can_undo: bool,
    pub tiles: Vec<HomeTileView>,
    /// Set while a library sync runs.
    pub sync_progress: Option<SyncProgress>,
}

/// Something the add picker offers.
#[derive(Debug, Clone, PartialEq)]
pub struct AddOption {
    pub content: TileContent,
    /// Already on this Home (each tile appears once).
    pub on_home: bool,
    pub view: TileView,
}

/// The add picker, by section.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HomeAddView {
    pub widgets: Vec<AddOption>,
    pub smart_folders: Vec<AddOption>,
    pub platforms: Vec<AddOption>,
    pub collections: Vec<AddOption>,
    /// Matches for the search, or the games played most recently.
    pub games: Vec<AddOption>,
}

/// The Library page a smart folder opens.
pub fn smart_query(folder: SmartFolder) -> GameQuery {
    let q = GameQuery::default();
    match folder {
        SmartFolder::Favorites => GameQuery {
            favorites_only: true,
            ..q
        },
        SmartFolder::ContinuePlaying => GameQuery {
            played: Some(true),
            sort: Sort::LastPlayed,
            ..q
        },
        SmartFolder::RecentlyAdded => GameQuery {
            sort: Sort::RecentlyAdded,
            ..q
        },
        SmartFolder::Installed => GameQuery {
            installed_only: true,
            ..q
        },
        SmartFolder::NeverPlayed => GameQuery {
            played: Some(false),
            ..q
        },
    }
}

/// The Library page a collection opens.
pub fn collection_query(c: &CollectionRow) -> GameQuery {
    GameQuery {
        collection_id: Some(c.query_id),
        ..GameQuery::default()
    }
}

fn lib<T>(r: anyhow::Result<T>) -> Result<T> {
    r.map_err(CoreError::from_anyhow)
}

fn count(c: &Connection, server: ServerId, q: &GameQuery) -> Result<u32> {
    Ok(lib(query::games(c, server, q, 0, 0))?.0)
}

/// Resolves tile contents to what they show, keyed by tile key. Contents
/// that are gone are missing from the map; app shortcuts are never in it.
pub(super) fn resolve(
    s: &Shared,
    a: &Account,
    contents: &[&TileContent],
    continue_playing_on_home: bool,
) -> Result<HashMap<String, TileView>> {
    let server = a.server_id;
    let mut out = HashMap::new();

    let game_ids: Vec<i64> = contents
        .iter()
        .filter_map(|c| match c {
            TileContent::Game { game_id } => Some(*game_id),
            _ => None,
        })
        .collect();
    let rows = s.with_db(|c| lib(query::visible_games(c, server, &game_ids)))?;
    for t in browse::tiles(s, a, rows)? {
        out.insert(
            TileContent::Game { game_id: t.game.id }.key(),
            TileView::Game(Box::new(t)),
        );
    }

    let wants = |f: &dyn Fn(&TileContent) -> bool| contents.iter().any(|c| f(c));
    let platforms: Vec<PlatformView> =
        if wants(&|c| c.is_platform()) || wants(&|c| matches!(c, TileContent::Widget { .. })) {
            browse::platforms(s)?
        } else {
            Vec::new()
        };
    for p in &platforms {
        out.insert(
            TileContent::Platform {
                platform_id: p.platform.id,
            }
            .key(),
            TileView::Folder(FolderView {
                name: Some(p.platform.name.clone()),
                slug: Some(p.platform.slug.clone()),
                color: Some(p.color),
                logo_path: p.logo_path.clone(),
                count: p.platform.game_count,
                query: GameQuery {
                    platform_id: Some(p.platform.id),
                    ..GameQuery::default()
                },
            }),
        );
    }

    let collections: Vec<CollectionRow> = if wants(&|c| {
        matches!(
            c,
            TileContent::Collection { .. }
                | TileContent::Widget {
                    widget: WidgetKind::RommStats
                }
        )
    }) {
        s.with_db(|c| lib(query::collections(c, server)))?
    } else {
        Vec::new()
    };
    for col in &collections {
        out.insert(
            TileContent::Collection {
                collection_id: col.id,
                smart: col.is_smart,
            }
            .key(),
            TileView::Folder(FolderView {
                name: Some(col.name.clone()),
                slug: None,
                color: Some(art::color_for(&col.name)),
                logo_path: None,
                count: col.game_count,
                query: collection_query(col),
            }),
        );
    }

    for content in contents {
        let view = match content {
            TileContent::SmartFolder { folder } => {
                let query = smart_query(*folder);
                let n = s.with_db(|c| count(c, server, &query))?;
                TileView::Folder(FolderView {
                    name: None,
                    slug: None,
                    color: None,
                    logo_path: None,
                    count: n,
                    query,
                })
            }
            TileContent::Widget { widget } => TileView::Widget(widget_view(
                s,
                a,
                *widget,
                continue_playing_on_home,
                &platforms,
                &collections,
            )?),
            _ => continue,
        };
        out.insert(content.key(), view);
    }
    Ok(out)
}

fn widget_view(
    s: &Shared,
    a: &Account,
    widget: WidgetKind,
    continue_playing_on_home: bool,
    platforms: &[PlatformView],
    collections: &[CollectionRow],
) -> Result<WidgetView> {
    let server = a.server_id;
    Ok(match widget {
        WidgetKind::ContinuePlaying => {
            let rows = s.with_db(|c| lib(query::recently_played(c, server, 1)))?;
            WidgetView::ContinuePlaying {
                game: browse::tiles(s, a, rows)?.into_iter().next(),
            }
        }
        WidgetKind::RecentlyPlayed => {
            let skip = usize::from(continue_playing_on_home);
            let rows = s.with_db(|c| {
                lib(query::recently_played(
                    c,
                    server,
                    RECENT_WIDGET_GAMES + skip as u32,
                ))
            })?;
            WidgetView::RecentlyPlayed {
                games: browse::tiles(s, a, rows.into_iter().skip(skip).collect())?,
                query: smart_query(SmartFolder::ContinuePlaying),
            }
        }
        WidgetKind::Downloads => {
            let queue = downloads::downloads(s)?;
            WidgetView::Downloads {
                active: queue.len() as u32,
                current: queue.into_iter().next().map(Box::new),
            }
        }
        WidgetKind::SyncStatus => {
            let badges = s.with_db(|c| browse::badges(c, server))?;
            let n =
                |f: &dyn Fn(SyncBadge) -> bool| badges.values().filter(|b| f(**b)).count() as u32;
            WidgetView::SyncStatus {
                online: s.is_online(),
                waiting: n(&|b| matches!(b, SyncBadge::Pending | SyncBadge::Offline)),
                conflicts: n(&|b| b == SyncBadge::Conflict),
            }
        }
        WidgetKind::Clock => WidgetView::Clock,
        WidgetKind::RommStats => {
            let (games, installed) = s.with_db(|c| {
                Ok((
                    count(c, server, &GameQuery::default())?,
                    count(c, server, &smart_query(SmartFolder::Installed))?,
                ))
            })?;
            WidgetView::RommStats {
                games,
                platforms: platforms.len() as u32,
                collections: collections.len() as u32,
                installed,
                server_version: queries::status(s).server_version,
            }
        }
    })
}

/// True for tiles whose game, platform or collection is gone: they leave
/// the layout once the library has synced.
pub(super) fn is_missing(content: &TileContent, views: &HashMap<String, TileView>) -> bool {
    match content {
        TileContent::Game { .. }
        | TileContent::Platform { .. }
        | TileContent::Collection { .. } => !views.contains_key(&content.key()),
        _ => false,
    }
}

/// The keys in `contents` that [`is_missing`].
pub(super) fn missing_keys(
    contents: &[&TileContent],
    views: &HashMap<String, TileView>,
) -> HashSet<String> {
    contents
        .iter()
        .filter(|c| is_missing(c, views))
        .map(|c| c.key())
        .collect()
}
