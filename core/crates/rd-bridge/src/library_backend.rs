//! The Library pages for both backends (`api::library`): the core's read
//! models mapped to DTOs, and the demo's, which use the same pure rules
//! (`rd_core::library_pages`) over the built-in sample library.

use anyhow::Result;
use chrono::SecondsFormat;
use rd_core::library_pages::{
    self as lp, FolderKind, Jump, JumpIndex, JumpKind, RowFacts, RowKind, RowPlan, SMART_FOLDERS,
};
use rd_core::library_pages::{folder_query, jump_from as core_jump_from, jump_runs, plan_rows};
use rd_core::GameQuery;

use crate::api::library::*;
use crate::api::types::*;
use crate::backend::Backend;
use crate::core_backend::{game_query, game_tile};
use crate::demo::{DemoBackend, DemoGame};
use crate::home_backend::{library_query, smart_dto, DEMO_COLLECTIONS};

fn path(p: std::path::PathBuf) -> String {
    p.to_string_lossy().into_owned()
}

fn folder_kind(k: FolderKind) -> LibraryFolderKind {
    match k {
        FolderKind::AllGames => LibraryFolderKind::AllGames,
        FolderKind::Smart(f) => LibraryFolderKind::Smart {
            folder: smart_dto(f),
        },
        FolderKind::Collection { id, smart } => LibraryFolderKind::Collection {
            collection_id: id,
            smart,
        },
    }
}

pub(crate) fn folder(f: lp::LibraryFolderView) -> LibraryFolder {
    LibraryFolder {
        kind: folder_kind(f.kind),
        name: f.name,
        description: f.description,
        color: f.color,
        count: f.count,
        cover_paths: f.cover_paths.into_iter().map(path).collect(),
        query: library_query(&f.query),
    }
}

fn jump_kind(k: JumpKind) -> LibraryJumpKind {
    match k {
        JumpKind::Letter => LibraryJumpKind::Letter,
        JumpKind::Year => LibraryJumpKind::Year,
        JumpKind::Month => LibraryJumpKind::Month,
    }
}

fn jump(j: Jump) -> LibraryJump {
    LibraryJump {
        key: j.key,
        offset: j.offset,
        count: j.count,
    }
}

fn jump_index_dto(i: JumpIndex) -> LibraryJumpIndex {
    LibraryJumpIndex {
        kind: jump_kind(i.kind),
        jumps: i.jumps.into_iter().map(jump).collect(),
        total: i.total,
    }
}

fn row(r: RowPlan) -> LibraryRow {
    LibraryRow {
        kind: match r.kind {
            RowKind::ContinuePlaying => LibraryRowKind::ContinuePlaying,
            RowKind::Installed => LibraryRowKind::Installed,
            RowKind::Genre(name) => LibraryRowKind::Genre { name },
            RowKind::RecentlyAdded => LibraryRowKind::RecentlyAdded,
            RowKind::All => LibraryRowKind::All,
        },
        query: library_query(&r.query),
        total: r.total,
    }
}

fn sync_badge(b: rd_core::SyncBadge) -> SyncBadge {
    match b {
        rd_core::SyncBadge::None => SyncBadge::None,
        rd_core::SyncBadge::Synced => SyncBadge::Synced,
        rd_core::SyncBadge::Pending => SyncBadge::Pending,
        rd_core::SyncBadge::Conflict => SyncBadge::Conflict,
        rd_core::SyncBadge::Offline => SyncBadge::Offline,
    }
}

// ---------- Dispatch ----------

pub fn folders(b: &Backend) -> Result<LibraryFolders> {
    match b {
        Backend::Core(c) => {
            let v = c.core().library_folders()?;
            Ok(LibraryFolders {
                smart: v.smart.into_iter().map(folder).collect(),
                collections: v.collections.into_iter().map(folder).collect(),
            })
        }
        Backend::Demo(d) => demo_folders(d),
    }
}

pub fn jump_index(b: &Backend, q: &LibraryQuery) -> Result<LibraryJumpIndex> {
    match b {
        Backend::Core(c) => Ok(jump_index_dto(c.core().library_jump_index(&game_query(q))?)),
        Backend::Demo(d) => demo_jump_index(d, q),
    }
}

pub fn jump_from(index: &LibraryJumpIndex, position: u32, forward: bool) -> Option<LibraryJump> {
    let jumps: Vec<Jump> = index
        .jumps
        .iter()
        .map(|j| Jump {
            key: j.key.clone(),
            offset: j.offset,
            count: j.count,
        })
        .collect();
    core_jump_from(&jumps, position, forward).cloned().map(jump)
}

