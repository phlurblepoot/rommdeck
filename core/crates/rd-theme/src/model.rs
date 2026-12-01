//! A theme as `theme.json` writes it (design 07 §7.1), after it has been laid
//! over RommDeck's defaults (so every token has a value or a rule that
//! derives it). The token groups are those of 07 §7.2. The built-in themes
//! are the style board's exports, embedded unchanged, so this is their shape.
//! Unknown keys are refused here: [`crate::merge`] drops them, with a
//! warning, before a theme reaches these types.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::color::{Color, Gradient};

/// A complete theme: RommDeck's defaults with a theme's values on top.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub schema: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// The style board's verdict: "default", "included" or "candidate".
    #[serde(default)]
    pub status: Option<String>,
    /// Free text for people editing the file.
    #[serde(default)]
    pub notes: Option<String>,
    /// The parts this theme provides (07 §7.3): look, wallpapers, sounds, …
    #[serde(default)]
    pub provides: Vec<String>,
    pub look: Look,
    pub sounds: Sounds,
    pub layout: Layout,
}

/// Colours, surfaces, focus, typography, icons and motion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub modes: Modes,
    pub surface: Surface,
    /// None: derived from the panel radius ([`crate::tokens::radii_for`]).
    pub radii: Option<Radii>,
    pub focus: Focus,
    pub typography: Typography,
    pub icons: IconSet,
    pub motion: Motion,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modes {
    pub light: ModeLook,
    pub dark: ModeLook,
}

/// Light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeLook {
    pub colors: Colors,
    pub glass: GlassColors,
    /// Contrast ratios the style board measured, for people reading the
    /// file; RommDeck's tests measure them again.
    pub contrast: Option<Contrast>,
    /// How strongly the focused item's colour washes over the wallpaper (0–1).
    pub focus_wash: f64,
}

/// The colours of one mode (07 §7.2). Optional ones are derived from the
/// others when a theme leaves them out ([`crate::tokens`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colors {
    /// The window colour under everything.
    pub background: Color,
    /// The wallpaper gradient, top to bottom. Derived: the background
    /// tinted slightly towards the accent.
    pub wallpaper: Option<Gradient>,
    /// Soft coloured glows on the wallpaper. Derived from the accent.
    pub wallpaper_glows: Option<Gradient>,
    /// Opaque surfaces: solid panels (performance mode, `material: solid`).
    pub surface: Color,
    /// Chips, idle buttons and wells.
    pub surface_variant: Color,
    /// A denser panel fill for dialogs and toasts. Derived: the glass tint
    /// at 92%.
    pub surface_strong: Option<Color>,
    pub on_surface: Color,
    pub on_surface_muted: Color,
    /// Hints and disabled text. Derived: `on_surface_muted` 40% of the way
    /// to the background.
    pub on_surface_faint: Option<Color>,
    /// The accent gradient (135°).
    pub accent: Gradient,
    /// Text and icons drawn on accent fills.
    pub on_accent: Color,
    /// The focus ring's gradient.
    pub focus: Gradient,
    /// The focus glow under a focused item.
    pub focus_glow: Color,
    /// The favourite heart. Derived: `error`.
    pub favorite: Option<Color>,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    /// Neutral notices. Derived: the accent's first colour.
    pub info: Option<Color>,
    pub divider: Color,
    pub shadow: Color,
    pub scrim: Color,
    pub tile_background: Color,
    pub tile_border: Color,
    /// Text and icons drawn over game art.
    pub on_art: Color,
    /// The shade under text and badges on game art.
    pub art_scrim: Color,
}

/// The glass material's colours in one mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassColors {
    /// The glass fill: the tint colour, its alpha the tint's opacity.
    pub tint: Color,
    /// The rim highlight.
    pub rim: Color,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contrast {
    pub text: Option<f64>,
    pub muted: Option<f64>,
    pub on_accent: Option<f64>,
    pub semantic: Option<f64>,
}

/// Solid or glass panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Solid,
    Glass,
}

