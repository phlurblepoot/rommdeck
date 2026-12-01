//! Home (design 05 §5.2): the layout of a size class, resolved for drawing,
//! and its edits. The layout model, its rules and its storage live in
//! `rd_core::home`; these are thin wrappers and DTOs.

use anyhow::Result;
use flutter_rust_bridge::frb;

use super::app::backend;
use super::types::{DownloadItem, GameTile, LibraryQuery, SyncProgress};
use crate::home_backend;

/// A device class with its own Home layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HomeSizeClass {
    Handheld,
    Tablet,
    Desktop,
    Tv,
}

/// What kind of device the UI runs on, for [`home_size_class`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeDeviceKind {
    /// Android phones, handhelds and tablets.
    Mobile,
    /// Windows, macOS and Linux, at any window size.
    Desktop,
    Tv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeScrollMode {
    /// Continuous horizontal scrolling.
    Continuous,
    /// Discrete pages of `page_columns` columns.
    Paged,
}

/// A tile's size in cells (width × height).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeTileSize {
    OneByOne,
    TwoByOne,
    TwoByTwo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeSmartFolder {
    Favorites,
    ContinuePlaying,
    /// Newest on the RomM server first.
    RecentlyAdded,
    Installed,
    NeverPlayed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeWidgetKind {
    ContinuePlaying,
    RecentlyPlayed,
    Downloads,
    SyncStatus,
    Clock,
    RommStats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeDirection {
    Left,
    Right,
    Up,
    Down,
}

/// What a tile is (each appears at most once on a Home).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeTileRef {
    Game {
        game_id: i64,
    },
    Platform {
        platform_id: i64,
    },
    /// A RomM collection; `smart` is RomM's own rule-based collection.
    Collection {
        collection_id: i64,
        smart: bool,
    },
    SmartFolder {
        folder: HomeSmartFolder,
    },
    Widget {
        widget: HomeWidgetKind,
    },
}

/// A grid cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HomeCell {
    pub col: i32,
    pub row: i32,
}

/// An edit of the tiles.
#[derive(Debug, Clone)]
pub enum HomeEdit {
    /// Put the tile's top-left cell at a cell (drag and drop); tiles there
    /// move aside.
    Move {
        tile_id: String,
        col: i32,
        row: i32,
    },
    /// Step the tile one cell, or past the bigger tile there (controller).
    Nudge {
        tile_id: String,
        direction: HomeDirection,
    },
    Resize {
        tile_id: String,
        size: HomeTileSize,
    },
    /// Add a tile at its default size, at the free spot nearest `near`, or
    /// after the last tile.
    Add {
        tile: HomeTileRef,
        near: Option<HomeCell>,
    },
    Remove {
        tile_id: String,
    },
}

/// A folder tile: what it shows and the Library page it opens.
#[derive(Debug, Clone)]
pub struct HomeFolder {
    /// The platform's or collection's name; `None` for smart folders, which
    /// the UI names.
    pub name: Option<String>,
    /// A platform's slug, for its art.
    pub slug: Option<String>,
    /// ARGB; `None` for smart folders, which the theme colours.
    pub color: Option<u32>,
    /// Local file path of a platform logo, when cached.
    pub logo_path: Option<String>,
    /// Games in it.
    pub count: u32,
    /// The Library page it opens.
    pub query: LibraryQuery,
}

