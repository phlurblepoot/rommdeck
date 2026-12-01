//! Home for both backends (`api::home`): the core's layouts mapped to DTOs,
//! and the demo's, which use the same `rd_core::home` model and rules over
//! the built-in sample library (kept in memory).

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::{anyhow, Result};
use rd_core::home::{
    self as h, first_run, grid, resolve, EditOp, HomeEditor, SizeClass, TileContent, TileSize,
    TileView, WidgetKind, WidgetView,
};
use rd_core::{GameQuery, LibrarySort as CoreSort};

use crate::api::home::*;
use crate::api::types::*;
use crate::backend::Backend;
use crate::core_backend::{download_item, game_tile};
use crate::demo::DemoBackend;

// ---------- Conversions ----------

fn class(c: HomeSizeClass) -> SizeClass {
    match c {
        HomeSizeClass::Handheld => SizeClass::Handheld,
        HomeSizeClass::Tablet => SizeClass::Tablet,
        HomeSizeClass::Desktop => SizeClass::Desktop,
        HomeSizeClass::Tv => SizeClass::Tv,
    }
}

fn class_dto(c: SizeClass) -> HomeSizeClass {
    match c {
        SizeClass::Handheld => HomeSizeClass::Handheld,
        SizeClass::Tablet => HomeSizeClass::Tablet,
        SizeClass::Desktop => HomeSizeClass::Desktop,
        SizeClass::Tv => HomeSizeClass::Tv,
    }
}

pub fn size_class_for(device: HomeDeviceKind, shortest_side: f64) -> HomeSizeClass {
    let device = match device {
        HomeDeviceKind::Mobile => h::DeviceKind::Mobile,
        HomeDeviceKind::Desktop => h::DeviceKind::Desktop,
        HomeDeviceKind::Tv => h::DeviceKind::Tv,
    };
    class_dto(SizeClass::for_device(device, shortest_side))
}

fn scroll(m: HomeScrollMode) -> h::ScrollMode {
    match m {
        HomeScrollMode::Continuous => h::ScrollMode::Continuous,
        HomeScrollMode::Paged => h::ScrollMode::Paged,
    }
}

fn scroll_dto(m: h::ScrollMode) -> HomeScrollMode {
    match m {
        h::ScrollMode::Continuous => HomeScrollMode::Continuous,
        h::ScrollMode::Paged => HomeScrollMode::Paged,
    }
}

fn size(s: HomeTileSize) -> TileSize {
    match s {
        HomeTileSize::OneByOne => TileSize::S1x1,
        HomeTileSize::TwoByOne => TileSize::S2x1,
        HomeTileSize::TwoByTwo => TileSize::S2x2,
    }
}

fn size_dto(s: TileSize) -> HomeTileSize {
    match s {
        TileSize::S1x1 => HomeTileSize::OneByOne,
        TileSize::S2x1 => HomeTileSize::TwoByOne,
        TileSize::S2x2 => HomeTileSize::TwoByTwo,
    }
}

fn smart(f: HomeSmartFolder) -> h::SmartFolder {
    match f {
        HomeSmartFolder::Favorites => h::SmartFolder::Favorites,
        HomeSmartFolder::ContinuePlaying => h::SmartFolder::ContinuePlaying,
        HomeSmartFolder::RecentlyAdded => h::SmartFolder::RecentlyAdded,
        HomeSmartFolder::Installed => h::SmartFolder::Installed,
        HomeSmartFolder::NeverPlayed => h::SmartFolder::NeverPlayed,
    }
}

pub(crate) fn smart_dto(f: h::SmartFolder) -> HomeSmartFolder {
    match f {
        h::SmartFolder::Favorites => HomeSmartFolder::Favorites,
        h::SmartFolder::ContinuePlaying => HomeSmartFolder::ContinuePlaying,
        h::SmartFolder::RecentlyAdded => HomeSmartFolder::RecentlyAdded,
        h::SmartFolder::Installed => HomeSmartFolder::Installed,
        h::SmartFolder::NeverPlayed => HomeSmartFolder::NeverPlayed,
    }
}

