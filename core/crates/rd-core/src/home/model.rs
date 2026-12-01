//! The Home layout as data (design 05 §5.2): size classes, zoom, scroll mode,
//! tile contents and sizes, and the layout document that is stored per size
//! class and synced whole in Milestone 4 (03 §3.17).

use serde::{Deserialize, Serialize};

/// The layout document's format version. Bump it when the JSON changes shape;
/// a layout with a newer version is not read (see `store`).
pub const LAYOUT_VERSION: u32 = 1;

/// The lowest and highest zoom level.
pub const ZOOM_MIN: u8 = 1;
pub const ZOOM_MAX: u8 = 5;

/// A device class with its own Home layout, so a phone layout never
/// overwrites the PC layout (03 §3.17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SizeClass {
    Handheld,
    Tablet,
    Desktop,
    Tv,
}

/// What kind of device the UI runs on, for [`SizeClass::for_device`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    /// Android phones, handhelds and tablets.
    Mobile,
    /// Windows, macOS and Linux, whatever the window size.
    Desktop,
    /// A TV (Android TV, or a desktop in a TV mode later).
    Tv,
}

/// Below this shortest side (logical pixels), a mobile device is a handheld.
pub const TABLET_MIN_SIDE: f64 = 600.0;

impl SizeClass {
    pub const ALL: [SizeClass; 4] = [Self::Handheld, Self::Tablet, Self::Desktop, Self::Tv];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Handheld => "handheld",
            Self::Tablet => "tablet",
            Self::Desktop => "desktop",
            Self::Tv => "tv",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }

    /// The class of a device. Desktops stay desktops at any window size, so
    /// resizing a window never switches layouts.
    pub fn for_device(device: DeviceKind, shortest_side: f64) -> Self {
        match device {
            DeviceKind::Tv => Self::Tv,
            DeviceKind::Desktop => Self::Desktop,
            DeviceKind::Mobile if shortest_side < TABLET_MIN_SIDE => Self::Handheld,
            DeviceKind::Mobile => Self::Tablet,
        }
    }

    /// Rows for zoom levels 1 to 5. Zooming in shows fewer, larger rows.
    fn rows_by_zoom(self) -> [u32; 5] {
        match self {
            Self::Handheld | Self::Tv => [6, 5, 4, 3, 2],
            Self::Tablet | Self::Desktop => [7, 6, 5, 4, 3],
        }
    }

    /// The number of grid rows at `zoom` (clamped to 1–5).
    pub fn rows(self, zoom: u8) -> u32 {
        self.rows_by_zoom()[usize::from(clamp_zoom(zoom) - 1)]
    }

    /// The zoom a new layout starts at.
    pub fn default_zoom(self) -> u8 {
        4
    }

    /// The width over the height of the grid area a page is made for, after
    /// the status bar and tab bar. Cells are square, so a page is about this
    /// many times as many columns as rows.
    fn page_aspect(self) -> f64 {
        match self {
            Self::Handheld | Self::Desktop | Self::Tv => 2.0,
            Self::Tablet => 1.6,
        }
    }

    /// Columns per page in Page Mode at `rows` rows. Fixed per size class
    /// (not taken from the window), so a layout pages the same way on every
    /// device of the class. Always at least two, the widest tile.
    pub fn page_columns(self, rows: u32) -> u32 {
        ((f64::from(rows) * self.page_aspect()).round() as u32).max(MAX_TILE_SPAN)
    }
}

/// Zoom levels outside 1–5 are clamped.
pub fn clamp_zoom(zoom: u8) -> u8 {
    zoom.clamp(ZOOM_MIN, ZOOM_MAX)
}

/// Continuous horizontal scrolling, or discrete pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollMode {
    #[default]
    Continuous,
    Paged,
}

impl ScrollMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Continuous => "continuous",
            Self::Paged => "paged",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "continuous" => Some(Self::Continuous),
            "paged" => Some(Self::Paged),
            _ => None,
        }
    }
}

/// The widest and tallest any tile gets, in cells.
pub const MAX_TILE_SPAN: u32 = 2;

/// A tile's size in cells: width × height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TileSize {
    #[serde(rename = "1x1")]
    S1x1,
    #[serde(rename = "2x1")]
    S2x1,
    #[serde(rename = "2x2")]
    S2x2,
}

impl TileSize {
    pub fn width(self) -> u32 {
        match self {
            Self::S1x1 => 1,
            Self::S2x1 | Self::S2x2 => 2,
        }
    }