pub fn rows(b: &Backend, q: &LibraryQuery) -> Result<Vec<LibraryRow>> {
    match b {
        Backend::Core(c) => Ok(c
            .core()
            .library_rows(&game_query(q))?
            .into_iter()
            .map(row)
            .collect()),
        Backend::Demo(d) => demo_rows(d, q),
    }
}

pub fn summary(b: &Backend, id: i64) -> Result<GameSummary> {
    match b {
        Backend::Core(c) => {
            let s = c.core().game_summary(rd_model::GameId(id))?;
            Ok(GameSummary {
                tile: game_tile(s.tile),
                summary: s.summary,
                release_year: s.release_year,
                genres: s.genres,
                playtime_minutes: s.playtime_minutes,
                save: sync_badge(s.save),
                save_slots: s.save_slots,
                last_synced: s
                    .last_synced
                    .map(|t| t.to_rfc3339_opts(SecondsFormat::Secs, true)),
                hero_path: s.hero_path.map(path),
            })
        }
        Backend::Demo(d) => demo_summary(d, id),
    }
}

// ---------- The demo ----------

/// The demo's genres, by title (invented, like the games).
pub(crate) fn demo_genres(title: &str) -> &'static [&'static str] {
    match title {
        "Lantern Keep" | "Hollow Grove" => &["Adventure", "RPG"],
        "Pixel Racer" | "Velvet Circuit" | "River Run Advance" | "Neon Drift"
        | "Summit Rally 64" => &["Racing"],
        "Moonlit Mansion" | "Harbor Lights" | "Garden Detective" => &["Adventure", "Puzzle"],
        "Copper Knight" | "Chrome Ninja" => &["Action", "Platformer"],
        "Tidepool Trek" | "Signal Lost" | "Twin Screen Tales" | "Glass Cathedral" => &["Adventure"],
        "Sky Garden" | "Owl Post" | "Brick Garden" | "Lumen Labs" | "Twin Discs" => &["Puzzle"],
        "Crystal Courier" | "Ember Saga" | "Saltwater Requiem" => &["RPG"],
        "Tiny Dungeon" => &["RPG", "Action"],
        "Pocket Farm" => &["Simulation"],
        "Starfall Tactics" | "Mosaic Mages" => &["Strategy", "RPG"],
        "Clockwork Isle" => &["Platformer", "Adventure"],
        "Paper Fortress" => &["Strategy"],
        "Orbit Golf" => &["Sports"],
        "Thunder Valley" => &["Action"],
        "Stylus Quest" => &["Puzzle", "Adventure"],
        "Folded Worlds" => &["Platformer", "Puzzle"],
        "Blast Track" => &["Racing", "Action"],
        "Coral Kingdom" => &["Platformer"],
        "Turbo Comet" => &["Shooter", "Action"],
        "Iron Harbor" => &["Shooter"],
        "Midnight Metro" => &["Action", "Adventure"],
        "Polygon Pilots" => &["Shooter", "Racing"],
        _ => &["Adventure"],
    }
}

/// Which games a demo smart collection holds.
type DemoRule = fn(&GameTile) -> bool;

/// The demo's smart collections (RomM's rule-based ones): id, name and
/// their rule. Their ids overlap the regular ones, as on a real server.
const DEMO_SMART_COLLECTIONS: &[(i64, &str, DemoRule)] = &[
    (1, "Handheld picks", |g| {
        matches!(g.platform_slug.as_str(), "gb" | "gba" | "nds")
    }),
    (2, "Unfinished business", |g| {
        g.last_played.is_some() && !g.favorite
    }),
];

/// Whether a demo game is in a collection, as `LibraryQuery.collection_id`
/// names it (minus the id for a smart one).
pub(crate) fn demo_in_collection(collection_id: i64, tile: &GameTile) -> bool {
    if collection_id < 0 {
        DEMO_SMART_COLLECTIONS
            .iter()
            .any(|(id, _, rule)| *id == -collection_id && rule(tile))
    } else {
        crate::home_backend::demo_collection_has(collection_id, &tile.name)
    }
}

