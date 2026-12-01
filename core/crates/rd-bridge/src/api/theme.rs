//! Appearance (design 05 §5.7–5.10, 07 §7.2): the design tokens the UI
//! draws with, the user's interface preferences, and performance mode.
//! Both backends serve these from `rd_core::appearance`: the core's
//! database, or in demo mode a small database of the demo's own.
//!
//! Colours are `0xAARRGGBB` (Flutter's `Color(int)`); durations are
//! milliseconds with the global motion speed already applied.

use std::sync::{LazyLock, Mutex, PoisonError};

use anyhow::Result;
use rd_core::appearance::{Appearance, BenchmarkRecord, PerformanceStatus as CoreStatus};
use rd_theme::frames::{Frame, FrameSummary, PageMeter, PageReport};
use rd_theme::model::{
    ButtonHints, FocusStyle, HeroStyle, Material, Mode, Spring, TabBarPosition, TileShape,
};
use rd_theme::perf::BenchmarkVerdict as CoreVerdict;
use rd_theme::tokens::ResolvedStyle;
use rd_theme::{Gradient, PerformanceMode, ReduceMotion, ThemeMode};

use crate::api::app::backend;

// ---------- Preferences ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeModePref {
    System,
    Light,
    Dark,
}

/// Reduce motion: follow the OS setting unless the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReduceMotionPref {
    System,
    On,
    Off,
}

/// Performance mode: solid panels instead of glass (05 §5.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerformanceModePref {
    /// Glass, until frame times stay over budget.
    Auto,
    On,
    Off,
}

/// When button hints show (05 §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonHintsPref {
    Always,
    Contextual,
    Off,
}

/// The layout chosen on one library page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLayout {
    /// "platforms", "games", "games/snes", …
    pub page: String,
    /// "grid", "carousel", "list", …
    pub layout: String,
}

/// Everything the user can choose about how RommDeck looks and responds.
#[derive(Debug, Clone, PartialEq)]
pub struct UiPreferences {
    /// A built-in theme id (`builtin_themes`): "frost", "daybreak", …
    pub theme: String,
    pub theme_mode: ThemeModePref,
    /// Another built-in theme whose accent (fills, text on them, focus ring
    /// and glow) replaces the theme's own; None keeps it.
    pub accent: Option<String>,
    /// 0.5–2: multiplies the speed of every animation.
    pub motion_speed: f64,
    pub reduce_motion: ReduceMotionPref,
    pub performance_mode: PerformanceModePref,
    /// None: the theme's choice.
    pub button_hints: Option<ButtonHintsPref>,
    /// Swap A/B and X/Y.
    pub nintendo_layout: bool,
    pub page_layouts: Vec<PageLayout>,
    /// UI sounds (07 §7.2). Off on a first run.
    pub sounds: bool,
    /// UI sound volume, 0–1.
    pub sound_volume: f64,
    /// The interface language, a BCP 47 tag ("en"); None follows the OS
    /// (05 §5.10). Dart lists the languages it has translations for.
    pub language: Option<String>,
}

// ---------- Tokens ----------

/// One mode's colours (07 §7.2). Gradients list their colours, evenly spread.
#[derive(Debug, Clone)]
pub struct ColorTokens {
    pub background: u32,
    pub wallpaper: Vec<u32>,
    pub wallpaper_glows: Vec<u32>,
    /// Opaque surfaces (solid panels).
    pub surface: u32,
    pub surface_strong: u32,
    pub surface_variant: u32,
    pub on_surface: u32,
    pub on_surface_muted: u32,
    pub on_surface_faint: u32,
    pub accent: Vec<u32>,
    pub on_accent: u32,
    pub focus: Vec<u32>,
    pub focus_glow: u32,
    pub favorite: u32,
    pub success: u32,
    pub warning: u32,
    pub error: u32,
    pub info: u32,
    pub divider: u32,
    pub shadow: u32,
    pub scrim: u32,
    pub tile_background: u32,
    pub tile_border: u32,
    pub on_art: u32,
    pub art_scrim: u32,
}

/// A few colours of one mode, for the theme picker's preview.
#[derive(Debug, Clone)]
pub struct ThemeSwatch {
    pub background: u32,
    pub surface: u32,
    pub glass_tint: u32,
    pub on_surface: u32,
    pub on_surface_muted: u32,
    pub accent: Vec<u32>,
    pub on_accent: u32,
    pub focus: Vec<u32>,
    pub tile_background: u32,
    pub tile_border: u32,
}