    pub fn height(self) -> u32 {
        match self {
            Self::S1x1 | Self::S2x1 => 1,
            Self::S2x2 => 2,
        }
    }
}

/// RommDeck's smart folders: Library pages computed from the mirror.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmartFolder {
    Favorites,
    ContinuePlaying,
    /// Newest on the RomM server first.
    RecentlyAdded,
    Installed,
    NeverPlayed,
}

impl SmartFolder {
    pub const ALL: [SmartFolder; 5] = [
        Self::Favorites,
        Self::ContinuePlaying,
        Self::RecentlyAdded,
        Self::Installed,
        Self::NeverPlayed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Favorites => "favorites",
            Self::ContinuePlaying => "continue_playing",
            Self::RecentlyAdded => "recently_added",
            Self::Installed => "installed",
            Self::NeverPlayed => "never_played",
        }
    }
}

/// The v1 widgets. Later: Achievements, Music, Android app widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    /// The most recently played game, with Play.
    ContinuePlaying,
    /// A strip of recently played games.
    RecentlyPlayed,
    /// The download queue at a glance.
    Downloads,
    /// Sync waiting, conflicts, offline.
    SyncStatus,
    Clock,
    /// Games, platforms and collections on the server.
    RommStats,
}

impl WidgetKind {
    pub const ALL: [WidgetKind; 6] = [
        Self::ContinuePlaying,
        Self::RecentlyPlayed,
        Self::Downloads,
        Self::SyncStatus,
        Self::Clock,
        Self::RommStats,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ContinuePlaying => "continue_playing",
            Self::RecentlyPlayed => "recently_played",
            Self::Downloads => "downloads",
            Self::SyncStatus => "sync_status",
            Self::Clock => "clock",
            Self::RommStats => "romm_stats",
        }
    }

    /// The sizes this widget can take; the first is its default.
    pub fn sizes(self) -> &'static [TileSize] {
        use TileSize::*;
        match self {
            Self::ContinuePlaying => &[S2x2, S2x1],
            Self::RecentlyPlayed => &[S2x1, S2x2],
            Self::Downloads | Self::RommStats => &[S2x1, S1x1],
            Self::SyncStatus | Self::Clock => &[S1x1, S2x1],
        }
    }
}

/// What a tile is. Each content appears at most once in a layout, so its
/// [`key`](Self::key) is the tile's id.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TileContent {
    /// A RomM game (mirror id).
    Game {
        game_id: i64,
    },
    /// A platform folder.
    Platform {
        platform_id: i64,
    },
    /// A RomM collection folder. `smart` is RomM's own smart (rule-based)
    /// collection, whose ids overlap regular ones.
    Collection {
        collection_id: i64,
        smart: bool,
    },
    /// One of RommDeck's smart folders.
    SmartFolder {
        folder: SmartFolder,
    },
    Widget {
        widget: WidgetKind,
    },
    /// An Android app, for the home-screen-replacement mode. Reserved for
    /// Milestone 6: edits refuse to add one, and Home does not show them.
    AppShortcut {
        package: String,
    },
}

impl TileContent {
    /// The tile's stable id, unique within a layout.
    pub fn key(&self) -> String {
        match self {
            Self::Game { game_id } => format!("game/{game_id}"),
            Self::Platform { platform_id } => format!("platform/{platform_id}"),
            Self::Collection {
                collection_id,
                smart,
            } => format!(
                "collection/{}/{collection_id}",
                if *smart { "smart" } else { "regular" }
            ),
            Self::SmartFolder { folder } => format!("smart/{}", folder.as_str()),
            Self::Widget { widget } => format!("widget/{}", widget.as_str()),
            Self::AppShortcut { package } => format!("app/{package}"),
        }
    }

    /// The sizes this tile can take; the first is its default.
    pub fn sizes(&self) -> &'static [TileSize] {
        use TileSize::*;
        match self {
            Self::Game { .. } => &[S1x1, S2x1, S2x2],
            Self::Platform { .. }
            | Self::Collection { .. }
            | Self::SmartFolder { .. }
            | Self::AppShortcut { .. } => &[S1x1],
            Self::Widget { widget } => widget.sizes(),
        }
    }

    pub fn default_size(&self) -> TileSize {
        self.sizes()[0]
    }

    pub fn allows(&self, size: TileSize) -> bool {
        self.sizes().contains(&size)
    }

    /// The size after `size` when cycling through the allowed sizes, or
    /// `None` when there is only one.
    pub fn next_size(&self, size: TileSize) -> Option<TileSize> {
        let sizes = self.sizes();
        if sizes.len() < 2 {
            return None;
        }
        let i = sizes.iter().position(|s| *s == size).unwrap_or(0);
        Some(sizes[(i + 1) % sizes.len()])
    }

    pub fn is_platform(&self) -> bool {
        matches!(self, Self::Platform { .. })
    }
}