fn demo_folders(demo: &DemoBackend) -> Result<LibraryFolders> {
    let count =
        |q: &GameQuery| -> Result<u32> { Ok(demo.library_page(&library_query(q), 0, 0)?.total) };
    let mut smart = Vec::new();
    let kinds = std::iter::once(FolderKind::AllGames).chain(SMART_FOLDERS.map(FolderKind::Smart));
    for kind in kinds {
        let q = folder_query(kind);
        let n = count(&q)?;
        if n == 0 && kind != FolderKind::AllGames {
            continue;
        }
        smart.push(LibraryFolder {
            kind: folder_kind(kind),
            name: None,
            description: None,
            color: None,
            count: n,
            cover_paths: Vec::new(),
            query: library_query(&q),
        });
    }
    let regular = DEMO_COLLECTIONS
        .iter()
        .map(|(id, name, _)| (*id, *name, false));
    let rule_based = DEMO_SMART_COLLECTIONS
        .iter()
        .map(|(id, name, _)| (*id, *name, true));
    let mut collections = Vec::new();
    for (id, name, smart) in regular.chain(rule_based) {
        let q = folder_query(FolderKind::Collection { id, smart });
        collections.push(LibraryFolder {
            kind: LibraryFolderKind::Collection {
                collection_id: id,
                smart,
            },
            name: Some(name.to_owned()),
            description: None,
            color: Some(rd_core::art::color_for(name)),
            count: count(&q)?,
            cover_paths: Vec::new(),
            query: library_query(&q),
        });
    }
    Ok(LibraryFolders { smart, collections })
}

/// A demo game's jump key under a sort: as the core's mirror keys them.
fn demo_key(g: &DemoGame, sort: LibrarySort) -> String {
    match sort {
        LibrarySort::Name => lp::letter_of(&g.tile.name.to_lowercase()),
        LibrarySort::ReleaseDate => g.year.to_string(),
        LibrarySort::LastPlayed => g
            .tile
            .last_played
            .as_deref()
            .map(|t| t.chars().take(7).collect())
            .unwrap_or_default(),
        // Newest first: a month further back every five games.
        LibrarySort::RecentlyAdded => {
            let back = (g.added_rank / 5) as i32;
            format!("2026-{:02}", (11 - back).max(1))
        }
    }
}

fn demo_jump_index(demo: &DemoBackend, q: &LibraryQuery) -> Result<LibraryJumpIndex> {
    let games = demo.select(q)?;
    let total = games.len() as u32;
    let kind = lp::jump_kind(game_query(q).sort);
    Ok(jump_index_dto(JumpIndex {
        kind,
        jumps: jump_runs(games.iter().map(|g| demo_key(g, q.sort))),
        total,
    }))
}

fn demo_rows(demo: &DemoBackend, q: &LibraryQuery) -> Result<Vec<LibraryRow>> {
    let games = demo.select(q)?;
    let mut genres: Vec<(String, u32)> = Vec::new();
    for g in &games {
        for genre in g.genres {
            match genres.iter_mut().find(|(name, _)| name == genre) {
                Some((_, n)) => *n += 1,
                None => genres.push(((*genre).to_owned(), 1)),
            }
        }
    }
    genres.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let facts = RowFacts {
        total: games.len() as u32,
        played: games
            .iter()
            .filter(|g| g.tile.last_played.is_some())
            .count() as u32,
        installed: games
            .iter()
            .filter(|g| matches!(g.tile.install, InstallStatus::Installed))
            .count() as u32,
        genres,
    };
    Ok(plan_rows(&game_query(q), &facts)
        .into_iter()
        .map(row)
        .collect())
}

