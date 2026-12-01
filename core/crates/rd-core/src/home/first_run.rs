//! The first-run layout (design 05 §5.2): what Home starts with, built from
//! the library mirror. Choosing the tiles ([`contents`]) and placing them
//! ([`arrange`]) are pure; `super::service` reads the facts from the mirror.
//!
//! The shape: platform folders run along the bottom row; everything else is
//! packed column-major into the rows above, in this order:
//! 1. a 2×2 Continue playing widget;
//! 2. recently played games (the ones after the game Continue playing
//!    shows);
//! 3. the Favorites and Recently added smart folders;
//! 4. a Recently played widget and a Downloads widget.
//!
//! A tile taller than the rows above the platforms (the 2×2 widget on a
//! two-row grid) uses the full height. Without platforms, every row is used.

use rd_library::natural_cmp;

use super::grid::{Cells, finish, first_fit, fit_size, fits};
use super::model::{Grid, SmartFolder, Tile, TileContent, TileSize, WidgetKind};

/// The largest platforms that get a folder.
pub const PLATFORMS: usize = 8;
/// Recently played games that get a tile.
pub const GAMES: usize = 6;

/// A platform, for choosing the largest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformFacts {
    pub id: i64,
    pub name: String,
    pub game_count: u32,
}

/// What the first-run layout is built from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FirstRunInput {
    /// Recently played games, newest first.
    pub recently_played: Vec<i64>,
    pub platforms: Vec<PlatformFacts>,
}

fn widget(widget: WidgetKind) -> (TileContent, TileSize) {
    (TileContent::Widget { widget }, widget.sizes()[0])
}

fn smart(folder: SmartFolder) -> (TileContent, TileSize) {
    (TileContent::SmartFolder { folder }, TileSize::S1x1)
}

/// The first-run tiles and their sizes, in order.
pub fn contents(input: &FirstRunInput) -> Vec<(TileContent, TileSize)> {
    let mut out = vec![widget(WidgetKind::ContinuePlaying)];
    let mut seen = Vec::new();
    for id in input.recently_played.iter().skip(1) {
        if seen.len() == GAMES {
            break;
        }
        if !seen.contains(id) {
            seen.push(*id);
            out.push((TileContent::Game { game_id: *id }, TileSize::S1x1));
        }
    }
    out.push(smart(SmartFolder::Favorites));
    out.push(smart(SmartFolder::RecentlyAdded));
    out.push(widget(WidgetKind::RecentlyPlayed));
    out.push(widget(WidgetKind::Downloads));
    let mut platforms: Vec<&PlatformFacts> = input.platforms.iter().collect();
    platforms.sort_by(|a, b| {
        b.game_count
            .cmp(&a.game_count)
            .then_with(|| natural_cmp(&a.name, &b.name))
            .then(a.id.cmp(&b.id))
    });
    out.extend(
        platforms
            .into_iter()
            .take(PLATFORMS)
            .map(|p| (TileContent::Platform { platform_id: p.id }, TileSize::S1x1)),
    );
    out
}

/// Place first-run tiles on `grid` (module docs). Platforms keep their order
/// along the bottom row; the others keep theirs above.
pub fn arrange(items: &[(TileContent, TileSize)], grid: Grid) -> Vec<Tile> {
    let has_platforms = items.iter().any(|(c, _)| c.is_platform());
    let band = if has_platforms && grid.rows > 1 {
        Grid {
            rows: grid.rows - 1,
            ..grid
        }
    } else {
        grid
    };
    let mut cells = Cells::default();
    let mut out = Vec::with_capacity(items.len());
    let mut cursor = (0, 0);
    for (content, size) in items.iter().filter(|(c, _)| !c.is_platform()) {
        let size = fit_size(content, *size, grid.rows);
        let g = if size.height() <= band.rows {
            band
        } else {
            grid
        };
        let (col, row) = first_fit(&cells, g, size, cursor);
        cells.take(col, row, size);
        cursor = (col, row);
        out.push(Tile::new(content.clone(), col, row, size));
    }
    let last = grid.rows - 1;
    let mut col = 0;
    for (content, _) in items.iter().filter(|(c, _)| c.is_platform()) {
        while !fits(&cells, grid, col, last, TileSize::S1x1) {
            col += 1;
        }
        cells.take(col, last, TileSize::S1x1);
        out.push(Tile::new(content.clone(), col, last, TileSize::S1x1));
        col += 1;
    }
    finish(out, grid)
}

/// Arrange an unedited first-run layout again for a new grid, keeping the
/// order of its tiles.
pub fn rearrange(tiles: &[Tile], grid: Grid) -> Vec<Tile> {
    let mut order: Vec<&Tile> = tiles.iter().collect();
    order.sort_by_key(|t| t.anchor());
    let items: Vec<(TileContent, TileSize)> = order
        .into_iter()
        .map(|t| (t.content.clone(), t.size))
        .collect();
    arrange(&items, grid)
}

