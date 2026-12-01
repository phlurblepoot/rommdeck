//! Placement on the grid and the edit operations (design 05 §5.2), as pure
//! functions over a list of tiles.
//!
//! Invariants of a valid layout ([`check`]):
//! - every tile has a size its content allows and lies inside the rows;
//! - in Page Mode no tile straddles a page boundary;
//! - no two tiles overlap, and each content appears once;
//! - the tiles are listed in column-major order of their anchors.
//!
//! Tiles keep the cells they are given; gaps are allowed. Every edit leaves
//! a valid layout:
//! - **Move** puts the tile at the target cell (clamped to the grid, and
//!   snapped off a page boundary in the direction of travel). Tiles it now
//!   covers move aside: each, in column-major order, takes the free spot
//!   nearest its old anchor, preferring the cells the moved tile left. So
//!   two tiles of the same size swap, and a row of tiles shifts by one.
//! - **Nudge** is a one-step move for the controller: the tile steps one
//!   cell in a direction, or, when that cell is part of a bigger tile, all
//!   the way past it (so a small tile can step over a big one).
//! - **Resize** keeps the anchor (moved up or left only when the new size
//!   would leave the grid or straddle a page); covered tiles move aside the
//!   same way.
//! - **Add** takes the free spot nearest a target cell, or the first free
//!   spot after the last tile; nothing moves.
//! - **Remove** leaves a gap.
//!
//! After an edit, empty leading columns are dropped (empty pages in Page
//! Mode), so a layout always starts at column 0.
//!
//! **Reflow** ([`reflow`]) packs the tiles again in column-major order: each
//! takes the first free spot at or after the previous tile's anchor, so the
//! reading order is kept. It runs when the rows or the scroll mode change,
//! and on load when a stored layout does not fit its grid.
//!
//! "Nearest" is the squared distance between anchors, ties going to the
//! lower column, then the lower row, so every result is deterministic.

use std::collections::HashSet;

use super::model::{Grid, MAX_TILE_SPAN, Tile, TileContent, TileSize};

/// An edit of the tiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOp {
    /// Move the tile with this key so its anchor is at the cell.
    Move {
        key: String,
        col: i64,
        row: i64,
    },
    /// Step the tile one cell (or past the tile there) in a direction.
    Nudge {
        key: String,
        dir: Direction,
    },
    Resize {
        key: String,
        size: TileSize,
    },
    /// Add a tile (default size when `None`) at the free spot nearest `near`,
    /// or after the last tile.
    Add {
        content: TileContent,
        size: Option<TileSize>,
        near: Option<(i64, i64)>,
    },
    Remove {
        key: String,
    },
}

/// A direction on the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error("there is no tile {0} on Home")]
    UnknownTile(String),
    #[error("{0} is already on Home")]
    AlreadyOnHome(String),
    #[error("{key} cannot be {size:?}")]
    SizeNotAllowed { key: String, size: TileSize },
    #[error("app shortcuts arrive with the home-screen mode")]
    Reserved,
}

/// Apply an edit. The result is a valid layout; an edit that changes nothing
/// returns the tiles unchanged.
pub fn apply(tiles: &[Tile], grid: Grid, op: &EditOp) -> Result<Vec<Tile>, EditError> {
    match op {
        EditOp::Move { key, col, row } => move_tile(tiles, grid, key, *col, *row),
        EditOp::Nudge { key, dir } => nudge(tiles, grid, key, *dir),
        EditOp::Resize { key, size } => resize(tiles, grid, key, *size),
        EditOp::Add {
            content,
            size,
            near,
        } => add(tiles, grid, content, *size, *near),
        EditOp::Remove { key } => remove(tiles, grid, key),
    }
}

/// Which cells are taken: a bitmask of rows per column.
#[derive(Debug, Clone, Default)]
pub(super) struct Cells {
    cols: Vec<u32>,
}

impl Cells {
    fn of<'a>(tiles: impl IntoIterator<Item = &'a Tile>) -> Self {
        let mut cells = Self::default();
        for t in tiles {
            cells.take(t.col, t.row, t.size);
        }
        cells
    }

    fn mask(row: u32, h: u32) -> u32 {
        ((1u32 << h) - 1) << row
    }

    fn col(&self, col: u32) -> u32 {
        self.cols.get(col as usize).copied().unwrap_or(0)
    }

    fn is_free(&self, col: u32, row: u32, size: TileSize) -> bool {
        let m = Self::mask(row, size.height());
        (col..col + size.width()).all(|c| self.col(c) & m == 0)
    }

    /// True when every cell of the rectangle is in this set.
    fn covers(&self, col: u32, row: u32, size: TileSize) -> bool {
        let m = Self::mask(row, size.height());
        (col..col + size.width()).all(|c| self.col(c) & m == m)
    }

    pub(super) fn take(&mut self, col: u32, row: u32, size: TileSize) {
        let m = Self::mask(row, size.height());
        for c in col..col + size.width() {
            let c = c as usize;
            if self.cols.len() <= c {
                self.cols.resize(c + 1, 0);
            }
            self.cols[c] |= m;
        }
    }

    /// The cells of `a` that are not in `b`.
    fn difference(a: &Tile, b: &Tile) -> Self {
        let mut out = Self::default();
        for c in a.col..a.end_col() {
            for r in a.row..a.end_row() {
                let in_b = (b.col..b.end_col()).contains(&c) && (b.row..b.end_row()).contains(&r);
                if !in_b {
                    out.take(c, r, TileSize::S1x1);
                }
            }
        }
        out
    }
}