/// A built-in theme as Settings lists it.
#[derive(Debug, Clone)]
pub struct ThemeInfo {
    /// The preference value ("frost").
    pub id: String,
    pub name: String,
    /// One line.
    pub description: String,
    pub light: ThemeSwatch,
    pub dark: ThemeSwatch,
    /// The display font the look asks for, and whether RommDeck bundles it
    /// (if not, the platform's font is used).
    pub display_family: String,
    pub display_bundled: bool,
    pub tile_shape: TileShapeToken,
    pub tile_corner: f64,
    pub panel_radius: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceMaterial {
    Solid,
    Glass,
}

/// The panel material as drawn: performance mode is already applied.
#[derive(Debug, Clone)]
pub struct SurfaceTokens {
    pub material: SurfaceMaterial,
    /// Backdrop blur sigma; 0 for solid panels.
    pub blur: f64,
    /// Edge refraction strength, 0–1; 0 for solid panels.
    pub refraction: f64,
    /// How much a panel's own colour mixes into the glass tint, 0–1.
    pub tint_mix: f64,
    /// Rim highlight width in logical pixels.
    pub rim_width: f64,
    /// The top sheen, as a fraction of the rim colour's opacity.
    pub sheen: f64,
    pub radius: f64,
    /// Pills (chips, the tab bar); 999 is fully round.
    pub pill_radius: f64,
    pub glass_on_tiles: bool,
    pub fill: u32,
    pub fill_strong: u32,
    /// The rim highlight with its strength applied.
    pub rim_color: u32,
    pub shadow_blur: f64,
    pub shadow_offset: f64,
}

#[derive(Debug, Clone)]
pub struct RadiusTokens {
    pub xs: f64,
    pub sm: f64,
    pub md: f64,
    pub lg: f64,
    pub xl: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusStyleToken {
    Ring,
    Corners,
    Glow,
}

#[derive(Debug, Clone)]
pub struct FocusTokens {
    pub style: FocusStyleToken,
    pub width: f64,
    /// Space between the item and the ring.
    pub gap: f64,
    pub gradient: Vec<u32>,
    /// The glow colour with its strength applied.
    pub glow: u32,
    /// Glow blur radius in logical pixels.
    pub glow_radius: f64,
    /// 05 §5.8: 1.08.
    pub scale: f64,
}

#[derive(Debug, Clone)]
pub struct TypeStyleToken {
    /// Logical pixels, the theme's scale applied (the OS text scale is not).
    pub size: f64,
    pub weight: u16,
    pub tracking: f64,
    pub height: Option<f64>,
}

/// A bundled font file (an asset path in the app).
#[derive(Debug, Clone)]
pub struct FontFileToken {
    pub asset: String,
    /// A static file's weight; None for a variable font.
    pub weight: Option<u16>,
}

/// A font role: the family to draw with and the files to load for it.
#[derive(Debug, Clone)]
pub struct FontToken {
    /// The family the look asks for.
    pub requested: String,
    /// The family to draw with; None when it is not bundled (the platform's
    /// font is used).
    pub family: Option<String>,
    pub files: Vec<FontFileToken>,
    /// A variable font: set the weight axis with the weight.
    pub variable: bool,
}

#[derive(Debug, Clone)]
pub struct TypographyTokens {
    /// Display and headline styles; None is the platform font.
    pub display: Option<FontToken>,
    /// Title, body and label styles.
    pub body: Option<FontToken>,
    pub mono: Option<FontToken>,
    pub scale: f64,
    /// Display text in tight spots is scaled by this (very wide fonts).
    pub display_tight: f64,
    pub display_large: TypeStyleToken,
    pub display_medium: TypeStyleToken,
    pub display_small: TypeStyleToken,
    pub headline_large: TypeStyleToken,
    pub headline_medium: TypeStyleToken,
    pub headline_small: TypeStyleToken,
    pub title_large: TypeStyleToken,
    pub title_medium: TypeStyleToken,
    pub title_small: TypeStyleToken,
    pub body_large: TypeStyleToken,
    pub body_medium: TypeStyleToken,
    pub body_small: TypeStyleToken,
    pub label_large: TypeStyleToken,
    pub label_medium: TypeStyleToken,
    pub label_small: TypeStyleToken,
}

/// A damped spring with unit mass.
#[derive(Debug, Clone, Copy)]
pub struct SpringToken {
    /// Damping ratio: below 1 overshoots.
    pub damping: f64,
    /// Natural frequency in radians per second.
    pub frequency: f64,
}

/// 05 §5.8 with the theme's preset and the global speed applied.
#[derive(Debug, Clone)]
pub struct MotionTokens {
    pub fast_ms: u32,
    pub medium_ms: u32,
    pub slow_ms: u32,
    pub hero_ms: u32,
    /// The focus scale's spring.
    pub focus: SpringToken,
    pub snappy: SpringToken,
    pub gentle: SpringToken,
    pub calm: SpringToken,
    pub speed: f64,
    /// Some when the user forced reduce motion; None follows the OS.
    pub reduce_motion: Option<bool>,
}

/// The interface icon set. Only Tabler is bundled so far.
#[derive(Debug, Clone)]
pub struct IconTokens {
    /// "tabler", "lucide", "phosphor".
    pub set: String,
    /// "outline", "duotone".
    pub style: String,
    pub stroke: Option<f64>,
}

/// Tile outlines: `squircle` has continuous corners, `rounded` circular.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileShapeToken {
    Squircle,
    Rounded,
    Circle,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeroStyleToken {
    Background,
    Split,
    None,
}

#[derive(Debug, Clone)]
pub struct LayoutTokens {
    pub rows_handheld: u32,
    pub rows_tablet: u32,
    pub rows_desktop: u32,
    pub rows_tv: u32,
    pub tile_shape: TileShapeToken,
    /// Corner radius as a fraction of one grid cell's side.
    pub tile_corner: f64,
    /// The circular corner to use where continuous ones cannot be drawn.
    pub tile_corner_fallback: f64,
    pub tile_border_width: f64,
    /// Smart-folder colours ("fav", "recent", "coop", "inst").
    pub folder_colors: Vec<FolderColor>,
    pub hero: HeroStyleToken,
    /// Each library page's layout: the user's choice, else the theme's.
    pub page_layouts: Vec<PageLayout>,
    pub carousel_focus_scale: f64,
    pub tab_bar_on_top: bool,
    pub hints: ButtonHintsPref,
}

#[derive(Debug, Clone)]
pub struct FolderColor {
    pub key: String,
    pub colors: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct SoundToken {
    pub event: String,
    pub file: Option<String>,
}

/// Everything the UI needs to draw one mode.
#[derive(Debug, Clone)]
pub struct ThemeTokens {
    pub theme_id: String,
    pub theme_name: String,
    pub dark: bool,
    pub colors: ColorTokens,
    /// How strongly the focused item's colour washes over the wallpaper.
    pub focus_wash: f64,
    pub surface: SurfaceTokens,
    pub radii: RadiusTokens,
    pub focus: FocusTokens,
    pub typography: TypographyTokens,
    pub icons: IconTokens,
    pub motion: MotionTokens,
    pub layout: LayoutTokens,
    pub sounds: Vec<SoundToken>,
    /// Performance mode is on (solid panels; no tilt or video wallpapers).
    pub performance_mode: bool,
}

// ---------- Performance mode ----------

#[derive(Debug, Clone)]
pub struct PerformanceStatus {
    pub mode: PerformanceModePref,
    /// The frame monitor switched it on (auto mode).
    pub auto_engaged: bool,
    /// Performance mode is on now.
    pub effective: bool,
    /// Report frame times with [`report_frame_times`].
    pub monitoring: bool,
    /// The first-run benchmark has given a clear answer.
    pub benchmark_done: bool,
}

/// Frame costs measured by the UI: for each frame, the larger of its build
/// and raster times, in microseconds.
#[derive(Debug, Clone)]
pub struct FrameSample {
    pub frame_costs_us: Vec<u32>,
    pub refresh_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkVerdict {
    Smooth,
    SuggestPerformanceMode,
    /// Too few frames to tell; the benchmark runs again next start.
    Inconclusive,
}

#[derive(Debug, Clone)]
pub struct BenchmarkResult {
    pub verdict: BenchmarkVerdict,
    pub frames: u32,
    pub p90_ms: f64,
    pub budget_ms: f64,
}

/// RommDeck's built-in themes: the default (Frost) first, then by name.
#[flutter_rust_bridge::frb(sync)]
pub fn builtin_themes() -> Vec<ThemeInfo> {
    rd_theme::builtin::themes()
        .into_iter()
        .map(|t| ThemeInfo {
            light: swatch(&t.light),
            dark: swatch(&t.dark),
            tile_shape: tile_shape(t.tile_shape),
            id: t.id,
            name: t.name,
            description: t.description,
            display_family: t.display_family,
            display_bundled: t.display_bundled,
            tile_corner: t.tile_corner,
            panel_radius: t.panel_radius,
        })
        .collect()
}

/// Frames the UI collects before calling [`report_frame_times`].
#[flutter_rust_bridge::frb(sync)]
pub fn frame_window_size() -> u32 {
    rd_theme::perf::WINDOW_FRAMES as u32
}

// ---------- Frame-time measurement (09 §9.6 item 12) ----------

/// Frames Flutter drew on one page (its `FrameTiming`s), while frame-time
/// measurement is on. The lists are parallel: one entry per frame.
#[derive(Debug, Clone)]
pub struct PageFrames {
    /// The page, as the UI names it: its kind and layout (`home`,
    /// `games/carousel`), never an address or a game's name.
    pub page: String,
    pub build_us: Vec<u32>,
    pub raster_us: Vec<u32>,
    /// When each frame's vsync started, in the engine's clock (µs).
    pub vsync_us: Vec<i64>,
    pub refresh_hz: f64,
}

/// A stretch of frames on one page (`rd_theme::frames::FrameSummary`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTimesSummary {
    pub frames: u32,
    /// One refresh interval of the display.
    pub budget_us: u32,
    pub p50_us: u32,
    pub p90_us: u32,
    pub p99_us: u32,
    pub worst_us: u32,
    pub build_p99_us: u32,
    pub raster_p99_us: u32,
    /// Frames over the display's budget, in percent.
    pub over_budget_percent: f64,
    /// The 99th percentile is at 60 fps or better (the M2 acceptance target).
    pub meets_target: bool,
}

/// The frame-time overlay's numbers: the page's latest frames and its
/// whole visit.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveFrameTimes {
    pub page: String,
    pub refresh_hz: f64,
    pub now: FrameTimesSummary,
    pub visit: FrameTimesSummary,
}

static FRAME_METER: LazyLock<Mutex<PageMeter>> = LazyLock::new(Mutex::default);

fn log_frame_report(report: &PageReport) {
    tracing::info!("frame times: {}", report.log_line());
}

/// Records frames drawn on a page and returns the overlay's numbers.
/// Leaving a page, or 10 s of frames on one, logs a line at info level
/// (`rd_theme::frames`). Pure bookkeeping: cheap enough for every batch.
#[flutter_rust_bridge::frb(sync)]
pub fn record_page_frames(frames: PageFrames) -> Option<LiveFrameTimes> {
    let batch: Vec<Frame> = frames
        .build_us
        .iter()
        .zip(&frames.raster_us)
        .zip(&frames.vsync_us)
        .map(|((&build_us, &raster_us), &vsync)| Frame {
            build_us,
            raster_us,
            vsync_us: u64::try_from(vsync).unwrap_or(0),
        })
        .collect();
    let mut meter = FRAME_METER.lock().unwrap_or_else(PoisonError::into_inner);
    for report in meter.add(&frames.page, &batch, frames.refresh_hz) {
        log_frame_report(&report);
    }
    meter.live().map(|l| LiveFrameTimes {
        page: l.page,
        refresh_hz: l.refresh_hz,
        now: frame_summary_dto(&l.now),
        visit: frame_summary_dto(&l.visit),
    })
}

/// The page was left with no frames after it (the app went to the
/// background, or measurement was turned off): log its visit now.
#[flutter_rust_bridge::frb(sync)]
pub fn end_page_frames() {
    let mut meter = FRAME_METER.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(report) = meter.leave() {
        log_frame_report(&report);
    }
}

fn frame_summary_dto(s: &FrameSummary) -> FrameTimesSummary {
    FrameTimesSummary {
        frames: s.frames,
        budget_us: s.budget_us,
        p50_us: s.p50_us,
        p90_us: s.p90_us,
        p99_us: s.p99_us,
        worst_us: s.worst_us,
        build_p99_us: s.build_p99_us,
        raster_p99_us: s.raster_p99_us,
        over_budget_percent: s.over_budget_percent(),
        meets_target: s.meets_target(),
    }
}

// ---------- Functions ----------

fn with_appearance<T>(f: impl FnOnce(&Appearance) -> rd_core::Result<T>) -> Result<T> {
    let backend = backend()?;
    Ok(f(backend.appearance())?)
}

/// The stored preferences. Also applies the button layout to the input hub,
/// so the first call at start-up restores it.
pub async fn ui_preferences() -> Result<UiPreferences> {
    let prefs = with_appearance(|a| a.preferences())?;
    apply_button_layout(prefs.nintendo_layout);
    Ok(prefs_dto(&prefs))
}

/// Stores the preferences (made valid: speed clamped, odd page layouts
/// dropped) and returns what was stored.
pub async fn set_ui_preferences(prefs: UiPreferences) -> Result<UiPreferences> {
    let stored = with_appearance(|a| a.set_preferences(prefs_core(&prefs)))?;
    apply_button_layout(stored.nintendo_layout);
    Ok(prefs_dto(&stored))
}

/// Remembers the layout chosen on one library page; None forgets it.
pub async fn set_page_layout(page: String, layout: Option<String>) -> Result<()> {
    with_appearance(|a| a.set_page_layout(&page, layout.as_deref()))
}

/// The tokens for light or dark, with the preferences and performance mode
/// applied.
pub async fn theme_tokens(dark: bool) -> Result<ThemeTokens> {
    let mode = if dark { Mode::Dark } else { Mode::Light };
    Ok(tokens_dto(&with_appearance(|a| a.tokens(mode))?))
}

pub async fn performance_status() -> Result<PerformanceStatus> {
    Ok(perf_dto(with_appearance(|a| a.performance())?))
}

/// One window of frame times from the UI's monitor (only while
/// `monitoring`). The returned status says whether performance mode is now on.
pub async fn report_frame_times(sample: FrameSample) -> Result<PerformanceStatus> {
    Ok(perf_dto(with_appearance(|a| {
        a.report_frames(&sample.frame_costs_us, sample.refresh_hz)
    })?))
}

/// The first-run benchmark's frame times. A slow result suggests performance
/// mode; it does not switch it on.
pub async fn record_benchmark(sample: FrameSample) -> Result<BenchmarkResult> {
    let r = with_appearance(|a| a.record_benchmark(&sample.frame_costs_us, sample.refresh_hz))?;
    Ok(benchmark_dto(r))
}

fn apply_button_layout(nintendo: bool) {
    rd_input::set_layout(if nintendo {
        rd_input::ButtonLayout::Nintendo
    } else {
        rd_input::ButtonLayout::Xbox
    });
}

// ---------- Conversions ----------

fn argb(c: rd_theme::Color) -> u32 {
    c.argb()
}

fn gradient(g: &Gradient) -> Vec<u32> {
    g.colors().iter().map(|c| c.argb()).collect()
}

fn prefs_dto(p: &rd_theme::UiPreferences) -> UiPreferences {
    UiPreferences {
        theme: p.theme.clone(),
        theme_mode: match p.theme_mode {
            ThemeMode::System => ThemeModePref::System,
            ThemeMode::Light => ThemeModePref::Light,
            ThemeMode::Dark => ThemeModePref::Dark,
        },
        accent: p.accent.clone(),
        motion_speed: p.motion_speed,
        reduce_motion: match p.reduce_motion {
            ReduceMotion::System => ReduceMotionPref::System,
            ReduceMotion::On => ReduceMotionPref::On,
            ReduceMotion::Off => ReduceMotionPref::Off,
        },
        performance_mode: perf_mode_dto(p.performance_mode),
        button_hints: p.button_hints.map(hints_dto),
        nintendo_layout: p.nintendo_layout,
        page_layouts: p
            .page_layouts
            .iter()
            .map(|(page, layout)| PageLayout {
                page: page.clone(),
                layout: layout.clone(),
            })
            .collect(),
        sounds: p.sounds,
        sound_volume: p.sound_volume,
        language: p.language.clone(),
    }
}

fn prefs_core(p: &UiPreferences) -> rd_theme::UiPreferences {
    rd_theme::UiPreferences {
        theme: p.theme.clone(),
        theme_mode: match p.theme_mode {
            ThemeModePref::System => ThemeMode::System,
            ThemeModePref::Light => ThemeMode::Light,
            ThemeModePref::Dark => ThemeMode::Dark,
        },
        accent: p.accent.clone().filter(|a| !a.trim().is_empty()),
        motion_speed: p.motion_speed,
        reduce_motion: match p.reduce_motion {
            ReduceMotionPref::System => ReduceMotion::System,
            ReduceMotionPref::On => ReduceMotion::On,
            ReduceMotionPref::Off => ReduceMotion::Off,
        },
        performance_mode: match p.performance_mode {
            PerformanceModePref::Auto => PerformanceMode::Auto,
            PerformanceModePref::On => PerformanceMode::On,
            PerformanceModePref::Off => PerformanceMode::Off,
        },
        button_hints: p.button_hints.map(|h| match h {
            ButtonHintsPref::Always => ButtonHints::Always,
            ButtonHintsPref::Contextual => ButtonHints::Contextual,
            ButtonHintsPref::Off => ButtonHints::Off,
        }),
        nintendo_layout: p.nintendo_layout,
        page_layouts: p
            .page_layouts
            .iter()
            .map(|l| (l.page.clone(), l.layout.clone()))
            .collect(),
        sounds: p.sounds,
        sound_volume: p.sound_volume,
        language: p.language.clone().filter(|l| !l.trim().is_empty()),
    }
}

fn perf_mode_dto(m: PerformanceMode) -> PerformanceModePref {
    match m {
        PerformanceMode::Auto => PerformanceModePref::Auto,
        PerformanceMode::On => PerformanceModePref::On,
        PerformanceMode::Off => PerformanceModePref::Off,
    }
}

fn hints_dto(h: ButtonHints) -> ButtonHintsPref {
    match h {
        ButtonHints::Always => ButtonHintsPref::Always,
        ButtonHints::Contextual => ButtonHintsPref::Contextual,
        ButtonHints::Off => ButtonHintsPref::Off,
    }
}

fn swatch(s: &rd_theme::builtin::Swatch) -> ThemeSwatch {
    ThemeSwatch {
        background: argb(s.background),
        surface: argb(s.surface),
        glass_tint: argb(s.glass_tint),
        on_surface: argb(s.on_surface),
        on_surface_muted: argb(s.on_surface_muted),
        accent: gradient(&s.accent),
        on_accent: argb(s.on_accent),
        focus: gradient(&s.focus),
        tile_background: argb(s.tile_background),
        tile_border: argb(s.tile_border),
    }
}

fn tile_shape(s: TileShape) -> TileShapeToken {
    match s {
        TileShape::Squircle => TileShapeToken::Squircle,
        TileShape::Rounded => TileShapeToken::Rounded,
        TileShape::Circle => TileShapeToken::Circle,
        TileShape::Square => TileShapeToken::Square,
    }
}

fn font(f: &rd_theme::tokens::FontTokens) -> FontToken {
    FontToken {
        requested: f.requested.clone(),
        family: f.family.clone(),
        files: f
            .files
            .iter()
            .map(|file| FontFileToken {
                asset: file.asset.clone(),
                weight: file.weight,
            })
            .collect(),
        variable: f.variable,
    }
}

fn spring(s: Spring) -> SpringToken {
    SpringToken {
        damping: s.damping,
        frequency: s.frequency,
    }
}

fn type_style(t: &rd_theme::tokens::TypographyTokens, name: &str) -> TypeStyleToken {
    let fallback = ResolvedStyle {
        size: 14.0,
        weight: 400,
        tracking: 0.0,
        height: None,
    };
    let s = t.style(name).unwrap_or(&fallback);
    TypeStyleToken {
        size: s.size,
        weight: s.weight,
        tracking: s.tracking,
        height: s.height,
    }
}

fn tokens_dto(t: &rd_theme::Tokens) -> ThemeTokens {
    let c = &t.colors;
    let s = &t.surface;
    let ty = &t.typography;
    let m = &t.motion;
    let l = &t.layout;
    ThemeTokens {
        theme_id: t.theme_id.clone(),
        theme_name: t.theme_name.clone(),
        dark: t.mode == Mode::Dark,
        colors: ColorTokens {
            background: argb(c.background),
            wallpaper: gradient(&c.wallpaper),
            wallpaper_glows: gradient(&c.wallpaper_glows),
            surface: argb(c.surface),
            surface_strong: argb(c.surface_strong),
            surface_variant: argb(c.surface_variant),
            on_surface: argb(c.on_surface),
            on_surface_muted: argb(c.on_surface_muted),
            on_surface_faint: argb(c.on_surface_faint),
            accent: gradient(&c.accent),
            on_accent: argb(c.on_accent),
            focus: gradient(&c.focus),
            focus_glow: argb(c.focus_glow),
            favorite: argb(c.favorite),
            success: argb(c.success),
            warning: argb(c.warning),
            error: argb(c.error),
            info: argb(c.info),
            divider: argb(c.divider),
            shadow: argb(c.shadow),
            scrim: argb(c.scrim),
            tile_background: argb(c.tile_background),
            tile_border: argb(c.tile_border),
            on_art: argb(c.on_art),
            art_scrim: argb(c.art_scrim),
        },
        focus_wash: t.focus_wash,
        surface: SurfaceTokens {
            material: match s.material {
                Material::Solid => SurfaceMaterial::Solid,
                Material::Glass => SurfaceMaterial::Glass,
            },
            blur: s.blur,
            refraction: s.refraction,
            tint_mix: s.tint_mix,
            rim_width: s.rim_width,
            sheen: s.sheen,
            radius: s.radius,
            pill_radius: s.pill_radius,
            glass_on_tiles: s.glass_on_tiles,
            fill: argb(s.fill),
            fill_strong: argb(s.fill_strong),
            rim_color: argb(s.rim_color),
            shadow_blur: s.shadow_blur,
            shadow_offset: s.shadow_offset,
        },
        radii: RadiusTokens {
            xs: t.radii.xs,
            sm: t.radii.sm,
            md: t.radii.md,
            lg: t.radii.lg,
            xl: t.radii.xl,
        },
        focus: FocusTokens {
            style: match t.focus.style {
                FocusStyle::Ring => FocusStyleToken::Ring,
                FocusStyle::Corners => FocusStyleToken::Corners,
                FocusStyle::Glow => FocusStyleToken::Glow,
            },
            width: t.focus.width,
            gradient: gradient(&t.focus.gradient),
            glow: argb(t.focus.glow),
            gap: t.focus.gap,
            glow_radius: t.focus.glow_radius,
            scale: t.focus.scale,
        },
        typography: TypographyTokens {
            display: ty.display.as_ref().map(font),
            body: ty.body.as_ref().map(font),
            mono: ty.mono.as_ref().map(font),
            scale: ty.scale,
            display_tight: ty.display_tight,
            display_large: type_style(ty, "display_large"),
            display_medium: type_style(ty, "display_medium"),
            display_small: type_style(ty, "display_small"),
            headline_large: type_style(ty, "headline_large"),
            headline_medium: type_style(ty, "headline_medium"),
            headline_small: type_style(ty, "headline_small"),
            title_large: type_style(ty, "title_large"),
            title_medium: type_style(ty, "title_medium"),
            title_small: type_style(ty, "title_small"),
            body_large: type_style(ty, "body_large"),
            body_medium: type_style(ty, "body_medium"),
            body_small: type_style(ty, "body_small"),
            label_large: type_style(ty, "label_large"),
            label_medium: type_style(ty, "label_medium"),
            label_small: type_style(ty, "label_small"),
        },
        icons: IconTokens {
            set: t.icons.set.clone(),
            style: t.icons.style.clone(),
            stroke: t.icons.stroke,
        },
        motion: MotionTokens {
            fast_ms: m.fast_ms,
            medium_ms: m.medium_ms,
            slow_ms: m.slow_ms,
            hero_ms: m.hero_ms,
            focus: spring(m.focus),
            snappy: spring(m.snappy),
            gentle: spring(m.gentle),
            calm: spring(m.calm),
            speed: m.speed,
            reduce_motion: m.reduce_motion,
        },
        layout: LayoutTokens {
            rows_handheld: l.home_rows.handheld,
            rows_tablet: l.home_rows.tablet,
            rows_desktop: l.home_rows.desktop,
            rows_tv: l.home_rows.tv,
            tile_shape: tile_shape(l.tile_shape),
            tile_corner: l.tile_corner,
            tile_corner_fallback: l.tile_corner_fallback,
            tile_border_width: l.tile_border_width,
            folder_colors: l
                .folder_colors
                .iter()
                .map(|(key, g)| FolderColor {
                    key: key.clone(),
                    colors: gradient(g),
                })
                .collect(),
            hero: match l.hero {
                HeroStyle::Background => HeroStyleToken::Background,
                HeroStyle::Split => HeroStyleToken::Split,
                HeroStyle::None => HeroStyleToken::None,
            },
            page_layouts: l
                .page_layouts
                .iter()
                .map(|(page, layout)| PageLayout {
                    page: page.clone(),
                    layout: layout.clone(),
                })
                .collect(),
            carousel_focus_scale: l.carousel_focus_scale,
            tab_bar_on_top: l.tab_bar == TabBarPosition::Top,
            hints: hints_dto(l.hints),
        },
        sounds: t
            .sounds
            .iter()
            .map(|(event, file)| SoundToken {
                event: event.clone(),
                file: file.clone(),
            })
            .collect(),
        performance_mode: t.performance_mode,
    }
}

fn perf_dto(s: CoreStatus) -> PerformanceStatus {
    PerformanceStatus {
        mode: perf_mode_dto(s.mode),
        auto_engaged: s.auto_engaged,
        effective: s.effective,
        monitoring: s.monitoring,
        benchmark_done: s.benchmark.is_some(),
    }
}

fn benchmark_dto(r: BenchmarkRecord) -> BenchmarkResult {
    BenchmarkResult {
        verdict: match r.verdict {
            CoreVerdict::Smooth => BenchmarkVerdict::Smooth,
            CoreVerdict::SuggestPerformanceMode => BenchmarkVerdict::SuggestPerformanceMode,
            CoreVerdict::Inconclusive => BenchmarkVerdict::Inconclusive,
        },
        frames: r.frames,
        p90_ms: f64::from(r.p90_us) / 1000.0,
        budget_ms: f64::from(r.budget_us) / 1000.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_survive_the_round_trip_through_the_dto() {
        let mut core = rd_theme::UiPreferences {
            theme: "daybreak".into(),
            theme_mode: ThemeMode::Dark,
            accent: Some("sherbet".into()),
            motion_speed: 1.5,
            reduce_motion: ReduceMotion::Off,
            performance_mode: PerformanceMode::On,
            button_hints: Some(ButtonHints::Off),
            nintendo_layout: true,
            sounds: true,
            sound_volume: 0.4,
            language: Some("en".into()),
            ..rd_theme::UiPreferences::default()
        };
        core.page_layouts.insert("games".into(), "carousel".into());
        assert_eq!(prefs_core(&prefs_dto(&core)), core);
        let default = rd_theme::UiPreferences::default();
        assert_eq!(prefs_core(&prefs_dto(&default)), default);
        // An empty accent means "the theme's".
        let mut dto = prefs_dto(&default);
        dto.accent = Some(" ".into());
        assert_eq!(prefs_core(&dto).accent, None);
        // So does an empty language: follow the OS.
        dto.language = Some("".into());
        assert_eq!(prefs_core(&dto).language, None);
    }

    #[test]
    fn tokens_carry_the_default_look() {
        let t = rd_theme::tokens_for(
            rd_theme::default_theme(),
            &rd_theme::UiPreferences::default(),
            Mode::Dark,
            false,
        );
        let dto = tokens_dto(&t);
        assert!(dto.dark);
        assert_eq!(dto.colors.background, 0xFF0D_141A);
        assert_eq!(dto.colors.on_accent, 0xFF03_201D);
        assert_eq!(dto.surface.material, SurfaceMaterial::Glass);
        assert_eq!(dto.surface.fill, 0x990F_1820);
        assert_eq!(dto.motion.medium_ms, 220);
        assert_eq!(dto.focus.scale, 1.08);
        let display = dto.typography.display.as_ref().unwrap();
        assert_eq!(display.family.as_deref(), Some("Sora"));
        assert!(display.variable);
        assert_eq!(dto.surface.pill_radius, 12.0);
        assert_eq!(dto.layout.folder_colors.len(), 4);
        assert_eq!(dto.typography.display_small.weight, 600);
        assert_eq!(dto.typography.body_medium.weight, 400);
        assert_eq!(dto.layout.tile_corner, 0.1);
        assert_eq!(dto.icons.set, "tabler");
        assert_eq!(dto.sounds.len(), 16);
        assert!(dto.layout.page_layouts.iter().any(|l| l.page == "games"));
    }

    #[test]
    fn the_builtin_themes_are_listed() {
        let list = builtin_themes();
        assert_eq!(list[0].id, "frost");
        assert_eq!(list.len(), 13);
        let daybreak = list.iter().find(|t| t.id == "daybreak").unwrap();
        assert_eq!(daybreak.name, "Daybreak");
        assert_eq!(daybreak.tile_shape, TileShapeToken::Squircle);
        assert_eq!(daybreak.light.background, 0xFFFF_F6EE);
        assert!(list.iter().all(|t| !t.description.is_empty()));
    }
}