fn widget(w: HomeWidgetKind) -> WidgetKind {
    match w {
        HomeWidgetKind::ContinuePlaying => WidgetKind::ContinuePlaying,
        HomeWidgetKind::RecentlyPlayed => WidgetKind::RecentlyPlayed,
        HomeWidgetKind::Downloads => WidgetKind::Downloads,
        HomeWidgetKind::SyncStatus => WidgetKind::SyncStatus,
        HomeWidgetKind::Clock => WidgetKind::Clock,
        HomeWidgetKind::RommStats => WidgetKind::RommStats,
    }
}

fn widget_dto(w: WidgetKind) -> HomeWidgetKind {
    match w {
        WidgetKind::ContinuePlaying => HomeWidgetKind::ContinuePlaying,
        WidgetKind::RecentlyPlayed => HomeWidgetKind::RecentlyPlayed,
        WidgetKind::Downloads => HomeWidgetKind::Downloads,
        WidgetKind::SyncStatus => HomeWidgetKind::SyncStatus,
        WidgetKind::Clock => HomeWidgetKind::Clock,
        WidgetKind::RommStats => HomeWidgetKind::RommStats,
    }
}

pub(crate) fn content(r: &HomeTileRef) -> TileContent {
    match r {
        HomeTileRef::Game { game_id } => TileContent::Game { game_id: *game_id },
        HomeTileRef::Platform { platform_id } => TileContent::Platform {
            platform_id: *platform_id,
        },
        HomeTileRef::Collection {
            collection_id,
            smart,
        } => TileContent::Collection {
            collection_id: *collection_id,
            smart: *smart,
        },
        HomeTileRef::SmartFolder { folder } => TileContent::SmartFolder {
            folder: self::smart(*folder),
        },
        HomeTileRef::Widget { widget } => TileContent::Widget {
            widget: self::widget(*widget),
        },
    }
}

/// `None` for app shortcuts, which Home does not show yet (Milestone 6).
pub(crate) fn tile_ref(c: &TileContent) -> Option<HomeTileRef> {
    Some(match c {
        TileContent::Game { game_id } => HomeTileRef::Game { game_id: *game_id },
        TileContent::Platform { platform_id } => HomeTileRef::Platform {
            platform_id: *platform_id,
        },
        TileContent::Collection {
            collection_id,
            smart,
        } => HomeTileRef::Collection {
            collection_id: *collection_id,
            smart: *smart,
        },
        TileContent::SmartFolder { folder } => HomeTileRef::SmartFolder {
            folder: smart_dto(*folder),
        },
        TileContent::Widget { widget } => HomeTileRef::Widget {
            widget: widget_dto(*widget),
        },
        TileContent::AppShortcut { .. } => return None,
    })
}

pub(crate) fn edit_op(e: HomeEdit) -> EditOp {
    match e {
        HomeEdit::Move { tile_id, col, row } => EditOp::Move {
            key: tile_id,
            col: i64::from(col),
            row: i64::from(row),
        },
        HomeEdit::Nudge { tile_id, direction } => EditOp::Nudge {
            key: tile_id,
            dir: match direction {
                HomeDirection::Left => h::Direction::Left,
                HomeDirection::Right => h::Direction::Right,
                HomeDirection::Up => h::Direction::Up,
                HomeDirection::Down => h::Direction::Down,
            },
        },
        HomeEdit::Resize { tile_id, size } => EditOp::Resize {
            key: tile_id,
            size: self::size(size),
        },
        HomeEdit::Add { tile, near } => EditOp::Add {
            content: content(&tile),
            size: None,
            near: near.map(|c| (i64::from(c.col), i64::from(c.row))),
        },
        HomeEdit::Remove { tile_id } => EditOp::Remove { key: tile_id },
    }
}