/// A tile placed on the grid: its anchor (top-left cell) and size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub content: TileContent,
    pub col: u32,
    pub row: u32,
    pub size: TileSize,
}

impl Tile {
    pub fn new(content: TileContent, col: u32, row: u32, size: TileSize) -> Self {
        Self {
            content,
            col,
            row,
            size,
        }
    }

    pub fn key(&self) -> String {
        self.content.key()
    }

    /// One past the last column it covers.
    pub fn end_col(&self) -> u32 {
        self.col + self.size.width()
    }

    /// One past the last row it covers.
    pub fn end_row(&self) -> u32 {
        self.row + self.size.height()
    }

    /// Column-major position of the anchor: the order tiles are read and
    /// reflowed in.
    pub fn anchor(&self) -> (u32, u32) {
        (self.col, self.row)
    }

    pub fn overlaps(&self, other: &Tile) -> bool {
        self.col < other.end_col()
            && other.col < self.end_col()
            && self.row < other.end_row()
            && other.row < self.end_row()
    }
}

/// One size class's Home: the document that is saved, and synced whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeLayout {
    pub version: u32,
    /// 1–5; decides the rows with the size class.
    pub zoom: u8,
    pub scroll: ScrollMode,
    /// False until the user edits the tiles. An unedited first-run layout
    /// is arranged again (not just reflowed) when the zoom or scroll mode
    /// changes, so it keeps its shape.
    pub edited: bool,
    /// In column-major order of their anchors.
    pub tiles: Vec<Tile>,
}

impl HomeLayout {
    pub fn empty(class: SizeClass) -> Self {
        Self {
            version: LAYOUT_VERSION,
            zoom: class.default_zoom(),
            scroll: ScrollMode::default(),
            edited: false,
            tiles: Vec::new(),
        }
    }

    pub fn grid(&self, class: SizeClass) -> Grid {
        Grid::new(class, self.zoom, self.scroll)
    }

    pub fn tile(&self, key: &str) -> Option<&Tile> {
        self.tiles.iter().find(|t| t.key() == key)
    }

    pub fn contains(&self, content: &TileContent) -> bool {
        let key = content.key();
        self.tiles.iter().any(|t| t.key() == key)
    }
}

/// The grid a layout is placed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub rows: u32,
    /// Columns per page in Page Mode; `None` when scrolling continuously.
    pub page_cols: Option<u32>,
}

impl Grid {
    pub fn new(class: SizeClass, zoom: u8, scroll: ScrollMode) -> Self {
        let rows = class.rows(zoom);
        Self {
            rows,
            page_cols: (scroll == ScrollMode::Paged).then(|| class.page_columns(rows)),
        }
    }

    pub fn continuous(rows: u32) -> Self {
        Self {
            rows,
            page_cols: None,
        }
    }