/// True when a tile `w` wide at `col` crosses a page boundary.
pub fn straddles(grid: Grid, col: u32, w: u32) -> bool {
    grid.page_cols.is_some_and(|p| col / p != (col + w - 1) / p)
}

pub(super) fn fits(cells: &Cells, grid: Grid, col: u32, row: u32, size: TileSize) -> bool {
    row + size.height() <= grid.rows
        && !straddles(grid, col, size.width())
        && cells.is_free(col, row, size)
}

/// One past the last column any tile covers.
pub fn extent(tiles: &[Tile]) -> u32 {
    tiles.iter().map(Tile::end_col).max().unwrap_or(0)
}

/// Pages a layout fills in Page Mode (at least one).
pub fn pages(tiles: &[Tile], grid: Grid) -> u32 {
    match grid.page_cols {
        Some(p) => extent(tiles).div_ceil(p).max(1),
        None => 1,
    }
}

/// How far right a search for a free spot needs to look: past every tile,
/// plus a page (or the widest tile), where there is always room.
fn search_limit(tiles: &[Tile], grid: Grid) -> u32 {
    extent(tiles) + grid.page_cols.unwrap_or(0).max(MAX_TILE_SPAN)
}

/// The size a tile takes on a grid with too few rows for it: its first
/// allowed size that fits (all contents allow a one-row size).
pub fn fit_size(content: &TileContent, size: TileSize, rows: u32) -> TileSize {
    if size.height() <= rows {
        return size;
    }
    content
        .sizes()
        .iter()
        .copied()
        .find(|s| s.height() <= rows)
        .unwrap_or(TileSize::S1x1)
}

/// The first free spot at or after `from`, in column-major order.
pub(super) fn first_fit(cells: &Cells, grid: Grid, size: TileSize, from: (u32, u32)) -> (u32, u32) {
    debug_assert!(size.height() <= grid.rows);
    let (mut col, mut row) = from;
    loop {
        while row + size.height() <= grid.rows {
            if fits(cells, grid, col, row, size) {
                return (col, row);
            }
            row += 1;
        }
        col += 1;
        row = 0;
    }
}

/// The free spot nearest `target` within columns `0..=limit`, optionally
/// only spots whose cells all lie in `within`.
fn nearest_fit(
    cells: &Cells,
    grid: Grid,
    size: TileSize,
    target: (i64, i64),
    limit: u32,
    within: Option<&Cells>,
) -> Option<(u32, u32)> {
    let mut best: Option<(i64, u32, u32)> = None;
    for col in 0..=limit {
        for row in 0..=grid.rows.saturating_sub(size.height()) {
            if !fits(cells, grid, col, row, size) {
                continue;
            }
            if within.is_some_and(|w| !w.covers(col, row, size)) {
                continue;
            }
            let (dc, dr) = (i64::from(col) - target.0, i64::from(row) - target.1);
            let d = dc * dc + dr * dr;
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, col, row));
            }
        }
    }
    best.map(|(_, c, r)| (c, r))
}

fn sort(tiles: &mut [Tile]) {
    tiles.sort_by_key(Tile::anchor);
}

/// Drop empty leading columns, or empty pages in Page Mode.
fn compact(tiles: &mut [Tile], grid: Grid) {
    match grid.page_cols {
        None => {
            let first = tiles.iter().map(|t| t.col).min().unwrap_or(0);
            for t in tiles.iter_mut() {
                t.col -= first;
            }
        }
        Some(p) => {
            let mut used: Vec<u32> = tiles.iter().map(|t| t.col / p).collect();
            used.sort_unstable();
            used.dedup();
            for t in tiles.iter_mut() {
                let page = t.col / p;
                let rank = used.partition_point(|u| *u < page) as u32;
                t.col = t.col - page * p + rank * p;
            }
        }
    }
}