/// The Library page a folder opens, as the UI asks for it.
pub(crate) fn library_query(q: &GameQuery) -> LibraryQuery {
    LibraryQuery {
        platform_id: q.platform_id,
        collection_id: q.collection_id,
        search: q.search.clone(),
        installed_only: q.installed_only,
        favorites_only: q.favorites_only,
        played: q.played,
        genre: q.genre.clone(),
        sort: match q.sort {
            CoreSort::Name => LibrarySort::Name,
            CoreSort::LastPlayed => LibrarySort::LastPlayed,
            CoreSort::RecentlyAdded => LibrarySort::RecentlyAdded,
            CoreSort::ReleaseDate => LibrarySort::ReleaseDate,
        },
        reverse: q.reverse,
    }
}

fn tile_dto(t: &h::Tile, content: HomeTileContent) -> Option<HomeTile> {
    Some(HomeTile {
        id: t.key(),
        tile: tile_ref(&t.content)?,
        col: t.col,
        row: t.row,
        width: t.size.width(),
        height: t.size.height(),
        size: size_dto(t.size),
        next_size: t.content.next_size(t.size).map(size_dto),
        content,
    })
}

// ---------- The core ----------

fn core_folder(f: h::FolderView) -> HomeFolder {
    HomeFolder {
        name: f.name,
        slug: f.slug,
        color: f.color,
        logo_path: f.logo_path.map(|p| p.to_string_lossy().into_owned()),
        count: f.count,
        query: library_query(&f.query),
    }
}

fn core_content(v: TileView) -> HomeTileContent {
    match v {
        TileView::Game(t) => HomeTileContent::Game {
            game: game_tile(*t),
        },
        TileView::Folder(f) => HomeTileContent::Folder {
            folder: core_folder(f),
        },
        TileView::Widget(w) => HomeTileContent::Widget {
            widget: match w {
                WidgetView::ContinuePlaying { game } => HomeWidget::ContinuePlaying {
                    game: game.map(game_tile),
                },
                WidgetView::RecentlyPlayed { games, query } => HomeWidget::RecentlyPlayed {
                    games: games.into_iter().map(game_tile).collect(),
                    query: library_query(&query),
                },
                WidgetView::Downloads { active, current } => HomeWidget::Downloads {
                    active,
                    current: current.map(|d| download_item(*d)),
                },
                WidgetView::SyncStatus {
                    online,
                    waiting,
                    conflicts,
                } => HomeWidget::SyncStatus {
                    online,
                    waiting,
                    conflicts,
                },
                WidgetView::Clock => HomeWidget::Clock,
                WidgetView::RommStats {
                    games,
                    platforms,
                    collections,
                    installed,
                    server_version,
                } => HomeWidget::RommStats {
                    games,
                    platforms,
                    collections,
                    installed,
                    server_version,
                },
            },
        },
    }
}

fn progress(p: rd_core::SyncProgress) -> SyncProgress {
    SyncProgress {
        done: p.done,
        total: p.total,
        label: p.label,
    }
}

fn core_model(v: h::HomeLayoutView) -> HomeLayoutModel {
    HomeLayoutModel {
        size_class: class_dto(v.class),
        zoom: v.zoom,
        rows: v.rows,
        scroll_mode: scroll_dto(v.scroll),
        page_columns: v.page_columns,
        columns: v.columns,
        edited: v.edited,
        can_undo: v.can_undo,
        tiles: v
            .tiles
            .into_iter()
            .filter_map(|t| tile_dto(&t.tile, core_content(t.view)))
            .collect(),
        sync_progress: v.sync_progress.map(progress),
    }
}

fn core_items(items: Vec<h::AddOption>) -> Vec<HomeAddItem> {
    items
        .into_iter()
        .filter_map(|o| {
            Some(HomeAddItem {
                tile: tile_ref(&o.content)?,
                on_home: o.on_home,
                content: core_content(o.view),
            })
        })
        .collect()
}

// ---------- Dispatch ----------

/// Runs `core` on the core backend, `demo` on the demo's.
fn run<T>(
    b: &Backend,
    core: impl FnOnce(&rd_core::Core) -> rd_core::Result<T>,
    demo: impl FnOnce(&DemoBackend) -> Result<T>,
) -> Result<T> {
    match b {
        Backend::Core(c) => Ok(core(c.core())?),
        Backend::Demo(d) => demo(d),
    }
}

