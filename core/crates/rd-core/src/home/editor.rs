//! One size class's layout being viewed and edited, with its undo stack.
//! Pure: `super::service` loads and saves it.

use super::first_run;
use super::grid::{self, EditError, EditOp};
use super::model::{
    Grid, HomeLayout, LAYOUT_VERSION, ScrollMode, SizeClass, TileContent, TileSize, clamp_zoom,
};

/// Undo steps kept per size class.
pub const UNDO_DEPTH: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeEditor {
    class: SizeClass,
    layout: HomeLayout,
    /// Earlier layouts, oldest first. Kept in memory only.
    undo: Vec<HomeLayout>,
    /// The last undo step was made by the gesture now going on, so a
    /// `continues` edit joins it.
    in_gesture: bool,
}

impl HomeEditor {
    /// Takes a stored or new layout and makes it valid for its grid. Returns
    /// whether that changed it (so it should be saved).
    pub fn new(class: SizeClass, mut layout: HomeLayout) -> (Self, bool) {
        let mut changed = false;
        let zoom = clamp_zoom(layout.zoom);
        if zoom != layout.zoom || layout.version != LAYOUT_VERSION {
            layout.zoom = zoom;
            layout.version = LAYOUT_VERSION;
            changed = true;
        }
        let (tiles, repaired) = grid::normalize(&layout.tiles, layout.grid(class));
        layout.tiles = tiles;
        (
            Self {
                class,
                layout,
                undo: Vec::new(),
                in_gesture: false,
            },
            changed || repaired,
        )
    }

    /// A first-run layout from its tiles (see [`first_run::contents`]).
    pub fn first_run(class: SizeClass, items: &[(TileContent, TileSize)]) -> Self {
        let mut layout = HomeLayout::empty(class);
        layout.tiles = first_run::arrange(items, layout.grid(class));
        Self {
            class,
            layout,
            undo: Vec::new(),
            in_gesture: false,
        }
    }

    pub fn class(&self) -> SizeClass {
        self.class
    }

    pub fn layout(&self) -> &HomeLayout {
        &self.layout
    }

