//! Search (design 05 §5.5): instant local search over the mirror, grouped
//! into games, platforms and collections, and the recent searches the
//! on-screen keyboard suggests. Parsing and ranking live in
//! `rd_library::search`; these are thin wrappers and DTOs.

use anyhow::Result;

use super::app::backend;
use super::library::LibraryFolder;
use super::types::{GameTile, PlatformTile};
use crate::setup_backend;

/// The search page's filters (set from the Select quick menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchFilters {
    pub platform_id: Option<i64>,
    pub installed_only: bool,
    pub favorites_only: bool,
}

/// How well a result's name matched, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMatch {
    /// The query is the whole name.
    Exact,
    /// The query starts the name.
    Prefix,
    /// The query's words start words of the name, in order.
    InOrder,
    /// …in any order.
    AnyOrder,
    /// One of RomM's alternative names matched.
    OtherName,
    /// The file name, a company, a genre or the platform matched.
    Elsewhere,
}

/// One page of search results.
#[derive(Debug, Clone)]
pub struct SearchResults {
    /// Ranked games of the page asked for.
    pub games: Vec<GameTile>,
    /// How each game matched, in the same order.
    pub matches: Vec<SearchMatch>,
    /// Games that match, in all.
    pub total: u32,
    pub offset: u32,
    /// Platforms that match, best first (first page only; none with a
    /// platform filter).
    pub platforms: Vec<PlatformTile>,
    /// RomM collections that match, best first (first page only).
    pub collections: Vec<LibraryFolder>,
    /// Time the core took, in microseconds.
    pub took_micros: u64,
}

/// Search the library. Empty text (or only `-exclusions`) gives no
/// results. `"…"` matches a phrase; `-word` leaves matches out.
pub async fn search(
    text: String,
    filters: SearchFilters,
    offset: u32,
    limit: u32,
) -> Result<SearchResults> {
    setup_backend::search(&*backend()?, &text, filters, offset, limit)
}

/// The recent searches, newest first (at most eight).
pub async fn search_recent() -> Result<Vec<String>> {
    setup_backend::recent_searches(&*backend()?)
}

/// Remember a search the user ran (opened a result, or pressed Done);
/// returns the recent searches.
pub async fn search_remember(text: String) -> Result<Vec<String>> {
    setup_backend::remember_search(&*backend()?, &text)
}

/// Forget the recent searches.
pub async fn search_clear_recent() -> Result<()> {
    setup_backend::clear_recent_searches(&*backend()?)
}