/// The surface material (07 §7.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub material: Material,
    /// Backdrop blur, as a Gaussian sigma in logical pixels.
    pub blur: f64,
    /// Edge refraction strength, 0–1.
    pub refraction: f64,
    /// Rim highlight width in logical pixels.
    pub rim_width: f64,
    /// Corner radius of glass panels and dialogs.
    pub radius: f64,
    /// Corner radius of pills (chips, the tab bar); 999 is fully round.
    pub pill_radius: f64,
    /// Draw tiles as glass too (heavier; off by default).
    pub glass_on_tiles: bool,
    /// How much a panel's own colour (a dialog's accent) mixes into the
    /// glass tint, 0–1.
    pub tint_mix: f64,
    /// The soft top sheen, as a fraction of the rim colour's opacity.
    pub sheen: f64,
    /// The fill opacity of solid panels (performance mode, `material: solid`).
    pub solid_opacity: f64,
    pub elevation: Elevation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Elevation {
    /// Shadow blur radius under panels.
    pub blur: f64,
    /// Shadow drop, downwards.
    pub offset: f64,
}

/// Corner radii for controls, cards and panels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Radii {
    pub xs: f64,
    pub sm: f64,
    pub md: f64,
    pub lg: f64,
    pub xl: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusStyle {
    Ring,
    Corners,
    Glow,
}

/// The focus visuals (07 §7.2, 05 §5.6). Sizes in logical pixels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Focus {
    pub style: FocusStyle,
    /// Ring width.
    pub width: f64,
    /// Space between the item and the ring.
    pub gap: f64,
    /// Glow blur radius (its colour is the mode's `focus_glow`).
    pub glow: f64,
    /// How much a focused tile grows (05 §5.8: 1.08).
    pub scale: f64,
}

/// A font family and the weights a theme uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontSpec {
    pub family: String,
    pub weights: Vec<u16>,
    /// The weight display text uses.
    #[serde(default)]
    pub use_weight: Option<u16>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typography {
    /// Display and headline styles. A family RommDeck does not bundle
    /// falls back to the platform's font ([`crate::fonts`]).
    pub display: Option<FontSpec>,
    /// Title, body and label styles.
    pub body: Option<FontSpec>,
    pub mono: Option<FontSpec>,
    /// Multiplies every size (the OS text scale applies on top).
    pub scale: f64,
    /// The weight each group of styles asks for; the nearest weight the
    /// family has is used.
    pub weights: TypeWeights,
    pub styles: TypeStyles,
}

/// Weights (100–900) by group. Display and headline styles use the display
/// font; title, body and label styles the body font.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeWeights {
    pub display: u16,
    pub headline: u16,
    pub title: u16,
    pub body: u16,
    pub label: u16,
}

impl TypeWeights {
    /// The weight of the style called `name` ("headline_small" → headline).
    pub fn for_style(&self, name: &str) -> u16 {
        match name.split('_').next() {
            Some("display") => self.display,
            Some("headline") => self.headline,
            Some("title") => self.title,
            Some("label") => self.label,
            _ => self.body,
        }
    }

    pub fn all_mut(&mut self) -> [(&'static str, &mut u16); 5] {
        [
            ("display", &mut self.display),
            ("headline", &mut self.headline),
            ("title", &mut self.title),
            ("body", &mut self.body),
            ("label", &mut self.label),
        ]
    }
}

/// The type ramp. Names follow Flutter's `TextTheme`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeStyles {
    pub display_large: TypeStyle,
    pub display_medium: TypeStyle,
    pub display_small: TypeStyle,
    pub headline_large: TypeStyle,
    pub headline_medium: TypeStyle,
    pub headline_small: TypeStyle,
    pub title_large: TypeStyle,
    pub title_medium: TypeStyle,
    pub title_small: TypeStyle,
    pub body_large: TypeStyle,
    pub body_medium: TypeStyle,
    pub body_small: TypeStyle,
    pub label_large: TypeStyle,
    pub label_medium: TypeStyle,
    pub label_small: TypeStyle,
}