/// The first-run layout for `grid`.
pub fn first_run(input: &FirstRunInput, grid: Grid) -> Vec<Tile> {
    arrange(&contents(input), grid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::grid::check;
    use crate::home::grid::tests::draw_with;

    /// `C` Continue playing, `R` Recently played, `D` Downloads, `F`
    /// Favorites, `N` Recently added, games by letter (game 1 is `a`),
    /// platforms by digit.
    fn symbol(c: &TileContent) -> char {
        match c {
            TileContent::Widget { widget } => match widget {
                WidgetKind::ContinuePlaying => 'C',
                WidgetKind::RecentlyPlayed => 'R',
                WidgetKind::Downloads => 'D',
                _ => 'W',
            },
            TileContent::SmartFolder { folder } => match folder {
                SmartFolder::Favorites => 'F',
                SmartFolder::RecentlyAdded => 'N',
                _ => 'S',
            },
            TileContent::Game { game_id } => (b'a' + (*game_id - 1) as u8) as char,
            TileContent::Platform { platform_id } => (b'0' + *platform_id as u8) as char,
            _ => '?',
        }
    }

    /// Nine platforms; the largest eight, by size then name, are
    /// 2, 3, 5, 7, 1, 8, 9, 4 (6 is left out).
    fn library(played: i64) -> FirstRunInput {
        let counts = [50, 80, 80, 10, 70, 5, 60, 40, 30];
        FirstRunInput {
            recently_played: (1..=played).collect(),
            platforms: counts
                .iter()
                .enumerate()
                .map(|(i, n)| PlatformFacts {
                    id: i as i64 + 1,
                    name: format!("Platform {}", i + 1),
                    game_count: *n,
                })
                .collect(),
        }
    }

    #[test]
    fn first_run_layouts() {
        // (name, input, grid, drawing)
        let cases = [
            (
                "three rows (the handheld default)",
                library(7),
                Grid::continuous(3),
                "CCbdfFRR|CCcegNDD|23571894",
            ),
            (
                "two rows: the 2x2 uses both, platforms follow it",
                library(7),
                Grid::continuous(2),
                "CCbcdefgFNRRDD|CC23571894....",
            ),
            (
                "four rows",
                library(7),
                Grid::continuous(4),
                "CCdgRR..|CCeFDD..|bcfN....|23571894",
            ),
            (
                "fewer games: the widgets fit one column earlier",
                library(5),
                Grid::continuous(3),
                "CCbdFRR.|CCceNDD.|23571894",
            ),
            (
                "Page Mode: a 2x1 widget does not straddle a page",
                library(5),
                Grid::paged(3, 6),
                "CCbdF.RR|CCceN.DD|23571894",
            ),
            (
                "an empty library uses every row",
                FirstRunInput::default(),
                Grid::continuous(3),
                "CCRR|CCDD|FN..",
            ),
            (
                "one game played: Continue playing shows it, no game tiles",
                FirstRunInput {
                    recently_played: vec![1],
                    platforms: vec![],
                },
                Grid::continuous(3),
                "CCRR|CCDD|FN..",
            ),
        ];
        for (name, input, grid, drawing) in cases {
            let tiles = first_run(&input, grid);
            assert_eq!(check(&tiles, grid), Ok(()), "{name}");
            assert_eq!(draw_with(&tiles, grid.rows, symbol), drawing, "{name}");
            // Deterministic.
            assert_eq!(first_run(&input, grid), tiles, "{name}");
        }
    }

    #[test]
    fn rearranging_keeps_the_first_run_shape() {
        let input = library(7);
        for (from, to) in [
            (Grid::continuous(3), Grid::continuous(2)),
            (Grid::continuous(2), Grid::continuous(4)),
            (Grid::continuous(3), Grid::paged(3, 6)),
            (Grid::paged(4, 8), Grid::continuous(6)),
        ] {
            let tiles = first_run(&input, from);
            assert_eq!(
                rearrange(&tiles, to),
                first_run(&input, to),
                "{from:?} -> {to:?}"
            );
        }
    }

    #[test]
    fn contents_pick_the_largest_platforms_and_skip_duplicates() {
        let mut input = library(3);
        input.recently_played = vec![1, 2, 2, 3];
        let items = contents(&input);
        let games: Vec<_> = items
            .iter()
            .filter_map(|(c, _)| match c {
                TileContent::Game { game_id } => Some(*game_id),
                _ => None,
            })
            .collect();
        assert_eq!(games, [2, 3]);
        let platforms: Vec<_> = items
            .iter()
            .filter_map(|(c, _)| match c {
                TileContent::Platform { platform_id } => Some(*platform_id),
                _ => None,
            })
            .collect();
        assert_eq!(platforms, [2, 3, 5, 7, 1, 8, 9, 4]);
        assert_eq!(
            items[0],
            (
                TileContent::Widget {
                    widget: WidgetKind::ContinuePlaying
                },
                TileSize::S2x2
            )
        );
    }
}