    pub fn paged(rows: u32, page_cols: u32) -> Self {
        Self {
            rows,
            page_cols: Some(page_cols),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_class_from_device() {
        // (device, shortest side, class)
        let table = [
            (DeviceKind::Mobile, 411.0, SizeClass::Handheld),
            (DeviceKind::Mobile, 599.9, SizeClass::Handheld),
            (DeviceKind::Mobile, 600.0, SizeClass::Tablet),
            (DeviceKind::Mobile, 900.0, SizeClass::Tablet),
            (DeviceKind::Desktop, 400.0, SizeClass::Desktop),
            (DeviceKind::Desktop, 1440.0, SizeClass::Desktop),
            (DeviceKind::Tv, 540.0, SizeClass::Tv),
        ];
        for (device, side, class) in table {
            assert_eq!(
                SizeClass::for_device(device, side),
                class,
                "{device:?} {side}"
            );
        }
    }

    #[test]
    fn zoom_decides_rows_and_page_columns() {
        // (class, zoom, rows, page columns)
        let table = [
            (SizeClass::Handheld, 1, 6, 12),
            (SizeClass::Handheld, 4, 3, 6),
            (SizeClass::Handheld, 5, 2, 4),
            (SizeClass::Tablet, 1, 7, 11),
            (SizeClass::Tablet, 4, 4, 6),
            (SizeClass::Tablet, 5, 3, 5),
            (SizeClass::Desktop, 4, 4, 8),
            (SizeClass::Tv, 4, 3, 6),
            // Out of range zooms are clamped.
            (SizeClass::Handheld, 0, 6, 12),
            (SizeClass::Handheld, 9, 2, 4),
        ];
        for (class, zoom, rows, cols) in table {
            assert_eq!(class.rows(zoom), rows, "{class:?} zoom {zoom}");
            assert_eq!(class.page_columns(rows), cols, "{class:?} zoom {zoom}");
            let grid = Grid::new(class, zoom, ScrollMode::Paged);
            assert_eq!(grid, Grid::paged(rows, cols));
            assert_eq!(
                Grid::new(class, zoom, ScrollMode::Continuous),
                Grid::continuous(rows)
            );
        }
        for class in SizeClass::ALL {
            assert_eq!(SizeClass::parse(class.as_str()), Some(class));
            // Every tile fits every zoom level.
            assert!(class.rows(ZOOM_MAX) >= MAX_TILE_SPAN);
            let rows: Vec<u32> = (ZOOM_MIN..=ZOOM_MAX).map(|z| class.rows(z)).collect();
            assert!(rows.windows(2).all(|w| w[0] > w[1]), "{class:?}: {rows:?}");
        }
    }

    #[test]
    fn tile_keys_are_unique_per_content() {
        let contents = [
            (TileContent::Game { game_id: 7 }, "game/7"),
            (TileContent::Platform { platform_id: 7 }, "platform/7"),
            (
                TileContent::Collection {
                    collection_id: 7,
                    smart: false,
                },
                "collection/regular/7",
            ),
            (
                TileContent::Collection {
                    collection_id: 7,
                    smart: true,
                },
                "collection/smart/7",
            ),
            (
                TileContent::SmartFolder {
                    folder: SmartFolder::NeverPlayed,
                },
                "smart/never_played",
            ),
            (
                TileContent::Widget {
                    widget: WidgetKind::RommStats,
                },
                "widget/romm_stats",
            ),
            (
                TileContent::AppShortcut {
                    package: "org.example".into(),
                },
                "app/org.example",
            ),
        ];
        for (content, key) in contents {
            assert_eq!(content.key(), key);
        }
    }

    #[test]
    fn allowed_sizes_and_cycling() {
        use TileSize::*;
        let game = TileContent::Game { game_id: 1 };
        let folder = TileContent::SmartFolder {
            folder: SmartFolder::Favorites,
        };
        let cp = TileContent::Widget {
            widget: WidgetKind::ContinuePlaying,
        };
        // (content, current, next)
        let table = [
            (&game, S1x1, Some(S2x1)),
            (&game, S2x1, Some(S2x2)),
            (&game, S2x2, Some(S1x1)),
            (&folder, S1x1, None),
            (&cp, S2x2, Some(S2x1)),
            (&cp, S2x1, Some(S2x2)),
        ];
        for (content, size, next) in table {
            assert_eq!(content.next_size(size), next, "{content:?} {size:?}");
        }
        assert_eq!(cp.default_size(), S2x2);
        assert!(!folder.allows(S2x2));
        for w in WidgetKind::ALL {
            assert!(!w.sizes().is_empty());
        }
    }

    #[test]
    fn layout_serialises_as_a_readable_document() {
        let layout = HomeLayout {
            version: LAYOUT_VERSION,
            zoom: 4,
            scroll: ScrollMode::Paged,
            edited: true,
            tiles: vec![
                Tile::new(
                    TileContent::Widget {
                        widget: WidgetKind::ContinuePlaying,
                    },
                    0,
                    0,
                    TileSize::S2x2,
                ),
                Tile::new(TileContent::Game { game_id: 12 }, 2, 0, TileSize::S1x1),
            ],
        };
        let json = serde_json::to_value(&layout).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "version": 1, "zoom": 4, "scroll": "paged", "edited": true,
                "tiles": [
                    {"content": {"type": "widget", "widget": "continue_playing"}, "col": 0, "row": 0, "size": "2x2"},
                    {"content": {"type": "game", "game_id": 12}, "col": 2, "row": 0, "size": "1x1"},
                ]
            })
        );
        let back: HomeLayout = serde_json::from_value(json).unwrap();
        assert_eq!(back, layout);
    }
}
