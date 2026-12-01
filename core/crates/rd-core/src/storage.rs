//! Space on this device (design 02 §2.5 "Space management", 05 §5.5
//! Downloads): installed games grouped by library folder with their sizes
//! and each folder's free space, and "Free up space": installs in the order
//! worth removing first, uninstalled several at a time.
//!
//! **Free-up order.** The game untouched for longest comes first: a game's
//! last touch is when it was last played (here or, through RomM, anywhere)
//! or, if later or never played, when it was installed. Ties go to the
//! bigger game, then by name. A game installed yesterday and never played
//! is not suggested ahead of one last played a year ago.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;

use chrono::{DateTime, Utc};
use rd_db::rusqlite::params;
use rd_library::{query, roots};
use rd_model::GameId;

use crate::error::{CoreError, Result};
use crate::views::{GameTileView, RootView};
use crate::{Shared, browse, downloads};

/// An installed game and the space it takes.
#[derive(Debug, Clone, PartialEq)]
pub struct InstalledGameView {
    pub tile: GameTileView,
    /// The library folder it is in; None for a game found in place
    /// (a linked install, "Find games I already have").
    pub root_id: Option<i64>,
    pub size_bytes: u64,
    /// RFC 3339 UTC.
    pub installed_at: Option<String>,
    /// Last played here or anywhere, RFC 3339 UTC.
    pub last_played: Option<String>,
}

/// A library folder with its free space and the games in it.
#[derive(Debug, Clone, PartialEq)]
pub struct RootUsageView {
    pub root: RootView,
    /// Largest first.
    pub games: Vec<InstalledGameView>,
}

/// Installed games by library folder.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StorageView {
    /// In the order the folders were added.
    pub roots: Vec<RootUsageView>,
    /// Games found in place, outside the library folders. Largest first.
    pub elsewhere: Vec<InstalledGameView>,
}

/// What uninstalling several games did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UninstallReport {
    pub removed: Vec<GameId>,
    /// The installs' recorded sizes, added up.
    pub freed_bytes: u64,
    /// Games left as they were, with why.
    pub failed: Vec<(GameId, String)>,
}

fn parse(t: Option<&str>) -> Option<DateTime<Utc>> {
    t.and_then(rd_romm::time::parse_datetime)
}

/// What the space orders look at, so the demo backend orders its sample
/// installs the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaceKey<'a> {
    pub id: i64,
    pub name: &'a str,
    pub size_bytes: u64,
    /// RFC 3339.
    pub installed_at: Option<&'a str>,
    /// RFC 3339.
    pub last_played: Option<&'a str>,
}

impl InstalledGameView {
    pub fn key(&self) -> SpaceKey<'_> {
        SpaceKey {
            id: self.tile.game.id,
            name: &self.tile.game.name,
            size_bytes: self.size_bytes,
            installed_at: self.installed_at.as_deref(),
            last_played: self.last_played.as_deref(),
        }
    }
}

/// When a game was last touched: played or installed, whichever is later.
pub fn last_touched(g: SpaceKey<'_>) -> Option<DateTime<Utc>> {
    parse(g.last_played).max(parse(g.installed_at))
}

/// The free-up order (see the module docs): least recently touched first,
/// then the bigger game, then by name. A game with no date at all comes first.
pub fn free_up_order(a: SpaceKey<'_>, b: SpaceKey<'_>) -> Ordering {
    last_touched(a)
        .cmp(&last_touched(b))
        .then(b.size_bytes.cmp(&a.size_bytes))
        .then_with(|| by_name(a, b))
}

/// The order inside a folder: largest first, then by name.
pub fn by_size(a: SpaceKey<'_>, b: SpaceKey<'_>) -> Ordering {
    b.size_bytes.cmp(&a.size_bytes).then_with(|| by_name(a, b))
}

fn by_name(a: SpaceKey<'_>, b: SpaceKey<'_>) -> Ordering {
    a.name
        .to_lowercase()
        .cmp(&b.name.to_lowercase())
        .then(a.id.cmp(&b.id))
}