impl TypeStyles {
    /// Every style with its name, in ramp order.
    pub fn named(&self) -> [(&'static str, &TypeStyle); 15] {
        [
            ("display_large", &self.display_large),
            ("display_medium", &self.display_medium),
            ("display_small", &self.display_small),
            ("headline_large", &self.headline_large),
            ("headline_medium", &self.headline_medium),
            ("headline_small", &self.headline_small),
            ("title_large", &self.title_large),
            ("title_medium", &self.title_medium),
            ("title_small", &self.title_small),
            ("body_large", &self.body_large),
            ("body_medium", &self.body_medium),
            ("body_small", &self.body_small),
            ("label_large", &self.label_large),
            ("label_medium", &self.label_medium),
            ("label_small", &self.label_small),
        ]
    }

    pub fn named_mut(&mut self) -> [&mut TypeStyle; 15] {
        [
            &mut self.display_large,
            &mut self.display_medium,
            &mut self.display_small,
            &mut self.headline_large,
            &mut self.headline_medium,
            &mut self.headline_small,
            &mut self.title_large,
            &mut self.title_medium,
            &mut self.title_small,
            &mut self.body_large,
            &mut self.body_medium,
            &mut self.body_small,
            &mut self.label_large,
            &mut self.label_medium,
            &mut self.label_small,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeStyle {
    /// Size in logical pixels, before `scale`.
    pub size: f64,
    /// 100–900; none takes its group's weight ([`TypeWeights`]).
    pub weight: Option<u16>,
    /// Letter spacing in logical pixels.
    pub tracking: f64,
    /// Line height as a multiple of the size; none is the font's own.
    pub height: Option<f64>,
}

/// The interface icon set (05 §5.7). The app bundles each built-in look's
/// set and style (`app/assets/icons/`); one it does not draws with Tabler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IconSet {
    /// "tabler", "lucide", "phosphor", …
    pub set: String,
    #[serde(default)]
    pub name: Option<String>,
    /// "outline", "duotone", "line", "fill", …
    pub style: String,
    #[serde(default)]
    pub package: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    /// Stroke width at 24 px, for stroked sets.
    #[serde(default)]
    pub stroke: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionPreset {
    Snappy,
    Gentle,
    Calm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpringName {
    Snappy,
    Gentle,
    Calm,
}

/// Motion (05 §5.8): a preset plus optional overrides of its tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    pub preset: MotionPreset,
    pub presets: MotionPresets,
    pub springs: Springs,
    pub overrides: MotionOverrides,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionPresets {
    pub snappy: MotionTimings,
    pub gentle: MotionTimings,
    pub calm: MotionTimings,
}

impl MotionPresets {
    pub fn get(&self, preset: MotionPreset) -> &MotionTimings {
        match preset {
            MotionPreset::Snappy => &self.snappy,
            MotionPreset::Gentle => &self.gentle,
            MotionPreset::Calm => &self.calm,
        }
    }

    pub fn all_mut(&mut self) -> [&mut MotionTimings; 3] {
        [&mut self.snappy, &mut self.gentle, &mut self.calm]
    }
}

/// Durations in milliseconds at 1× speed, and the spring focus uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionTimings {
    /// Cursor moves, small fades.
    pub fast: u32,
    /// Panels, menus, tab content.
    pub medium: u32,
    /// Page changes.
    pub slow: u32,
    /// The hero art crossfade.
    pub hero: u32,
    /// The spring of the focus scale.
    pub focus: SpringName,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionOverrides {
    pub fast: Option<u32>,
    pub medium: Option<u32>,
    pub slow: Option<u32>,
    pub hero: Option<u32>,
    pub focus: Option<SpringName>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Springs {
    /// Focus scale, screen swap, tab bar (05 §5.8: damping 0.75, ~10 rad/s).
    pub snappy: Spring,
    /// Large surfaces and the reduced-motion fallback (damping 1.0).
    pub gentle: Spring,
    /// Unhurried looks (damping 1.0, ~6.5 rad/s).
    pub calm: Spring,
}

impl Springs {
    pub fn get(&self, name: SpringName) -> &Spring {
        match name {
            SpringName::Snappy => &self.snappy,
            SpringName::Gentle => &self.gentle,
            SpringName::Calm => &self.calm,
        }
    }

    pub fn all_mut(&mut self) -> [(&'static str, &mut Spring); 3] {
        [
            ("snappy", &mut self.snappy),
            ("gentle", &mut self.gentle),
            ("calm", &mut self.calm),
        ]
    }
}

/// A damped spring with unit mass.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spring {
    /// Damping ratio: below 1 overshoots, 1 is critically damped.
    pub damping: f64,
    /// Natural frequency in radians per second.
    pub frequency: f64,
}

/// UI sound files by event (07 §7.2). None: no sound for that event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sounds {
    pub navigate: Option<String>,
    pub select: Option<String>,
    pub back: Option<String>,
    pub tab: Option<String>,
    pub folder_open: Option<String>,
    pub folder_close: Option<String>,
    pub launch: Option<String>,
    pub error: Option<String>,
    pub notification: Option<String>,
    pub swap: Option<String>,
    pub download_done: Option<String>,
    pub sync_done: Option<String>,
    pub conflict: Option<String>,
    pub edit_pickup: Option<String>,
    pub edit_place: Option<String>,
    pub toggle: Option<String>,
}

impl Sounds {
    /// Every event with its file, in 07 §7.2's order.
    pub fn named(&self) -> [(&'static str, Option<&str>); 16] {
        [
            ("navigate", self.navigate.as_deref()),
            ("select", self.select.as_deref()),
            ("back", self.back.as_deref()),
            ("tab", self.tab.as_deref()),
            ("folder_open", self.folder_open.as_deref()),
            ("folder_close", self.folder_close.as_deref()),
            ("launch", self.launch.as_deref()),
            ("error", self.error.as_deref()),
            ("notification", self.notification.as_deref()),
            ("swap", self.swap.as_deref()),
            ("download_done", self.download_done.as_deref()),
            ("sync_done", self.sync_done.as_deref()),
            ("conflict", self.conflict.as_deref()),
            ("edit_pickup", self.edit_pickup.as_deref()),
            ("edit_place", self.edit_place.as_deref()),
            ("toggle", self.toggle.as_deref()),
        ]
    }
}

/// Layout parameters (07 §7.2). Themes set parameters, never free-form layouts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub home: HomeLayout,
    /// Smart-folder colours by folder ("fav", "recent", "coop", "inst"):
    /// gradients, like the accent. Themes may add keys.
    pub folder_colors: BTreeMap<String, Gradient>,
    /// The default layout of each library page, by page id.
    pub library: LibraryLayouts,
    /// How much the centre card of a carousel grows.
    pub carousel_focus_scale: f64,
    pub tab_bar: TabBarPosition,
    pub hints: ButtonHints,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeLayout {
    pub rows: HomeRows,
    pub tile_shape: TileShape,
    /// Corner radius as a fraction of one grid cell's side (0–0.5).
    pub tile_corner: f64,
    /// The corner to use where continuous corners cannot be drawn.
    #[serde(default)]
    pub tile_corner_fallback_circular: Option<f64>,
    /// The tile outline's width in logical pixels.
    pub tile_border_width: f64,
    pub hero: HeroStyle,
}

/// Home rows per size class (05 §5.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomeRows {
    pub handheld: u32,
    pub tablet: u32,
    pub desktop: u32,
    pub tv: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryLayouts {
    pub platforms: String,
    pub games: String,
}

/// Tile outlines. `square` and `rounded` have circular corners of
/// `tile_corner`, `squircle` continuous (superellipse) ones, `circle` is
/// fully round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TileShape {
    Squircle,
    Rounded,
    Circle,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeroStyle {
    Background,
    Split,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabBarPosition {
    Bottom,
    Top,
}

/// When button hints show (05 §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonHints {
    Always,
    Contextual,
    Off,
}