/// Compact and sort: the last step of every edit.
pub(super) fn finish(mut tiles: Vec<Tile>, grid: Grid) -> Vec<Tile> {
    compact(&mut tiles, grid);
    sort(&mut tiles);
    tiles
}

/// What is wrong with a layout, if anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    SizeNotAllowed(String),
    OutsideRows(String),
    StraddlesPage(String),
    Overlap(String, String),
    Duplicate(String),
    NotSorted,
}

/// Check the invariants (module docs).
pub fn check(tiles: &[Tile], grid: Grid) -> Result<(), Problem> {
    let mut keys = HashSet::new();
    for (i, t) in tiles.iter().enumerate() {
        let key = t.key();
        if !t.content.allows(t.size) {
            return Err(Problem::SizeNotAllowed(key));
        }
        if t.end_row() > grid.rows {
            return Err(Problem::OutsideRows(key));
        }
        if straddles(grid, t.col, t.size.width()) {
            return Err(Problem::StraddlesPage(key));
        }
        if let Some(o) = tiles[..i].iter().find(|o| o.overlaps(t)) {
            return Err(Problem::Overlap(o.key(), key));
        }
        if !keys.insert(key.clone()) {
            return Err(Problem::Duplicate(key));
        }
    }
    if !tiles.windows(2).all(|w| w[0].anchor() <= w[1].anchor()) {
        return Err(Problem::NotSorted);
    }
    Ok(())
}

/// Pack the tiles again in column-major order of their anchors: each takes
/// the first free spot at or after the previous one's anchor.
pub fn reflow(tiles: &[Tile], grid: Grid) -> Vec<Tile> {
    let mut order = tiles.to_vec();
    sort(&mut order);
    let mut cells = Cells::default();
    let mut cursor = (0, 0);
    let mut out = Vec::with_capacity(order.len());
    for t in order {
        let size = fit_size(&t.content, t.size, grid.rows);
        let (col, row) = first_fit(&cells, grid, size, cursor);
        cells.take(col, row, size);
        cursor = (col, row);
        out.push(Tile {
            col,
            row,
            size,
            ..t
        });
    }
    out
}

/// Make a stored layout valid for `grid`: duplicates go (the first stays),
/// sizes the content does not allow become its default, and a layout that
/// still breaks an invariant is reflowed. Returns whether anything changed.
pub fn normalize(tiles: &[Tile], grid: Grid) -> (Vec<Tile>, bool) {
    let mut seen = HashSet::new();
    let mut out: Vec<Tile> = tiles
        .iter()
        .filter(|t| seen.insert(t.key()))
        .cloned()
        .map(|mut t| {
            if !t.content.allows(t.size) {
                t.size = t.content.default_size();
            }
            t
        })
        .collect();
    if check(&out, grid).is_err() {
        sort(&mut out);
        if check(&out, grid).is_err() {
            out = reflow(&out, grid);
        }
    }
    let out = finish(out, grid);
    let changed = out != tiles;
    (out, changed)
}

fn index_of(tiles: &[Tile], key: &str) -> Result<usize, EditError> {
    tiles
        .iter()
        .position(|t| t.key() == key)
        .ok_or_else(|| EditError::UnknownTile(key.to_owned()))
}

/// Put `placed` down among `others`; tiles it covers move aside, preferring
/// the cells in `vacated`.
fn place(others: Vec<Tile>, placed: Tile, vacated: &Cells, grid: Grid) -> Vec<Tile> {
    let limit = search_limit(&others, grid).max(placed.end_col() + MAX_TILE_SPAN);
    let (mut displaced, mut out): (Vec<Tile>, Vec<Tile>) =
        others.into_iter().partition(|t| t.overlaps(&placed));
    sort(&mut displaced);
    let mut cells = Cells::of(out.iter().chain([&placed]));
    out.push(placed);
    for d in displaced {
        let target = (i64::from(d.col), i64::from(d.row));
        let (col, row) = nearest_fit(&cells, grid, d.size, target, limit, Some(vacated))
            .or_else(|| nearest_fit(&cells, grid, d.size, target, limit, None))
            .expect("there is always room past the last tile");
        cells.take(col, row, d.size);
        out.push(Tile { col, row, ..d });
    }
    finish(out, grid)
}