pub fn layout(b: &Backend, c: HomeSizeClass) -> Result<HomeLayoutModel> {
    run(
        b,
        |core| core.home_layout(class(c)).map(core_model),
        |demo| demo.home().view(demo, class(c), |_| Ok(false)),
    )
}

pub fn edit(
    b: &Backend,
    c: HomeSizeClass,
    e: HomeEdit,
    continues: bool,
) -> Result<HomeLayoutModel> {
    let op = edit_op(e);
    run(
        b,
        |core| {
            core.home_edit(class(c), op.clone(), continues)
                .map(core_model)
        },
        |demo| {
            demo.home().view(demo, class(c), |ed| {
                ed.apply(&op, continues).map_err(|e| anyhow!("{e}"))
            })
        },
    )
}

pub fn undo(b: &Backend, c: HomeSizeClass) -> Result<HomeLayoutModel> {
    run(
        b,
        |core| core.home_undo(class(c)).map(core_model),
        |demo| demo.home().view(demo, class(c), |ed| Ok(ed.undo())),
    )
}

pub fn set_zoom(b: &Backend, c: HomeSizeClass, zoom: u8) -> Result<HomeLayoutModel> {
    run(
        b,
        |core| core.home_set_zoom(class(c), zoom).map(core_model),
        |demo| demo.home().view(demo, class(c), |ed| Ok(ed.set_zoom(zoom))),
    )
}

pub fn set_scroll_mode(
    b: &Backend,
    c: HomeSizeClass,
    m: HomeScrollMode,
) -> Result<HomeLayoutModel> {
    run(
        b,
        |core| {
            core.home_set_scroll_mode(class(c), scroll(m))
                .map(core_model)
        },
        |demo| {
            demo.home()
                .view(demo, class(c), |ed| Ok(ed.set_scroll(scroll(m))))
        },
    )
}

pub fn reset(b: &Backend, c: HomeSizeClass) -> Result<HomeLayoutModel> {
    run(
        b,
        |core| core.home_reset(class(c)).map(core_model),
        |demo| {
            let items = DemoHome::first_run_items(demo)?;
            demo.home().view(demo, class(c), |ed| {
                ed.reset(&items);
                Ok(true)
            })
        },
    )
}

pub fn add_options(b: &Backend, c: HomeSizeClass, search: Option<&str>) -> Result<HomeAddOptions> {
    run(
        b,
        |core| {
            core.home_add_options(class(c), search)
                .map(|v| HomeAddOptions {
                    widgets: core_items(v.widgets),
                    smart_folders: core_items(v.smart_folders),
                    platforms: core_items(v.platforms),
                    collections: core_items(v.collections),
                    games: core_items(v.games),
                })
        },
        |demo| demo.home().add_options(demo, class(c), search),
    )
}

// ---------- The demo ----------

/// The demo's collections: (id, name, games by title).
pub(crate) const DEMO_COLLECTIONS: &[(i64, &str, &[&str])] = &[
    (
        1,
        "Couch co-op",
        &[
            "Pixel Racer",
            "Blast Track",
            "Orbit Golf",
            "Twin Screen Tales",
        ],
    ),
    (
        2,
        "Weekend RPGs",
        &[
            "Ember Saga",
            "Crystal Courier",
            "Saltwater Requiem",
            "Mosaic Mages",
            "Hollow Grove",
        ],
    ),
];

/// Whether a demo game (by title) is in a demo collection.
pub(crate) fn demo_collection_has(collection_id: i64, game_name: &str) -> bool {
    DEMO_COLLECTIONS
        .iter()
        .any(|(id, _, games)| *id == collection_id && games.contains(&game_name))
}

/// The demo's Home layouts and undo steps, in memory.
#[derive(Default)]
pub struct DemoHome {
    editors: Mutex<HashMap<SizeClass, HomeEditor>>,
}