fn demo_summary(demo: &DemoBackend, id: i64) -> Result<GameSummary> {
    let g = demo.game(id)?;
    let installed = matches!(g.tile.install, InstallStatus::Installed);
    Ok(GameSummary {
        summary: Some(format!(
            "{} is a sample game in RommDeck's demo library. Real games show their description, genres and media from your RomM server here.",
            g.tile.name
        )),
        release_year: Some(g.year),
        genres: g.genres.iter().map(|s| (*s).to_owned()).collect(),
        playtime_minutes: if g.tile.last_played.is_some() { 135 } else { 0 },
        save: g.tile.sync,
        save_slots: u32::from(installed),
        last_synced: installed.then(|| "2026-11-29T21:04:00Z".to_owned()),
        hero_path: None,
        tile: g.tile,
    })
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

    fn query(f: impl FnOnce(&mut LibraryQuery)) -> LibraryQuery {
        let mut q = LibraryQuery {
            platform_id: None,
            collection_id: None,
            search: None,
            installed_only: false,
            favorites_only: false,
            played: None,
            genre: None,
            sort: LibrarySort::Name,
            reverse: false,
        };
        f(&mut q);
        q
    }

    fn names(demo: &DemoBackend, q: &LibraryQuery) -> Vec<String> {
        demo.library_page(q, 0, 100)
            .unwrap()
            .items
            .into_iter()
            .map(|g| g.name)
            .collect()
    }

    #[test]
    fn the_demo_has_believable_folders_and_collections() {
        let (_dir, demo) = demo();
        let f = demo_folders(&demo).unwrap();
        assert_eq!(f.smart[0].kind, LibraryFolderKind::AllGames);
        assert_eq!(f.smart[0].count, 40);
        assert!(f.smart.iter().any(|s| matches!(
            s.kind,
            LibraryFolderKind::Smart {
                folder: crate::api::home::HomeSmartFolder::Favorites
            }
        )));
        let collections: Vec<(String, bool, u32)> = f
            .collections
            .iter()
            .map(|c| match c.kind {
                LibraryFolderKind::Collection { smart, .. } => {
                    (c.name.clone().unwrap(), smart, c.count)
                }
                _ => panic!("{:?}", c.kind),
            })
            .collect();
        assert_eq!(
            collections,
            vec![
                ("Couch co-op".to_owned(), false, 4),
                ("Weekend RPGs".to_owned(), false, 5),
                ("Handheld picks".to_owned(), true, 15),
                ("Unfinished business".to_owned(), true, 6),
            ]
        );
        // Each opens its own games.
        for c in &f.collections {
            assert_eq!(names(&demo, &c.query).len() as u32, c.count);
        }
        assert!(names(&demo, &f.collections[2].query).contains(&"Tiny Dungeon".to_owned()));
    }

    #[test]
    fn demo_lists_sort_both_ways_and_filter_by_genre() {
        let (_dir, demo) = demo();
        let snes = |f: fn(&mut LibraryQuery)| {
            query(|q| {
                q.platform_id = Some(2);
                f(q);
            })
        };
        assert_eq!(
            names(&demo, &snes(|_| {})),
            [
                "Crystal Courier",
                "Ember Saga",
                "Harbor Lights",
                "Sky Garden",
                "Velvet Circuit"
            ]
        );
        assert_eq!(
            names(&demo, &snes(|q| q.reverse = true)),
            [
                "Velvet Circuit",
                "Sky Garden",
                "Harbor Lights",
                "Ember Saga",
                "Crystal Courier"
            ]
        );
        assert_eq!(
            names(&demo, &snes(|q| q.genre = Some("RPG".into()))),
            ["Crystal Courier", "Ember Saga"]
        );
        // Never-played games stay last whichever way; played ones go
        // oldest first.
        let reversed = demo
            .select(&query(|q| {
                q.sort = LibrarySort::LastPlayed;
                q.reverse = true;
            }))
            .unwrap();
        let played: Vec<&str> = reversed
            .iter()
            .map_while(|g| g.tile.last_played.as_deref())
            .collect();
        assert!(played.len() > 1);
        assert!(played.windows(2).all(|w| w[0] <= w[1]), "{played:?}");
        assert!(reversed[played.len()..]
            .iter()
            .all(|g| g.tile.last_played.is_none()));
    }

    #[test]
    fn demo_jumps_rows_and_summaries() {
        let (_dir, demo) = demo();
        let index = demo_jump_index(&demo, &query(|_| {})).unwrap();
        assert_eq!(index.kind, LibraryJumpKind::Letter);
        assert_eq!(index.total, 40);
        assert_eq!(index.jumps.first().unwrap().key, "B");
        assert_eq!(index.jumps.iter().map(|j| j.count).sum::<u32>(), 40);
        let next = jump_from(&index, 0, true).unwrap();
        assert_eq!(next.offset, index.jumps[1].offset);
        assert_eq!(jump_from(&index, 0, false), None);

        let years = demo_jump_index(&demo, &query(|q| q.sort = LibrarySort::ReleaseDate)).unwrap();
        assert_eq!(years.kind, LibraryJumpKind::Year);

        let rows = demo_rows(&demo, &query(|_| {})).unwrap();
        let kinds: Vec<&LibraryRowKind> = rows.iter().map(|r| &r.kind).collect();
        assert_eq!(kinds[0], &LibraryRowKind::ContinuePlaying);
        assert_eq!(kinds[1], &LibraryRowKind::Installed);
        assert!(kinds
            .iter()
            .any(|k| matches!(k, LibraryRowKind::Genre { name } if name == "Adventure")));
        assert_eq!(kinds[kinds.len() - 2], &LibraryRowKind::RecentlyAdded);
        assert_eq!(kinds[kinds.len() - 1], &LibraryRowKind::All);
        for r in &rows {
            assert_eq!(
                demo.library_page(&r.query, 0, 0).unwrap().total,
                r.total,
                "{:?}",
                r.kind
            );
        }

        let s = demo_summary(&demo, 105).unwrap();
        assert_eq!(s.tile.name, "Harbor Lights");
        assert_eq!(s.genres, ["Adventure", "Puzzle"]);
        assert_eq!(s.save, SyncBadge::Conflict);
        assert_eq!(s.save_slots, 1);
    }
}