fn move_tile(
    tiles: &[Tile],
    grid: Grid,
    key: &str,
    col: i64,
    row: i64,
) -> Result<Vec<Tile>, EditError> {
    let i = index_of(tiles, key)?;
    let tile = tiles[i].clone();
    let mut others = tiles.to_vec();
    others.remove(i);
    let (w, h) = (tile.size.width(), tile.size.height());

    // No further right than just past the other tiles (a new page in Page
    // Mode), so a move never opens a run of empty columns.
    let ext = extent(&others);
    let max_col = match grid.page_cols {
        Some(p) => ext.div_ceil(p) * p,
        None => ext,
    };
    let row = row.clamp(0, i64::from(grid.rows - h)) as u32;
    let mut col = col.clamp(0, i64::from(max_col)) as u32;
    if let Some(p) = grid.page_cols
        && straddles(grid, col, w)
    {
        let next_page = (col / p + 1) * p;
        col = if col > tile.col {
            next_page
        } else {
            next_page - w
        };
    }
    if (col, row) == tile.anchor() {
        return Ok(tiles.to_vec());
    }
    let moved = Tile {
        col,
        row,
        ..tile.clone()
    };
    let vacated = Cells::difference(&tile, &moved);
    Ok(place(others, moved, &vacated, grid))
}

fn nudge(tiles: &[Tile], grid: Grid, key: &str, dir: Direction) -> Result<Vec<Tile>, EditError> {
    let t = &tiles[index_of(tiles, key)?];
    let (col, row) = (i64::from(t.col), i64::from(t.row));
    let (w, h) = (i64::from(t.size.width()), i64::from(t.size.height()));
    let (dc, dr) = match dir {
        Direction::Left => (-1, 0),
        Direction::Right => (1, 0),
        Direction::Up => (0, -1),
        Direction::Down => (0, 1),
    };
    let (sc, sr) = (col + dc, row + dr);
    if sc < 0 || sr < 0 || sr + h > i64::from(grid.rows) {
        return Ok(tiles.to_vec());
    }
    // The tiles the step would land on.
    let shifted = Tile {
        col: sc as u32,
        row: sr as u32,
        ..t.clone()
    };
    let hit: Vec<&Tile> = tiles
        .iter()
        .filter(|o| o.key() != t.key() && o.overlaps(&shifted))
        .collect();
    let (col, row) = match dir {
        Direction::Right => (
            hit.iter()
                .map(|o| i64::from(o.end_col()) - w)
                .max()
                .unwrap_or(sc),
            row,
        ),
        Direction::Left => (
            hit.iter().map(|o| i64::from(o.col)).min().unwrap_or(sc),
            row,
        ),
        Direction::Down => (
            col,
            hit.iter()
                .map(|o| i64::from(o.end_row()) - h)
                .max()
                .unwrap_or(sr),
        ),
        Direction::Up => (
            col,
            hit.iter().map(|o| i64::from(o.row)).min().unwrap_or(sr),
        ),
    };
    move_tile(tiles, grid, key, col, row)
}

fn resize(tiles: &[Tile], grid: Grid, key: &str, size: TileSize) -> Result<Vec<Tile>, EditError> {
    let i = index_of(tiles, key)?;
    let tile = tiles[i].clone();
    if !tile.content.allows(size) || size.height() > grid.rows {
        return Err(EditError::SizeNotAllowed {
            key: key.to_owned(),
            size,
        });
    }
    if size == tile.size {
        return Ok(tiles.to_vec());
    }
    let row = tile.row.min(grid.rows - size.height());
    let mut col = tile.col;
    if let Some(p) = grid.page_cols
        && straddles(grid, col, size.width())
    {
        col = (col / p + 1) * p - size.width();
    }
    let resized = Tile {
        col,
        row,
        size,
        ..tile.clone()
    };
    let vacated = Cells::difference(&tile, &resized);
    let mut others = tiles.to_vec();
    others.remove(i);
    Ok(place(others, resized, &vacated, grid))
}

fn add(
    tiles: &[Tile],
    grid: Grid,
    content: &TileContent,
    size: Option<TileSize>,
    near: Option<(i64, i64)>,
) -> Result<Vec<Tile>, EditError> {
    if matches!(content, TileContent::AppShortcut { .. }) {
        return Err(EditError::Reserved);
    }
    let key = content.key();
    if tiles.iter().any(|t| t.key() == key) {
        return Err(EditError::AlreadyOnHome(key));
    }
    let size = size.unwrap_or_else(|| content.default_size());
    if !content.allows(size) {
        return Err(EditError::SizeNotAllowed { key, size });
    }
    let size = fit_size(content, size, grid.rows);
    let cells = Cells::of(tiles);
    let (col, row) = match near {
        Some(target) => nearest_fit(&cells, grid, size, target, search_limit(tiles, grid), None)
            .expect("there is always room past the last tile"),
        None => first_fit(
            &cells,
            grid,
            size,
            tiles.last().map(Tile::anchor).unwrap_or((0, 0)),
        ),
    };
    let mut out = tiles.to_vec();
    out.push(Tile::new(content.clone(), col, row, size));
    Ok(finish(out, grid))
}