fn all_games(sort: CoreSort) -> GameQuery {
    GameQuery {
        sort,
        ..GameQuery::default()
    }
}

impl DemoHome {
    fn page(demo: &DemoBackend, q: &GameQuery, offset: u32, limit: u32) -> Result<LibraryPage> {
        demo.library_page(&library_query(q), offset, limit)
    }

    fn first_run_items(demo: &DemoBackend) -> Result<Vec<(TileContent, TileSize)>> {
        let played = GameQuery {
            played: Some(true),
            ..all_games(CoreSort::LastPlayed)
        };
        let recent = Self::page(demo, &played, 0, first_run::GAMES as u32 + 1)?;
        Ok(first_run::contents(&first_run::FirstRunInput {
            recently_played: recent.items.iter().map(|g| g.id).collect(),
            platforms: demo
                .platforms()?
                .into_iter()
                .map(|p| first_run::PlatformFacts {
                    id: p.id,
                    name: p.name,
                    game_count: p.game_count,
                })
                .collect(),
        }))
    }

    /// Run `f` on the class's editor (a first-run layout the first time),
    /// then resolve the layout.
    fn view(
        &self,
        demo: &DemoBackend,
        class: SizeClass,
        f: impl FnOnce(&mut HomeEditor) -> Result<bool>,
    ) -> Result<HomeLayoutModel> {
        let editor = {
            let mut editors = self
                .editors
                .lock()
                .map_err(|_| anyhow!("demo Home lock poisoned"))?;
            let editor = match editors.entry(class) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => {
                    e.insert(HomeEditor::first_run(class, &Self::first_run_items(demo)?))
                }
            };
            f(editor)?;
            editor.clone()
        };
        let layout = editor.layout();
        let cp = TileContent::Widget {
            widget: WidgetKind::ContinuePlaying,
        };
        let contents: Vec<&TileContent> = layout.tiles.iter().map(|t| &t.content).collect();
        let mut views = Self::resolve(demo, &contents, layout.contains(&cp))?;
        let g = editor.grid();
        Ok(HomeLayoutModel {
            size_class: class_dto(class),
            zoom: layout.zoom,
            rows: g.rows,
            scroll_mode: scroll_dto(layout.scroll),
            page_columns: class.page_columns(g.rows),
            columns: match g.page_cols {
                Some(p) => grid::pages(&layout.tiles, g) * p,
                None => grid::extent(&layout.tiles),
            },
            edited: layout.edited,
            can_undo: editor.can_undo(),
            tiles: layout
                .tiles
                .iter()
                .filter_map(|t| tile_dto(t, views.remove(&t.key())?))
                .collect(),
            sync_progress: None,
        })
    }

    /// What the demo's tiles show, by tile key.
    fn resolve(
        demo: &DemoBackend,
        contents: &[&TileContent],
        continue_playing_on_home: bool,
    ) -> Result<HashMap<String, HomeTileContent>> {
        let all = Self::page(demo, &all_games(CoreSort::Name), 0, u32::MAX)?.items;
        let platforms = demo.platforms()?;
        let mut out = HashMap::new();
        for c in contents {
            let shows = match c {
                TileContent::Game { game_id } => match all.iter().find(|g| g.id == *game_id) {
                    Some(g) => HomeTileContent::Game { game: g.clone() },
                    None => continue,
                },
                TileContent::Platform { platform_id } => {
                    match platforms.iter().find(|p| p.id == *platform_id) {
                        Some(p) => HomeTileContent::Folder {
                            folder: HomeFolder {
                                name: Some(p.name.clone()),
                                slug: Some(p.slug.clone()),
                                color: Some(p.color),
                                logo_path: p.logo_path.clone(),
                                count: p.game_count,
                                query: library_query(&GameQuery {
                                    platform_id: Some(p.id),
                                    ..GameQuery::default()
                                }),
                            },
                        },
                        None => continue,
                    }
                }
                TileContent::Collection {
                    collection_id,
                    smart: false,
                } => match DEMO_COLLECTIONS
                    .iter()
                    .find(|(id, _, _)| id == collection_id)
                {
                    Some((id, name, games)) => HomeTileContent::Folder {
                        folder: HomeFolder {
                            name: Some((*name).to_owned()),
                            slug: None,
                            color: Some(rd_core::art::color_for(name)),
                            logo_path: None,
                            count: games.len() as u32,
                            query: library_query(&GameQuery {
                                collection_id: Some(*id),
                                ..GameQuery::default()
                            }),
                        },
                    },
                    None => continue,
                },
                TileContent::SmartFolder { folder } => {
                    let query = resolve::smart_query(*folder);
                    HomeTileContent::Folder {
                        folder: HomeFolder {
                            name: None,
                            slug: None,
                            color: None,
                            logo_path: None,
                            count: Self::page(demo, &query, 0, 0)?.total,
                            query: library_query(&query),
                        },
                    }
                }
                TileContent::Widget { widget } => HomeTileContent::Widget {
                    widget: Self::widget(demo, *widget, continue_playing_on_home, &all)?,
                },
                TileContent::Collection { .. } | TileContent::AppShortcut { .. } => continue,
            };
            out.insert(c.key(), shows);
        }
        Ok(out)
    }

    fn widget(
        demo: &DemoBackend,
        widget: WidgetKind,
        continue_playing_on_home: bool,
        all: &[GameTile],
    ) -> Result<HomeWidget> {
        let played = GameQuery {
            played: Some(true),
            ..all_games(CoreSort::LastPlayed)
        };
        Ok(match widget {
            WidgetKind::ContinuePlaying => HomeWidget::ContinuePlaying {
                game: Self::page(demo, &played, 0, 1)?.items.into_iter().next(),
            },
            WidgetKind::RecentlyPlayed => HomeWidget::RecentlyPlayed {
                games: Self::page(
                    demo,
                    &played,
                    u32::from(continue_playing_on_home),
                    resolve::RECENT_WIDGET_GAMES,
                )?
                .items,
                query: library_query(&played),
            },
            WidgetKind::Downloads => {
                let queue = demo.downloads()?;
                HomeWidget::Downloads {
                    active: queue.len() as u32,
                    current: queue.into_iter().next(),
                }
            }
            WidgetKind::SyncStatus => HomeWidget::SyncStatus {
                online: demo.status()?.online,
                waiting: all
                    .iter()
                    .filter(|g| matches!(g.sync, SyncBadge::Pending | SyncBadge::Offline))
                    .count() as u32,
                conflicts: all.iter().filter(|g| g.sync == SyncBadge::Conflict).count() as u32,
            },
            WidgetKind::Clock => HomeWidget::Clock,
            WidgetKind::RommStats => HomeWidget::RommStats {
                games: all.len() as u32,
                platforms: demo.platforms()?.len() as u32,
                collections: DEMO_COLLECTIONS.len() as u32,
                installed: Self::page(
                    demo,
                    &resolve::smart_query(h::SmartFolder::Installed),
                    0,
                    0,
                )?
                .total,
                server_version: demo.status()?.server_version,
            },
        })
    }

    fn add_options(
        &self,
        demo: &DemoBackend,
        class: SizeClass,
        search: Option<&str>,
    ) -> Result<HomeAddOptions> {
        // The layout, created on first use like `view` does.
        let layout = {
            let _ = self.view(demo, class, |_| Ok(false))?;
            let editors = self
                .editors
                .lock()
                .map_err(|_| anyhow!("demo Home lock poisoned"))?;
            editors
                .get(&class)
                .map(|e| e.layout().clone())
                .ok_or_else(|| anyhow!("no demo layout"))?
        };
        let search = search.map(str::trim).filter(|s| !s.is_empty());
        let games = Self::page(
            demo,
            &GameQuery {
                search: search.map(str::to_owned),
                ..all_games(if search.is_some() {
                    CoreSort::Name
                } else {
                    CoreSort::LastPlayed
                })
            },
            0,
            rd_core::home::resolve::RECENT_WIDGET_GAMES * 5,
        )?;
        let sections: [Vec<TileContent>; 5] = [
            WidgetKind::ALL
                .iter()
                .map(|w| TileContent::Widget { widget: *w })
                .collect(),
            h::SmartFolder::ALL
                .iter()
                .map(|f| TileContent::SmartFolder { folder: *f })
                .collect(),
            demo.platforms()?
                .iter()
                .map(|p| TileContent::Platform { platform_id: p.id })
                .collect(),
            DEMO_COLLECTIONS
                .iter()
                .map(|(id, _, _)| TileContent::Collection {
                    collection_id: *id,
                    smart: false,
                })
                .collect(),
            games
                .items
                .iter()
                .map(|g| TileContent::Game { game_id: g.id })
                .collect(),
        ];
        let all: Vec<&TileContent> = sections.iter().flatten().collect();
        let cp = TileContent::Widget {
            widget: WidgetKind::ContinuePlaying,
        };
        let mut views = Self::resolve(demo, &all, layout.contains(&cp))?;
        let [widgets, smart_folders, platforms, collections, games] = sections.map(|section| {
            section
                .into_iter()
                .filter_map(|c| {
                    Some(HomeAddItem {
                        tile: tile_ref(&c)?,
                        on_home: layout.contains(&c),
                        content: views.remove(&c.key())?,
                    })
                })
                .collect::<Vec<_>>()
        });
        Ok(HomeAddOptions {
            widgets,
            smart_folders,
            platforms,
            collections,
            games,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> (tempfile::TempDir, DemoBackend) {
        let dir = tempfile::tempdir().unwrap();
        let paths = rd_platform::AppPaths {
            data_dir: dir.path().join("data"),
            default_library_dir: dir.path().join("library"),
        };
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        (dir, DemoBackend::new(paths))
    }

    fn ids(m: &HomeLayoutModel) -> Vec<String> {
        m.tiles.iter().map(|t| t.id.clone()).collect()
    }

    #[test]
    fn the_demo_home_is_a_believable_first_run() {
        let (_dir, demo) = demo();
        let b = Backend::Demo(demo);
        let home = layout(&b, HomeSizeClass::Handheld).unwrap();
        assert_eq!((home.zoom, home.rows), (4, 3));
        assert!(!home.edited && !home.can_undo);
        let cp = &home.tiles[0];
        assert_eq!(cp.id, "widget/continue_playing");
        assert_eq!((cp.width, cp.height, cp.col, cp.row), (2, 2, 0, 0));
        assert!(matches!(
            &cp.content,
            HomeTileContent::Widget {
                widget: HomeWidget::ContinuePlaying { game: Some(_) }
            }
        ));
        // Recently played games, the two smart folders, the two widgets and
        // eight platform folders along the bottom row.
        let games = home
            .tiles
            .iter()
            .filter(|t| matches!(t.tile, HomeTileRef::Game { .. }))
            .count();
        assert!(games > 0 && games <= first_run::GAMES, "{games}");
        let platforms: Vec<&HomeTile> = home
            .tiles
            .iter()
            .filter(|t| matches!(t.tile, HomeTileRef::Platform { .. }))
            .collect();
        assert_eq!(platforms.len(), 8);
        assert!(platforms.iter().all(|t| t.row == 2));
        for id in [
            "smart/favorites",
            "smart/recently_added",
            "widget/recently_played",
            "widget/downloads",
        ] {
            assert!(ids(&home).contains(&id.to_owned()), "{id}");
        }
        // The downloading game shows in the Downloads widget, ahead of the
        // rest of the demo's queue (downloads_backend).
        let downloads = home
            .tiles
            .iter()
            .find(|t| t.id == "widget/downloads")
            .unwrap();
        assert!(matches!(
            &downloads.content,
            HomeTileContent::Widget { widget: HomeWidget::Downloads { active, current: Some(d) } }
                if *active > 1 && d.game.name == "Starfall Tactics"
        ));
    }

    #[test]
    fn demo_edits_undo_and_the_add_picker() {
        let (_dir, demo) = demo();
        let b = Backend::Demo(demo);
        let c = HomeSizeClass::Desktop;
        let first = layout(&b, c).unwrap();
        let couch = HomeTileRef::Collection {
            collection_id: 1,
            smart: false,
        };
        let added = edit(
            &b,
            c,
            HomeEdit::Add {
                tile: couch.clone(),
                near: None,
            },
            false,
        )
        .unwrap();
        let tile = added
            .tiles
            .iter()
            .find(|t| t.id == "collection/regular/1")
            .unwrap();
        match &tile.content {
            HomeTileContent::Folder { folder } => {
                assert_eq!(folder.name.as_deref(), Some("Couch co-op"));
                assert_eq!(folder.count, 4);
                assert_eq!(folder.query.collection_id, Some(1));
            }
            other => panic!("{other:?}"),
        }
        assert!(added.edited && added.can_undo);
        // The collection's page lists its games.
        let Backend::Demo(d) = &b else { unreachable!() };
        let page = d.library_page(&folder_query(tile), 0, 50).unwrap();
        assert_eq!(page.total, 4);

        let err = edit(
            &b,
            c,
            HomeEdit::Add {
                tile: couch,
                near: None,
            },
            false,
        )
        .unwrap_err();
        assert!(err.to_string().contains("already on Home"), "{err}");

        let zoomed = set_zoom(&b, c, 5).unwrap();
        assert_eq!(zoomed.rows, 3);
        let paged = set_scroll_mode(&b, c, HomeScrollMode::Paged).unwrap();
        assert_eq!(paged.scroll_mode, HomeScrollMode::Paged);
        assert_eq!(paged.columns % paged.page_columns, 0);
        undo(&b, c).unwrap();
        undo(&b, c).unwrap();
        let back = undo(&b, c).unwrap();
        assert_eq!(ids(&back), ids(&first));
        assert!(!back.can_undo);

        let options = add_options(&b, c, None).unwrap();
        assert_eq!(options.widgets.len(), 6);
        assert_eq!(options.smart_folders.len(), 5);
        assert_eq!(options.platforms.len(), 8);
        assert_eq!(options.collections.len(), 2);
        assert!(!options.games.is_empty());
        let found = add_options(&b, c, Some("sky")).unwrap();
        assert!(found.games.iter().all(|g| matches!(
            &g.content,
            HomeTileContent::Game { game } if game.name.to_lowercase().contains("sky")
        )));
        let reset = reset(&b, c).unwrap();
        assert!(!reset.edited && reset.can_undo);
    }

    fn folder_query(t: &HomeTile) -> LibraryQuery {
        match &t.content {
            HomeTileContent::Folder { folder } => folder.query.clone(),
            _ => panic!("not a folder"),
        }
    }

    #[test]
    fn conversions_round_trip() {
        for r in [
            HomeTileRef::Game { game_id: 3 },
            HomeTileRef::Platform { platform_id: 4 },
            HomeTileRef::Collection {
                collection_id: 5,
                smart: true,
            },
            HomeTileRef::SmartFolder {
                folder: HomeSmartFolder::NeverPlayed,
            },
            HomeTileRef::Widget {
                widget: HomeWidgetKind::Clock,
            },
        ] {
            assert_eq!(tile_ref(&content(&r)), Some(r));
        }
        assert_eq!(
            tile_ref(&TileContent::AppShortcut {
                package: "x".into()
            }),
            None
        );
        assert_eq!(
            size_class_for(HomeDeviceKind::Mobile, 400.0),
            HomeSizeClass::Handheld
        );
        assert_eq!(
            size_class_for(HomeDeviceKind::Desktop, 400.0),
            HomeSizeClass::Desktop
        );
        let q = library_query(&resolve::smart_query(h::SmartFolder::NeverPlayed));
        assert_eq!((q.played, q.sort), (Some(false), LibrarySort::Name));
    }
}
