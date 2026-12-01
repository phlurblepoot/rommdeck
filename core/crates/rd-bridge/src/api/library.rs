//! The Library pages (design 05 §5.3): the folders shown with the platforms
//! (All games, smart folders and RomM collections), the jump index of a
//! list for L3/R3, the rows of the rows layout, and the summary the list
//! layout's details pane shows. The rules live in `rd_core::library_pages`;
//! these are thin wrappers and DTOs. Lists themselves come from
//! `library_page` (`api::app`).

use anyhow::Result;
use flutter_rust_bridge::frb;

use super::app::backend;
use super::home::HomeSmartFolder;
use super::types::{GameTile, LibraryQuery, SyncBadge};
use crate::library_backend;

/// What a folder on the Library page is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryFolderKind {
    AllGames,
    Smart {
        folder: HomeSmartFolder,
    },
    /// A RomM collection by its server id; `smart` for RomM's rule-based
    /// ones (their ids overlap with regular ones).
    Collection {
        collection_id: i64,
        smart: bool,
    },
}

/// A folder card: what it shows and the games page it opens.
#[derive(Debug, Clone)]
pub struct LibraryFolder {
    pub kind: LibraryFolderKind,
    /// A collection's name; `None` for the folders the UI names.
    pub name: Option<String>,
    pub description: Option<String>,
    /// ARGB for collections; `None` for the folders the theme colours.
    pub color: Option<u32>,
    /// Games in it.
    pub count: u32,
    /// Local files of cached covers of its first games (up to four).
    pub cover_paths: Vec<String>,
    /// The games page it opens.
    pub query: LibraryQuery,
}

/// The Library page's folders, by section.
#[derive(Debug, Clone)]
pub struct LibraryFolders {
    /// All games, then the smart folders that have games: Continue
    /// playing, Favourites, Recently added, Installed, Never played.
    pub smart: Vec<LibraryFolder>,
    /// Regular collections, then smart ones, each by name (empty ones left
    /// out).
    pub collections: Vec<LibraryFolder>,
}

/// What a list's jumps step through: the sort's own groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryJumpKind {
    /// By name: `A`–`Z`, `#` for digits and symbols.
    Letter,
    /// By release date: `1994`; empty for games with no date.
    Year,
    /// By last played or date added: `2026-11`; empty for never played.
    Month,
}

/// A run of games that share a jump key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryJump {
    pub key: String,
    /// The list position of its first game.
    pub offset: u32,
    pub count: u32,
}

/// Where L3/R3 can jump to in one list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryJumpIndex {
    pub kind: LibraryJumpKind,
    pub jumps: Vec<LibraryJump>,
    /// Games in the list.
    pub total: u32,
}

/// What a row of the rows layout holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryRowKind {
    /// Played games, latest first.
    ContinuePlaying,
    Installed,
    Genre {
        name: String,
    },
    /// Newest on the server first.
    RecentlyAdded,
    /// Everything on the page, in its own order.
    All,
}

/// A row: its games are what `query` lists (page them with
/// `library_page`).
#[derive(Debug, Clone)]
pub struct LibraryRow {
    pub kind: LibraryRowKind,
    pub query: LibraryQuery,
    pub total: u32,
}

/// What the list layout's details pane shows about the focused game. Read
/// from this device only, so it is cheap to ask as focus moves.
#[derive(Debug, Clone)]
pub struct GameSummary {
    pub tile: GameTile,
    pub summary: Option<String>,
    pub release_year: Option<i32>,
    pub genres: Vec<String>,
    /// Across all devices when the server's figure is known, else on this
    /// one.
    pub playtime_minutes: u32,
    /// The save status.
    pub save: SyncBadge,
    /// Save slots in the local history.
    pub save_slots: u32,
    /// ISO-8601 UTC: when a save last agreed with the server.
    pub last_synced: Option<String>,
    /// Local file of the large cover, when cached.
    pub hero_path: Option<String>,
}

/// The Library page's folders with counts and a few covers each.
pub async fn library_folders() -> Result<LibraryFolders> {
    library_backend::folders(&*backend()?)
}

/// Where L3/R3 can jump to in the list `query` gives.
pub async fn library_jump_index(query: LibraryQuery) -> Result<LibraryJumpIndex> {
    library_backend::jump_index(&*backend()?, &query)
}

/// Where a jump from list position `position` lands: forward, the start of
/// the next group; back, the start of the group before the current one (or
/// of the first, from inside it). None when there is nowhere to go.
#[frb(sync)]
pub fn library_jump_from(
    index: LibraryJumpIndex,
    position: u32,
    forward: bool,
) -> Option<LibraryJump> {
    library_backend::jump_from(&index, position, forward)
}

/// The rows layout's rows for a page whose games `query` lists: Continue
/// playing, Installed, a row per large genre, Recently added, then all.
pub async fn library_rows(query: LibraryQuery) -> Result<Vec<LibraryRow>> {
    library_backend::rows(&*backend()?, &query)
}

/// The details pane's summary of one game: summary, genres, play time and
/// save status, without asking the server.
pub async fn game_summary(game_id: i64) -> Result<GameSummary> {
    library_backend::summary(&*backend()?, game_id)
}