fn remove(tiles: &[Tile], grid: Grid, key: &str) -> Result<Vec<Tile>, EditError> {
    let i = index_of(tiles, key)?;
    let mut out = tiles.to_vec();
    out.remove(i);
    Ok(finish(out, grid))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::home::model::{SmartFolder, WidgetKind};
    use TileSize::*;

    fn letter_id(letter: char) -> i64 {
        i64::from(letter as u8 - b'a' + 1)
    }

    /// Test tiles are games named by a letter: `a` is game 1, `b` game 2.
    pub fn game(letter: char) -> TileContent {
        TileContent::Game {
            game_id: letter_id(letter),
        }
    }

    pub fn key(letter: char) -> String {
        game(letter).key()
    }

    /// A layout drawn as rows separated by `|`: each letter is a game tile
    /// covering the cells it is written in, `.` an empty cell.
    pub fn parse(drawing: &str) -> Vec<Tile> {
        let rows: Vec<Vec<char>> = drawing.split('|').map(|r| r.chars().collect()).collect();
        let mut seen: Vec<char> = Vec::new();
        let mut tiles = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            for (c, ch) in row.iter().enumerate() {
                if *ch == '.' || seen.contains(ch) {
                    continue;
                }
                seen.push(*ch);
                let w = row[c..].iter().take_while(|x| *x == ch).count();
                let h = rows[r..]
                    .iter()
                    .take_while(|row| row.get(c) == Some(ch))
                    .count();
                let size = match (w, h) {
                    (1, 1) => S1x1,
                    (2, 1) => S2x1,
                    (2, 2) => S2x2,
                    other => panic!("no tile size {other:?} for {ch}"),
                };
                tiles.push(Tile::new(game(*ch), c as u32, r as u32, size));
            }
        }
        sort(&mut tiles);
        tiles
    }

    /// The inverse of [`parse`]: `rows` high and as wide as the tiles.
    /// Tiles that are not games are drawn as `#`.
    pub fn draw(tiles: &[Tile], rows: u32) -> String {
        draw_with(tiles, rows, |c| match c {
            TileContent::Game { game_id } => (b'a' + (*game_id - 1) as u8) as char,
            _ => '#',
        })
    }

    /// Draws each tile with the character `symbol` gives its content.
    pub fn draw_with(tiles: &[Tile], rows: u32, symbol: impl Fn(&TileContent) -> char) -> String {
        let width = extent(tiles) as usize;
        let mut out = vec![vec!['.'; width]; rows as usize];
        for t in tiles {
            let ch = symbol(&t.content);
            for c in t.col..t.end_col() {
                for r in t.row..t.end_row() {
                    out[r as usize][c as usize] = ch;
                }
            }
        }
        out.into_iter()
            .map(|r| r.into_iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("|")
    }

    fn mv(letter: char, col: i64, row: i64) -> EditOp {
        EditOp::Move {
            key: key(letter),
            col,
            row,
        }
    }

    fn nudge(letter: char, dir: Direction) -> EditOp {
        EditOp::Nudge {
            key: key(letter),
            dir,
        }
    }

    fn rs(letter: char, size: TileSize) -> EditOp {
        EditOp::Resize {
            key: key(letter),
            size,
        }
    }

    fn rm(letter: char) -> EditOp {
        EditOp::Remove { key: key(letter) }
    }

    fn add(letter: char, size: Option<TileSize>, near: Option<(i64, i64)>) -> EditOp {
        EditOp::Add {
            content: game(letter),
            size,
            near,
        }
    }

    /// Two rows, continuous.
    const C2: Grid = Grid {
        rows: 2,
        page_cols: None,
    };
    /// Three rows, continuous.
    const C3: Grid = Grid {
        rows: 3,
        page_cols: None,
    };
    /// Two rows, pages of three columns.
    const P3: Grid = Grid {
        rows: 2,
        page_cols: Some(3),
    };
    /// Three rows, pages of four columns.
    const P4: Grid = Grid {
        rows: 3,
        page_cols: Some(4),
    };
    /// Two rows, pages of two columns.
    const P2: Grid = Grid {
        rows: 2,
        page_cols: Some(2),
    };

    /// Runs `(name, grid, before, op, after)` cases; every result must be
    /// a valid layout.
    fn run(cases: &[(&str, Grid, &str, EditOp, &str)]) {
        for (name, grid, before, op, after) in cases {
            let tiles = parse(before);
            assert_eq!(check(&tiles, *grid), Ok(()), "{name}: bad starting layout");
            let out = apply(&tiles, *grid, op).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                check(&out, *grid),
                Ok(()),
                "{name}: {}",
                draw(&out, grid.rows)
            );
            assert_eq!(draw(&out, grid.rows), *after, "{name}");
        }
    }

    #[test]
    fn move_puts_the_tile_down_and_neighbours_move_aside() {
        run(&[
            (
                "right onto an equal tile swaps",
                C2,
                "ab|cd",
                mv('a', 1, 0),
                "ba|cd",
            ),
            (
                "down onto an equal tile swaps",
                C2,
                "ab|cd",
                mv('a', 0, 1),
                "cb|ad",
            ),
            (
                "left onto an equal tile swaps",
                C2,
                "ab|cd",
                mv('d', 0, 1),
                "ab|dc",
            ),
            (
                "into an empty cell leaves a gap",
                C3,
                "ab|c.|d.",
                mv('a', 1, 1),
                ".b|ca|d.",
            ),
            (
                "to its own cell changes nothing",
                C2,
                "ab|cd",
                mv('a', 0, 0),
                "ab|cd",
            ),
            // The column a 2x2 now covers moves into the column it left.
            (
                "a big tile pushes a column aside",
                C2,
                "aab|aac",
                mv('a', 1, 0),
                "baa|caa",
            ),
            (
                "a big tile moving down",
                C3,
                "aa|aa|bc",
                mv('a', 0, 1),
                "bc|aa|aa",
            ),
            // A big tile that cannot fit the cells left goes to the nearest
            // spot that fits it.
            // A small tile dropped on a big tile's far half swaps with it; on
            // its near half, the big one would only shift right by one, so
            // nothing changes (a nudge steps past it instead).
            (
                "onto a big tile's far half",
                C2,
                "abb|.bb",
                mv('a', 2, 0),
                "bba|bb.",
            ),
            (
                "onto a big tile's near half",
                C2,
                "abb|.bb",
                mv('a', 1, 0),
                "abb|.bb",
            ),
        ]);
    }

    #[test]
    fn move_targets_are_clamped() {
        run(&[
            ("below the last row", C2, "ab|c.", mv('c', 0, 9), "ab|c."),
            ("left of column 0", C2, "ab|cd", mv('d', -5, 1), "ab|dc"),
            ("above row 0", C3, "a|b|c", mv('c', 0, -3), "c|b|a"),
            // No further right than just past the other tiles.
            (
                "far right stops past the last tile",
                C2,
                "ab|c.",
                mv('a', 40, 0),
                ".ba|c..",
            ),
            (
                "the last tile goes one past the others",
                C2,
                "ab|cd",
                mv('d', 5, 1),
                "ab.|c.d",
            ),
            // Moving the only tile of column 0 away drops the empty column.
            (
                "an emptied first column is dropped",
                C2,
                "ab|.c",
                mv('a', 2, 0),
                "ba|c.",
            ),
        ]);
    }

    #[test]
    fn nudges_step_one_cell_or_past_a_bigger_tile() {
        use Direction::*;
        run(&[
            (
                "right onto an equal tile swaps",
                C2,
                "ab|cd",
                nudge('a', Right),
                "ba|cd",
            ),
            (
                "down into an empty cell",
                C3,
                "ab|..|..",
                nudge('a', Down),
                ".b|a.|..",
            ),
            (
                "left at column 0 stays",
                C2,
                "ab|cd",
                nudge('a', Left),
                "ab|cd",
            ),
            (
                "down at the last row stays",
                C2,
                "ab|cd",
                nudge('c', Down),
                "ab|cd",
            ),
            // One step right lands on b's left half: a goes past b instead.
            (
                "right past a big tile",
                C2,
                "abb|.bb",
                nudge('a', Right),
                "bba|bb.",
            ),
            (
                "left past a big tile",
                C2,
                "bba|bb.",
                nudge('a', Left),
                "abb|.bb",
            ),
            (
                "up past a big tile",
                C3,
                "aa|aa|b.",
                nudge('b', Up),
                "b.|aa|aa",
            ),
            (
                "a big tile right onto a big tile swaps",
                C2,
                "aabb|aabb",
                nudge('a', Right),
                "bbaa|bbaa",
            ),
            (
                "a big tile right onto small ones",
                C2,
                "aab|aac",
                nudge('a', Right),
                "baa|caa",
            ),
        ]);
    }

    #[test]
    fn page_mode_keeps_tiles_inside_pages() {
        use Direction::*;
        run(&[
            (
                "a move within a page",
                P3,
                "abc|def",
                mv('a', 2, 0),
                "cba|def",
            ),
            (
                "a wide tile within its page",
                P3,
                "aab|cde",
                mv('a', 1, 0),
                "baa|cde",
            ),
            // Covering columns 2-3 would straddle: moving right, it snaps to
            // the next page (which it opens).
            (
                "snaps to the next page moving right",
                P3,
                "aab|cde",
                mv('a', 2, 0),
                "..baa|cde..",
            ),
            // Moving left onto the boundary snaps to the end of the page.
            (
                "snaps to the end of the page moving left",
                P3,
                "abcdd|ef...",
                mv('d', 2, 0),
                "addbc|ef...",
            ),
            (
                "a nudge opens the next page",
                P3,
                "abc|def",
                nudge('c', Right),
                "ab.c|def.",
            ),
            (
                "a wide nudge skips to the next page",
                P3,
                "abb|c..",
                nudge('b', Right),
                "a..bb|c....",
            ),
            // A resize that would straddle grows leftwards inside its page;
            // the tile it covers goes to the next page.
            (
                "a resize stays inside its page",
                P4,
                "abcd|efgh|ijkl",
                rs('d', S2x1),
                "abddc|efgh.|ijkl.",
            ),
            // Removing the only tile of a page drops the page.
            (
                "an emptied page is dropped",
                P2,
                "ab.e|cd..",
                rm('e'),
                "ab|cd",
            ),
        ]);
    }

    #[test]
    fn removing_pages_and_columns() {
        // Page 1 (columns 2-3) of P2 is empty in the starting layout; any
        // edit drops it.
        let tiles = parse("ab..e|cd...");
        let out = apply(&tiles, P2, &rm('a')).unwrap();
        assert_eq!(draw(&out, 2), ".be|cd.");
        let out = apply(&out, P2, &rm('e')).unwrap();
        assert_eq!(draw(&out, 2), ".b|cd");
        run(&[
            ("a gap stays", C2, "ab|cd", rm('b'), "a.|cd"),
            ("an empty first column goes", C2, "ab|.d", rm('a'), "b|d"),
        ]);
        assert_eq!(
            apply(&parse("ab"), C2, &rm('z')),
            Err(EditError::UnknownTile(key('z')))
        );
    }

    #[test]
    fn resizes() {
        run(&[
            // Growing over neighbours: each goes to the nearest free spot.
            (
                "grow over three tiles",
                C2,
                "ab|cd",
                rs('a', S2x2),
                "aab.|aacd",
            ),
            // Too tall for its row: the anchor moves up.
            (
                "grow upwards at the last row",
                C2,
                "a.|bc",
                rs('b', S2x2),
                "bba|bbc",
            ),
            (
                "shrinking leaves a gap",
                C2,
                "aab|aac",
                rs('a', S1x1),
                "a.b|..c",
            ),
            (
                "the same size changes nothing",
                C2,
                "aab|aac",
                rs('a', S2x2),
                "aab|aac",
            ),
        ]);
        let folder = Tile::new(
            TileContent::SmartFolder {
                folder: SmartFolder::Favorites,
            },
            0,
            0,
            S1x1,
        );
        let err = apply(
            std::slice::from_ref(&folder),
            C2,
            &EditOp::Resize {
                key: folder.key(),
                size: S2x2,
            },
        );
        assert!(
            matches!(err, Err(EditError::SizeNotAllowed { .. })),
            "{err:?}"
        );
        // A size taller than the grid is refused too.
        let err = apply(&parse("a"), Grid::continuous(1), &rs('a', S2x2));
        assert!(
            matches!(err, Err(EditError::SizeNotAllowed { .. })),
            "{err:?}"
        );
    }

    #[test]
    fn adds_find_a_free_spot() {
        run(&[
            (
                "after the last tile",
                C2,
                "ab|c.",
                add('e', None, None),
                "ab|ce",
            ),
            (
                "after the last tile, a new column",
                C2,
                "ab|cd",
                add('e', None, None),
                "abe|cd.",
            ),
            (
                "nearest a taken cell",
                C2,
                "ab|cd",
                add('e', None, Some((0, 0))),
                "abe|cd.",
            ),
            (
                "into a hole near the target",
                C2,
                "a..b|c..d",
                add('e', Some(S2x2), Some((0, 0))),
                "aeeb|ceed",
            ),
            (
                "a free target cell",
                C3,
                "a.|..|b.",
                add('e', None, Some((1, 1))),
                "a.|.e|b.",
            ),
            (
                "not across a page",
                P3,
                "a..|b..",
                add('e', Some(S2x2), Some((2, 0))),
                "aee|bee",
            ),
            (
                "after the last tile, on the next page",
                P3,
                "abc|def",
                add('g', Some(S2x1), None),
                "abcgg|def..",
            ),
        ]);
        let tiles = parse("ab");
        assert_eq!(
            apply(&tiles, C2, &add('a', None, None)),
            Err(EditError::AlreadyOnHome(key('a')))
        );
        let app = EditOp::Add {
            content: TileContent::AppShortcut {
                package: "org.example.app".into(),
            },
            size: None,
            near: None,
        };
        assert_eq!(apply(&tiles, C2, &app), Err(EditError::Reserved));
        let big_folder = EditOp::Add {
            content: TileContent::SmartFolder {
                folder: SmartFolder::Installed,
            },
            size: Some(S2x1),
            near: None,
        };
        assert!(matches!(
            apply(&tiles, C2, &big_folder),
            Err(EditError::SizeNotAllowed { .. })
        ));
        // A widget's default size is its first.
        let widget = EditOp::Add {
            content: TileContent::Widget {
                widget: WidgetKind::ContinuePlaying,
            },
            size: None,
            near: Some((0, 0)),
        };
        let out = apply(&tiles, C2, &widget).unwrap();
        assert_eq!(draw(&out, 2), "ab##|..##");
    }

    #[test]
    fn reflow_keeps_column_major_order() {
        // (name, from, to, before, after)
        let cases = [
            ("two rows to three", C2, C3, "aabd|aace", "aad|aae|bc."),
            ("three rows back to two", C3, C2, "aad|aae|bc.", "aabd|aace"),
            ("gaps close up", C3, C3, "a.c|...|.b.", "a|b|c"),
            ("into pages", C2, P3, "abcc|deff", "ab.cc|de.ff"),
            ("out of pages", P3, C2, "ab.cc|de.ff", "abcc|deff"),
            ("a 2x2 fits under a 1x1", C3, C3, "a..|bb.|bb.", "a.|bb|bb"),
            (
                "a 2x2 after a full column",
                C2,
                C3,
                "acdd|b.dd",
                "add|bdd|c..",
            ),
        ];
        for (name, from, to, before, after) in cases {
            let tiles = parse(before);
            assert_eq!(check(&tiles, from), Ok(()), "{name}: bad starting layout");
            let out = reflow(&tiles, to);
            assert_eq!(check(&out, to), Ok(()), "{name}");
            assert_eq!(draw(&out, to.rows), after, "{name}");
        }
        // A tile too tall for the grid takes a size that fits.
        let cp = TileContent::Widget {
            widget: WidgetKind::ContinuePlaying,
        };
        assert_eq!(fit_size(&cp, S2x2, 1), S2x1);
        assert_eq!(fit_size(&game('a'), S2x2, 1), S1x1);
        assert_eq!(fit_size(&game('a'), S2x2, 2), S2x2);
    }

    #[test]
    fn normalize_repairs_stored_layouts() {
        let a = |col, row, size| Tile::new(game('a'), col, row, size);
        let b = |col, row, size| Tile::new(game('b'), col, row, size);
        // (name, grid, tiles, expected drawing, changed)
        let cases = [
            (
                "a valid layout stays",
                C2,
                vec![a(0, 0, S1x1), b(1, 1, S1x1)],
                "a.|.b",
                false,
            ),
            (
                "overlaps are reflowed",
                C2,
                vec![a(0, 0, S1x1), b(0, 0, S1x1)],
                "a|b",
                true,
            ),
            (
                "duplicates go",
                C2,
                vec![a(0, 0, S1x1), a(1, 0, S1x1)],
                "a|.",
                true,
            ),
            (
                "outside the rows is reflowed",
                C2,
                vec![a(0, 0, S1x1), b(0, 2, S1x1)],
                "a|b",
                true,
            ),
            (
                "unsorted is sorted, not moved",
                C2,
                vec![b(1, 0, S1x1), a(0, 1, S1x1)],
                ".b|a.",
                true,
            ),
            (
                "leading empty columns go",
                C2,
                vec![a(3, 0, S1x1)],
                "a|.",
                true,
            ),
            (
                "straddling a page is reflowed",
                P2,
                vec![a(1, 0, S2x1)],
                "aa|..",
                true,
            ),
        ];
        for (name, grid, tiles, drawing, changed) in cases {
            let (out, did) = normalize(&tiles, grid);
            assert_eq!(check(&out, grid), Ok(()), "{name}");
            assert_eq!(draw(&out, grid.rows), drawing, "{name}");
            assert_eq!(did, changed, "{name}");
        }
        // A size the content does not allow becomes its default.
        let folder = Tile::new(
            TileContent::SmartFolder {
                folder: SmartFolder::Favorites,
            },
            0,
            0,
            S2x2,
        );
        let (out, changed) = normalize(&[folder], C2);
        assert!(changed);
        assert_eq!(out[0].size, S1x1);
    }

    #[test]
    fn page_counts() {
        assert_eq!(pages(&[], P3), 1);
        assert_eq!(pages(&parse("abc|def"), P3), 1);
        assert_eq!(pages(&parse("abcd|efg."), P3), 2);
        assert_eq!(pages(&parse("abcd|efg."), C2), 1);
        assert_eq!(extent(&parse("abcd|efg.")), 4);
    }
}
