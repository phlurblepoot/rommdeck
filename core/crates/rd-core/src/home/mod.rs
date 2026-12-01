//! Home (design 05 §5.2): an editable grid of game, folder and widget tiles,
//! saved per size class.
//!
//! - [`model`]: size classes, zoom and rows, scroll mode, tile contents and
//!   sizes, and the layout document ([`HomeLayout`]) that is stored and, in
//!   Milestone 4, synced whole (03 §3.17).
//! - [`grid`]: placement and the edit operations (move, nudge, resize, add,
//!   remove, reflow) as pure functions, with the layout invariants.
//! - [`first_run`]: what Home starts with, from the library.
//! - [`editor`]: a layout being edited, with its undo steps.
//! - [`store`]: the `home_layout` table.
//! - [`resolve`]: what each tile shows now, from the mirror.
//! - `service`: the commands on [`crate::Core`] (`home_layout`,
//!   `home_edit`, `home_undo`, `home_set_zoom`, `home_set_scroll_mode`,
//!   `home_reset`, `home_add_options`).

pub mod editor;
pub mod first_run;
pub mod grid;
pub mod model;
pub mod resolve;
mod service;
pub mod store;

pub use editor::HomeEditor;
pub use grid::{Direction, EditError, EditOp};
pub use model::{
    DeviceKind, Grid, HomeLayout, LAYOUT_VERSION, ScrollMode, SizeClass, SmartFolder, Tile,
    TileContent, TileSize, WidgetKind,
};
pub use resolve::{
    AddOption, FolderView, HomeAddView, HomeLayoutView, HomeTileView, TileView, WidgetView,
};
pub use service::HomeMemory;