/// What kind of volume a library folder is on, when its path says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Volume {
    /// Android's shared internal storage.
    Internal,
    /// A removable card.
    SdCard,
}

/// The volume of a library folder whose path says what it is: on Android,
/// the shared internal storage or a removable card (named by its
/// file-system id, `1234-ABCD`). None elsewhere: the UI shows the path.
/// The UI names it (design 05 §5.10).
pub fn root_volume(path: &str) -> Option<Volume> {
    let volume = |rest: &str| rest.split('/').find(|p| !p.is_empty()).map(str::to_owned);
    let card = |v: &str| {
        v.len() == 9
            && v.as_bytes()[4] == b'-'
            && v.chars()
                .filter(|&c| c != '-')
                .all(|c| c.is_ascii_hexdigit())
    };
    if path == "/sdcard" || path.starts_with("/sdcard/") {
        return Some(Volume::Internal);
    }
    let rest = path
        .strip_prefix("/storage/")
        .or_else(|| path.strip_prefix("/mnt/media_rw/"))?;
    match volume(rest)?.as_str() {
        "emulated" | "self" => Some(Volume::Internal),
        v if card(v) => Some(Volume::SdCard),
        _ => None,
    }
}

/// Groups installed games by folder: every folder appears (an empty one
/// too), games whose folder is unknown go to `elsewhere`. Each list is in
/// [`by_size`] order.
pub fn group_by_root(roots: Vec<RootView>, games: Vec<InstalledGameView>) -> StorageView {
    let mut by_root: HashMap<i64, Vec<InstalledGameView>> = HashMap::new();
    let mut elsewhere = Vec::new();
    for g in games {
        match g.root_id.filter(|id| roots.iter().any(|r| r.id == *id)) {
            Some(id) => by_root.entry(id).or_default().push(g),
            None => elsewhere.push(g),
        }
    }
    elsewhere.sort_by(|a, b| by_size(a.key(), b.key()));
    StorageView {
        roots: roots
            .into_iter()
            .map(|root| {
                let mut games = by_root.remove(&root.id).unwrap_or_default();
                games.sort_by(|a, b| by_size(a.key(), b.key()));
                RootUsageView { root, games }
            })
            .collect(),
        elsewhere,
    }
}