/// What a widget shows.
#[derive(Debug, Clone)]
pub enum HomeWidget {
    /// The most recently played game, if any.
    ContinuePlaying { game: Option<GameTile> },
    /// Recently played games, newest first (without Continue playing's game
    /// when that widget is on Home too).
    RecentlyPlayed {
        games: Vec<GameTile>,
        /// The Library page it opens.
        query: LibraryQuery,
    },
    Downloads {
        active: u32,
        current: Option<DownloadItem>,
    },
    SyncStatus {
        online: bool,
        /// Games with saves waiting to sync.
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

#[derive(Debug, Clone)]
pub enum HomeTileContent {
    Game { game: GameTile },
    Folder { folder: HomeFolder },
    Widget { widget: HomeWidget },
}

/// A tile on Home: where it is and what it shows.
#[derive(Debug, Clone)]
pub struct HomeTile {
    /// Stable id, for edits and focus memory.
    pub id: String,
    pub tile: HomeTileRef,
    pub col: u32,
    pub row: u32,
    pub width: u32,
    pub height: u32,
    pub size: HomeTileSize,
    /// The size a resize steps to; `None` when the tile has one size.
    pub next_size: Option<HomeTileSize>,
    pub content: HomeTileContent,
}

/// One size class's Home, ready to draw.
#[derive(Debug, Clone)]
pub struct HomeLayoutModel {
    pub size_class: HomeSizeClass,
    /// 1–5.
    pub zoom: u8,
    pub rows: u32,
    pub scroll_mode: HomeScrollMode,
    /// Columns per page in Page Mode at this zoom.
    pub page_columns: u32,
    /// Columns the tiles span (whole pages in Page Mode).
    pub columns: u32,
    /// False while it is the untouched first-run layout.
    pub edited: bool,
    pub can_undo: bool,
    pub tiles: Vec<HomeTile>,
    /// Set while a library sync is running.
    pub sync_progress: Option<SyncProgress>,
}

/// Something the add picker offers.
#[derive(Debug, Clone)]
pub struct HomeAddItem {
    pub tile: HomeTileRef,
    /// Already on this Home.
    pub on_home: bool,
    pub content: HomeTileContent,
}

/// The add picker, by section.
#[derive(Debug, Clone)]
pub struct HomeAddOptions {
    pub widgets: Vec<HomeAddItem>,
    pub smart_folders: Vec<HomeAddItem>,
    pub platforms: Vec<HomeAddItem>,
    pub collections: Vec<HomeAddItem>,
    /// Matches for the search, or the games played most recently.
    pub games: Vec<HomeAddItem>,
}

/// The size class of this device (tablets from a shortest side of 600).
#[frb(sync)]
pub fn home_size_class(device: HomeDeviceKind, shortest_side: f64) -> HomeSizeClass {
    home_backend::size_class_for(device, shortest_side)
}

/// The size class's Home; the first-run layout the first time.
pub async fn home_layout(size_class: HomeSizeClass) -> Result<HomeLayoutModel> {
    home_backend::layout(&*backend()?, size_class)
}

/// Apply an edit and return the new layout. `continues` joins it to the
/// previous undo step (the later steps of one drag or grabbed move).
pub async fn home_edit(
    size_class: HomeSizeClass,
    edit: HomeEdit,
    continues: bool,
) -> Result<HomeLayoutModel> {
    home_backend::edit(&*backend()?, size_class, edit, continues)
}

/// Take the last change back.
pub async fn home_undo(size_class: HomeSizeClass) -> Result<HomeLayoutModel> {
    home_backend::undo(&*backend()?, size_class)
}

/// Zoom level 1–5 (fewer, larger rows as it grows); the tiles reflow.
pub async fn home_set_zoom(size_class: HomeSizeClass, zoom: u8) -> Result<HomeLayoutModel> {
    home_backend::set_zoom(&*backend()?, size_class, zoom)
}

pub async fn home_set_scroll_mode(
    size_class: HomeSizeClass,
    mode: HomeScrollMode,
) -> Result<HomeLayoutModel> {
    home_backend::set_scroll_mode(&*backend()?, size_class, mode)
}

/// Back to the first-run layout (undoable; zoom and scroll mode stay).
pub async fn home_reset(size_class: HomeSizeClass) -> Result<HomeLayoutModel> {
    home_backend::reset(&*backend()?, size_class)
}

/// What the add picker offers, with games matching `search`.
pub async fn home_add_options(
    size_class: HomeSizeClass,
    search: Option<String>,
) -> Result<HomeAddOptions> {
    home_backend::add_options(&*backend()?, size_class, search.as_deref())
}
