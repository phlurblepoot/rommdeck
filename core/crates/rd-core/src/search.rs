//! Search (design 05 §5.5): the mirror searched and ranked by
//! `rd_library::search`, grouped into games, platforms and collections,
//! and the recent searches the on-screen keyboard suggests.

use rd_library::search as ls;
/// Search's parsing and ranking (`rd_library::search`), for the bridge.
pub use rd_library::search::{
    Candidate, Rank, SearchFilters, SearchText, Tier, rank, rank_named, rank_names, sort_ranked,
};

use crate::error::{CoreError, Result};
use crate::library_pages::LibraryFolderView;
use crate::views::{GameTileView, PlatformView};
use crate::{Core, browse, settings};

/// The setting that keeps the recent searches (this device only).
pub const RECENT_SEARCHES: &str = "recent_searches";
/// How many recent searches are kept.
pub const RECENT_LIMIT: usize = 8;

/// One page of search results, grouped.
#[derive(Debug, Clone)]
pub struct SearchView {
    /// The ranked games of the page asked for.
    pub games: Vec<GameTileView>,
    /// Each game's tier, in the same order.
    pub tiers: Vec<Tier>,
    /// Games that match, in all.
    pub total: u32,
    /// Platforms whose name or slug match, best first (the first page
    /// only; none when a platform filter is on).
    pub platforms: Vec<PlatformView>,
    /// RomM collections whose name matches, best first (the first page
    /// only).
    pub collections: Vec<LibraryFolderView>,
}

/// The recent searches after searching for `text`: newest first, each once
/// (ignoring case and spacing), at most `limit`. Blank text changes nothing.
pub fn remember_recent(recent: &[String], text: &str, limit: usize) -> Vec<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return recent.iter().take(limit).cloned().collect();
    }
    let key = text.to_lowercase();
    std::iter::once(text)
        .chain(
            recent
                .iter()
                .filter(|r| {
                    r.split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase()
                        != key
                })
                .cloned(),
        )
        .take(limit)
        .collect()
}

impl Core {
    /// Search the mirror: ranked games (paged by `offset` and `limit`),
    /// plus the platforms and collections that match on the first page.
    pub fn search(
        &self,
        text: &str,
        filters: SearchFilters,
        offset: u32,
        limit: u32,
    ) -> Result<SearchView> {
        let s = &self.shared;
        let a = s.require_account()?;
        let parsed = SearchText::parse(text);
        if parsed.is_empty() {
            return Ok(SearchView {
                games: Vec::new(),
                tiers: Vec::new(),
                total: 0,
                platforms: Vec::new(),
                collections: Vec::new(),
            });
        }
        let hits = s.with_db(|c| {
            ls::search_games(c, a.server_id, &parsed, filters, offset, limit)
                .map_err(CoreError::from_anyhow)
        })?;
        let games = browse::tiles(s, &a, hits.rows)?;
        let first_page = offset == 0;
        let platforms = if first_page && filters.platform_id.is_none() {
            ls::rank_named(
                browse::platforms(s)?,
                &parsed,
                |p| {
                    vec![
                        p.platform.name.clone(),
                        p.platform.slug.clone(),
                        p.platform.fs_slug.clone(),
                    ]
                },
                |p| &p.platform.name,
            )
        } else {
            Vec::new()
        };
        let collections = if first_page {
            ls::rank_named(
                self.library_folders()?.collections,
                &parsed,
                |f| f.name.clone().into_iter().collect(),
                |f| f.name.as_deref().unwrap_or_default(),
            )
        } else {
            Vec::new()
        };
        Ok(SearchView {
            games,
            tiers: hits.tiers,
            total: hits.total,
            platforms,
            collections,
        })
    }

    /// The recent searches, newest first.
    pub fn recent_searches(&self) -> Result<Vec<String>> {
        self.shared
            .with_db(|c| Ok(settings::get::<Vec<String>>(c, RECENT_SEARCHES)?.unwrap_or_default()))
    }

    /// Remember a search the user ran (opened a result or pressed Done);
    /// returns the recent searches.
    pub fn remember_search(&self, text: &str) -> Result<Vec<String>> {
        self.shared.with_db(|c| {
            let recent = settings::get::<Vec<String>>(c, RECENT_SEARCHES)?.unwrap_or_default();
            let next = remember_recent(&recent, text, RECENT_LIMIT);
            if next != recent {
                settings::set(c, RECENT_SEARCHES, &next)?;
            }
            Ok(next)
        })
    }

    /// Forget the recent searches.
    pub fn clear_recent_searches(&self) -> Result<()> {
        self.shared
            .with_db(|c| settings::delete(c, RECENT_SEARCHES))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_recent_searches() {
        let r = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<String>>();
        let cases: Vec<(Vec<String>, &str, usize, Vec<String>)> = vec![
            (r(&[]), "zelda", 8, r(&["zelda"])),
            // Newest first.
            (r(&["zelda"]), "mario", 8, r(&["mario", "zelda"])),
            // Again: moves to the front once, case and spacing ignored, the
            // new spelling kept.
            (
                r(&["mario", "zelda"]),
                "  Zelda ",
                8,
                r(&["Zelda", "mario"]),
            ),
            (
                r(&["a", "b"]),
                "super   mario",
                8,
                r(&["super mario", "a", "b"]),
            ),
            (
                r(&["super mario", "a"]),
                "SUPER mario",
                8,
                r(&["SUPER mario", "a"]),
            ),
            // Blank changes nothing.
            (r(&["a"]), "   ", 8, r(&["a"])),
            // At most the limit.
            (r(&["a", "b", "c"]), "d", 3, r(&["d", "a", "b"])),
        ];
        for (recent, text, limit, want) in cases {
            assert_eq!(remember_recent(&recent, text, limit), want, "{text:?}");
        }
    }
}