/// Every installed game (installed or orphaned: its files are on disk),
/// hidden ones too.
fn installed_games(s: &Shared) -> Result<Vec<InstalledGameView>> {
    let a = s.require_account()?;
    let rows = s.with_db(|c| {
        let mut stmt = c.prepare(
            "SELECT game_id, root_id, size_bytes, installed_at FROM install
             WHERE server_id = ?1 AND state IN ('installed', 'orphaned')",
        )?;
        let installs = stmt
            .query_map(params![a.server_id.0], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, i64>(2)?.max(0) as u64,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<rd_db::rusqlite::Result<Vec<_>>>()?;
        let mut out = Vec::with_capacity(installs.len());
        for (game, root, size, installed_at) in installs {
            if let Some(row) =
                query::game(c, a.server_id, GameId(game)).map_err(CoreError::from_anyhow)?
            {
                out.push((row, root, size, installed_at));
            }
        }
        Ok(out)
    })?;
    let meta: Vec<_> = rows
        .iter()
        .map(|(_, root, size, at)| (*root, *size, at.clone()))
        .collect();
    let tiles = browse::tiles(s, &a, rows.into_iter().map(|(row, ..)| row).collect())?;
    Ok(tiles
        .into_iter()
        .zip(meta)
        .map(
            |(tile, (root_id, size_bytes, installed_at))| InstalledGameView {
                last_played: tile.game.last_played.clone(),
                tile,
                root_id,
                size_bytes,
                installed_at,
            },
        )
        .collect())
}

/// The library folders with their free space, the space their games use,
/// and the games.
pub(crate) fn storage(s: &Shared) -> Result<StorageView> {
    let games = installed_games(s)?;
    let rows = s.with_db(|c| roots::list(c).map_err(CoreError::from_anyhow))?;
    let roots = rows
        .into_iter()
        .map(|r| RootView {
            free_bytes: roots::free_bytes(Path::new(&r.path)).unwrap_or(0),
            used_by_games: games
                .iter()
                .filter(|g| g.root_id == Some(r.id))
                .map(|g| g.size_bytes)
                .sum(),
            id: r.id,
            path: r.path,
        })
        .collect();
    Ok(group_by_root(roots, games))
}

/// "Free up space": every installed game, in the [`free_up_order`].
pub(crate) fn free_up_candidates(s: &Shared) -> Result<Vec<InstalledGameView>> {
    let mut games = installed_games(s)?;
    games.sort_by(|a, b| free_up_order(a.key(), b.key()));
    Ok(games)
}

/// Uninstall several games (their saves stay with the emulator and in the
/// vault). A game that cannot go (it is running) is reported and the rest
/// still go.
pub(crate) fn uninstall_many(s: &Shared, games: &[GameId]) -> Result<UninstallReport> {
    let a = s.require_account()?;
    let mut report = UninstallReport::default();
    for &game in games {
        let size = s.with_db(|c| {
            Ok(rd_library::install::get(c, a.server_id, game)
                .map_err(CoreError::from_anyhow)?
                .map(|i| i.size_bytes))
        })?;
        let Some(size) = size else { continue };
        match downloads::uninstall(s, game) {
            Ok(()) => {
                report.removed.push(game);
                report.freed_bytes += size;
            }
            Err(e) => report.failed.push((game, e.to_string())),
        }
    }
    tracing::info!(
        removed = report.removed.len(),
        failed = report.failed.len(),
        freed = report.freed_bytes,
        "free up space"
    );
    Ok(report)
}

#[cfg(test)]
mod tests {
    use rd_library::query::GameRow;
    use rd_model::InstallState;

    use super::*;
    use crate::views::SyncBadge;

    fn game(
        id: i64,
        name: &str,
        root: Option<i64>,
        size: u64,
        installed: Option<&str>,
        played: Option<&str>,
    ) -> InstalledGameView {
        InstalledGameView {
            tile: GameTileView {
                game: GameRow {
                    id,
                    platform_id: 1,
                    platform_slug: "snes".into(),
                    platform_name: "Super Nintendo".into(),
                    name: name.into(),
                    fs_name: format!("{name}.sfc"),
                    cover_small: None,
                    cover_large: None,
                    install_state: InstallState::Installed,
                    install_progress: None,
                    favorite: false,
                    last_played: played.map(str::to_owned),
                    release_year: None,
                    size_bytes: size,
                    has_multiple_files: false,
                },
                cover_path: None,
                color: 0,
                sync: SyncBadge::None,
                install_error: None,
            },
            root_id: root,
            size_bytes: size,
            installed_at: installed.map(str::to_owned),
            last_played: played.map(str::to_owned),
        }
    }

    fn root(id: i64) -> RootView {
        RootView {
            id,
            path: format!("/games/{id}"),
            free_bytes: 0,
            used_by_games: 0,
        }
    }

    #[test]
    fn free_up_suggests_the_longest_untouched_first() {
        let games = vec![
            // Played last week.
            game(
                1,
                "Recent",
                Some(1),
                10,
                Some("2025-01-01T00:00:00Z"),
                Some("2026-11-24T10:00:00Z"),
            ),
            // Played a year ago.
            game(
                2,
                "Dusty",
                Some(1),
                10,
                Some("2024-01-01T00:00:00Z"),
                Some("2025-11-30T10:00:00Z"),
            ),
            // Installed yesterday, never played: touched yesterday.
            game(3, "Fresh", Some(1), 99, Some("2026-11-30T10:00:00Z"), None),
            // Installed two years ago, never played.
            game(
                4,
                "Forgotten",
                Some(2),
                10,
                Some("2024-11-30T10:00:00Z"),
                None,
            ),
            // Played a year ago too, but bigger: first of the two.
            game(
                5,
                "Big dusty",
                None,
                50,
                None,
                Some("2025-11-30T10:00:00+00:00"),
            ),
            // Nothing known: first of all.
            game(6, "Unknown", Some(2), 1, None, None),
            // Played on another device after a recent install here.
            game(
                7,
                "Elsewhere",
                Some(1),
                10,
                Some("2026-11-01T00:00:00Z"),
                Some("2026-11-29T00:00:00Z"),
            ),
        ];
        let mut sorted = games.clone();
        sorted.sort_by(|a, b| free_up_order(a.key(), b.key()));
        let ids: Vec<i64> = sorted.iter().map(|g| g.tile.game.id).collect();
        assert_eq!(ids, vec![6, 4, 5, 2, 1, 7, 3]);
    }

    #[test]
    fn last_touched_is_the_later_of_played_and_installed() {
        // (installed, played, touched)
        let table = [
            (None, None, None),
            (
                Some("2026-01-01T00:00:00Z"),
                None,
                Some("2026-01-01T00:00:00Z"),
            ),
            (
                None,
                Some("2026-02-01T00:00:00Z"),
                Some("2026-02-01T00:00:00Z"),
            ),
            (
                Some("2026-03-01T00:00:00Z"),
                Some("2026-02-01T00:00:00Z"),
                Some("2026-03-01T00:00:00Z"),
            ),
            (
                Some("not a date"),
                Some("2026-02-01T00:00:00Z"),
                Some("2026-02-01T00:00:00Z"),
            ),
        ];
        for (installed, played, want) in table {
            let g = game(1, "G", None, 1, installed, played);
            assert_eq!(
                last_touched(g.key()),
                want.and_then(rd_romm::time::parse_datetime),
                "{installed:?} {played:?}"
            );
        }
    }

    #[test]
    fn android_folders_get_friendly_names() {
        // (path, label)
        let table = [
            (
                "/storage/emulated/0/RommDeck/Library",
                Some(Volume::Internal),
            ),
            ("/storage/self/primary/Games", Some(Volume::Internal)),
            ("/sdcard/RommDeck", Some(Volume::Internal)),
            ("/storage/1234-ABCD/RommDeck", Some(Volume::SdCard)),
            ("/mnt/media_rw/0A1B-2C3D/Games", Some(Volume::SdCard)),
            ("/storage/usb-drive/Games", None),
            ("/storage/", None),
            ("/home/someone/RommDeck/Library", None),
            (r"D:\Games", None),
        ];
        for (path, label) in table {
            assert_eq!(root_volume(path), label, "{path}");
        }
    }

    #[test]
    fn games_are_grouped_by_folder_largest_first() {
        let games = vec![
            game(1, "b small", Some(1), 5, None, None),
            game(2, "a big", Some(1), 50, None, None),
            game(3, "Same size B", Some(2), 7, None, None),
            game(4, "same size a", Some(2), 7, None, None),
            game(5, "Linked", None, 3, None, None),
            // Its folder was removed: shown with the linked ones.
            game(6, "Orphan folder", Some(9), 4, None, None),
        ];
        let view = group_by_root(vec![root(1), root(2), root(3)], games);
        let ids = |list: &[InstalledGameView]| -> Vec<i64> {
            list.iter().map(|g| g.tile.game.id).collect()
        };
        assert_eq!(view.roots.len(), 3);
        assert_eq!(ids(&view.roots[0].games), vec![2, 1]);
        assert_eq!(ids(&view.roots[1].games), vec![4, 3]);
        assert!(
            view.roots[2].games.is_empty(),
            "an empty folder still shows"
        );
        assert_eq!(ids(&view.elsewhere), vec![6, 5]);
    }
}