    pub fn grid(&self) -> Grid {
        self.layout.grid(self.class)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    fn push_undo(&mut self) {
        self.in_gesture = false;
        self.undo.push(self.layout.clone());
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
    }

    /// Apply an edit. `continues` says it belongs to the same gesture as the
    /// previous edit (the later steps of one drag, or of moving a grabbed
    /// tile): the gesture's changes make one undo step. Returns whether
    /// anything changed.
    pub fn apply(&mut self, op: &EditOp, continues: bool) -> Result<bool, EditError> {
        let tiles = match grid::apply(&self.layout.tiles, self.grid(), op) {
            Ok(t) => t,
            Err(e) => {
                self.in_gesture &= continues;
                return Err(e);
            }
        };
        if tiles == self.layout.tiles {
            self.in_gesture &= continues;
            return Ok(false);
        }
        if !(continues && self.in_gesture) {
            self.push_undo();
        }
        self.in_gesture = true;
        self.layout.tiles = tiles;
        self.layout.edited = true;
        Ok(true)
    }

    /// Place the tiles again after the grid changed: an unedited first-run
    /// layout keeps its shape, anything else is reflowed in order.
    fn relayout(&mut self) {
        let grid = self.grid();
        self.layout.tiles = if self.layout.edited {
            grid::reflow(&self.layout.tiles, grid)
        } else {
            first_run::rearrange(&self.layout.tiles, grid)
        };
    }

    /// Change the zoom (clamped to 1–5). Returns whether it changed.
    pub fn set_zoom(&mut self, zoom: u8) -> bool {
        let zoom = clamp_zoom(zoom);
        if zoom == self.layout.zoom {
            return false;
        }
        self.push_undo();
        self.layout.zoom = zoom;
        self.relayout();
        true
    }

    pub fn set_scroll(&mut self, scroll: ScrollMode) -> bool {
        if scroll == self.layout.scroll {
            return false;
        }
        self.push_undo();
        self.layout.scroll = scroll;
        self.relayout();
        true
    }

    /// Back to a first-run layout (built from today's library). The zoom
    /// and scroll mode stay. Undoable.
    pub fn reset(&mut self, items: &[(TileContent, TileSize)]) {
        self.push_undo();
        self.layout.tiles = first_run::arrange(items, self.grid());
        self.layout.edited = false;
    }

    /// Take the last change back. Returns false when there is none.
    pub fn undo(&mut self) -> bool {
        self.in_gesture = false;
        match self.undo.pop() {
            Some(previous) => {
                self.layout = previous;
                true
            }
            None => false,
        }
    }

    /// Drop the tiles `keep` refuses (games removed from RomM and the like),
    /// here and in the undo steps, so undo never brings one back. Returns
    /// whether the current layout changed.
    pub fn retain(&mut self, keep: impl Fn(&TileContent) -> bool) -> bool {
        let class = self.class;
        let prune = |layout: &mut HomeLayout| {
            let before = layout.tiles.len();
            layout.tiles.retain(|t| keep(&t.content));
            if layout.tiles.len() != before {
                let (tiles, _) = grid::normalize(&layout.tiles, layout.grid(class));
                layout.tiles = tiles;
                true
            } else {
                false
            }
        };
        for step in &mut self.undo {
            prune(step);
        }
        prune(&mut self.layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::grid::Direction;
    use crate::home::grid::tests::{draw, game, key, parse};
    use crate::home::model::{SmartFolder, WidgetKind};

    fn editor(drawing: &str, zoom: u8) -> HomeEditor {
        let mut layout = HomeLayout::empty(SizeClass::Handheld);
        layout.zoom = zoom;
        layout.tiles = parse(drawing);
        layout.edited = true;
        let (e, changed) = HomeEditor::new(SizeClass::Handheld, layout);
        assert!(!changed, "{drawing} is not a valid starting layout");
        e
    }

    fn shown(e: &HomeEditor) -> String {
        draw(&e.layout().tiles, e.grid().rows)
    }

    fn nudge(letter: char, dir: Direction) -> EditOp {
        EditOp::Nudge {
            key: key(letter),
            dir,
        }
    }

    #[test]
    fn edits_and_undo() {
        // Handheld zoom 5: two rows.
        let mut e = editor("ab|cd", 5);
        assert!(!e.can_undo());
        assert!(e.apply(&nudge('a', Direction::Right), false).unwrap());
        assert_eq!(shown(&e), "ba|cd");
        assert!(e.apply(&EditOp::Remove { key: key('d') }, false).unwrap());
        assert_eq!(shown(&e), "ba|c.");
        // A change that changes nothing is not an undo step.
        assert!(!e.apply(&nudge('c', Direction::Left), false).unwrap());
        assert!(e.undo());
        assert_eq!(shown(&e), "ba|cd");
        assert!(e.undo());
        assert_eq!(shown(&e), "ab|cd");
        assert!(!e.undo());
        // A failed edit changes nothing.
        assert_eq!(
            e.apply(&EditOp::Remove { key: key('z') }, false),
            Err(EditError::UnknownTile(key('z')))
        );
        assert!(!e.can_undo());
    }

    #[test]
    fn a_gesture_is_one_undo_step() {
        let mut e = editor("abcd|efgh", 5);
        assert!(e.apply(&nudge('a', Direction::Right), false).unwrap());
        assert!(e.apply(&nudge('a', Direction::Right), true).unwrap());
        assert!(e.apply(&nudge('a', Direction::Right), true).unwrap());
        assert_eq!(shown(&e), "bcda|efgh");
        assert!(e.undo());
        assert_eq!(shown(&e), "abcd|efgh");
        assert!(!e.can_undo());
        // `continues` with nothing to join starts a step.
        assert!(e.apply(&nudge('h', Direction::Left), true).unwrap());
        assert!(e.undo());
        assert_eq!(shown(&e), "abcd|efgh");

        // A gesture whose first step changes nothing never joins an earlier,
        // unrelated step.
        assert!(e.apply(&EditOp::Remove { key: key('h') }, false).unwrap());
        assert_eq!(shown(&e), "abcd|efg.");
        assert!(!e.apply(&nudge('a', Direction::Left), false).unwrap());
        assert!(e.apply(&nudge('a', Direction::Right), true).unwrap());
        assert_eq!(shown(&e), "bacd|efg.");
        assert!(e.undo());
        assert_eq!(shown(&e), "abcd|efg.");
        assert!(e.undo());
        assert_eq!(shown(&e), "abcd|efgh");
        // Nor does one that follows a zoom change.
        assert!(e.apply(&nudge('a', Direction::Right), false).unwrap());
        assert!(e.set_zoom(4));
        // Reflowed into three rows, a is at the bottom of column 0.
        assert!(e.apply(&nudge('a', Direction::Up), true).unwrap());
        assert!(e.undo());
        assert_eq!(e.layout().zoom, 4);
    }

    #[test]
    fn undo_keeps_the_last_fifty_steps() {
        let mut e = editor("ab|cd", 5);
        for i in 0..60 {
            let dir = if i % 2 == 0 {
                Direction::Right
            } else {
                Direction::Left
            };
            assert!(e.apply(&nudge('a', dir), false).unwrap());
        }
        let mut steps = 0;
        while e.undo() {
            steps += 1;
        }
        assert_eq!(steps, UNDO_DEPTH);
    }

    #[test]
    fn zoom_and_scroll_mode_reflow() {
        // Handheld: zoom 5 is two rows, zoom 4 three, and pages of six
        // columns at three rows.
        let mut e = editor("aabd|aace", 5);
        assert!(e.set_zoom(4));
        assert_eq!((e.grid().rows, shown(&e).as_str()), (3, "aad|aae|bc."));
        assert!(!e.set_zoom(4));
        assert!(e.set_zoom(5));
        assert_eq!(shown(&e), "aabd|aace");
        // Out of range clamps.
        assert!(!e.set_zoom(9));
        assert!(e.set_scroll(ScrollMode::Paged));
        assert_eq!(e.grid(), Grid::paged(2, 4));
        assert!(!e.set_scroll(ScrollMode::Paged));
        // Each change is an undo step.
        assert!(e.undo());
        assert_eq!(e.layout().scroll, ScrollMode::Continuous);
        assert!(e.undo());
        assert!(e.undo());
        assert_eq!((e.layout().zoom, shown(&e).as_str()), (5, "aabd|aace"));
        assert!(e.layout().edited);
    }

    fn first_run_items() -> Vec<(TileContent, TileSize)> {
        crate::home::first_run::contents(&crate::home::first_run::FirstRunInput {
            recently_played: vec![1, 2, 3],
            platforms: vec![crate::home::first_run::PlatformFacts {
                id: 4,
                name: "Platform 4".into(),
                game_count: 3,
            }],
        })
    }

    #[test]
    fn an_unedited_first_run_keeps_its_shape_across_zooms() {
        let items = first_run_items();
        let mut e = HomeEditor::first_run(SizeClass::Handheld, &items);
        assert!(!e.layout().edited);
        let three_rows = e.layout().tiles.clone();
        assert!(e.set_zoom(5));
        assert_eq!(
            e.layout().tiles,
            first_run::arrange(&items, Grid::continuous(2))
        );
        assert!(e.set_zoom(4));
        assert_eq!(e.layout().tiles, three_rows);
        // Once edited, a zoom change reflows instead.
        assert!(
            e.apply(
                &EditOp::Remove {
                    key: TileContent::Widget {
                        widget: WidgetKind::Downloads
                    }
                    .key()
                },
                false
            )
            .unwrap()
        );
        assert!(e.layout().edited);
        let edited = e.layout().tiles.clone();
        assert!(e.set_zoom(5));
        assert_eq!(e.layout().tiles, grid::reflow(&edited, Grid::continuous(2)));
    }

    #[test]
    fn reset_is_undoable_and_keeps_zoom() {
        let items = first_run_items();
        let mut e = editor("ab|cd", 5);
        e.reset(&items);
        assert_eq!(e.layout().zoom, 5);
        assert!(!e.layout().edited);
        assert_eq!(
            e.layout().tiles,
            first_run::arrange(&items, Grid::continuous(2))
        );
        assert!(e.undo());
        assert_eq!(shown(&e), "ab|cd");
        assert!(e.layout().edited);
    }

    #[test]
    fn retain_drops_missing_tiles_everywhere() {
        let mut e = editor("ab|cd", 5);
        e.apply(&nudge('a', Direction::Right), false).unwrap();
        let gone = game('b');
        assert!(e.retain(|c| *c != gone));
        assert_eq!(shown(&e), ".a|cd");
        assert!(!e.retain(|c| *c != gone));
        assert!(e.undo());
        assert_eq!(shown(&e), "a.|cd");
    }

    #[test]
    fn new_repairs_and_reports_changes() {
        let mut layout = HomeLayout::empty(SizeClass::Desktop);
        layout.zoom = 0;
        layout.tiles = parse("aa|aa");
        layout.tiles.push(crate::home::model::Tile::new(
            TileContent::SmartFolder {
                folder: SmartFolder::Installed,
            },
            0,
            0,
            TileSize::S1x1,
        ));
        let (e, changed) = HomeEditor::new(SizeClass::Desktop, layout);
        assert!(changed);
        assert_eq!(e.layout().zoom, 1);
        assert_eq!(grid::check(&e.layout().tiles, e.grid()), Ok(()));
    }
}
