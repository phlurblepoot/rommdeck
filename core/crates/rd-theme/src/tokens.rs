//! The tokens the UI draws with: one mode of a [`Theme`], with the user's
//! preferences and performance mode applied. Every rule that turns choices
//! into numbers lives here, so the UI only draws:
//! - colours a theme leaves out are derived from its own ([`derive_colors`]);
//! - radii a theme leaves out are derived from its panel radius ([`radii_for`]);
//! - fonts resolve to RommDeck's bundled files, or none (the platform's
//!   font) when a family is not bundled ([`crate::fonts`]);
//! - the global motion speed scales durations and springs.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::color::{Color, Gradient};
use crate::fonts::{self, FontFile};
use crate::model::{
    ButtonHints, Colors, FocusStyle, FontSpec, GlassColors, HeroStyle, HomeRows, IconSet, Material,
    Mode, Radii, Spring, TabBarPosition, Theme, TileShape, TypeStyle,
};
use crate::prefs::{UiPreferences, clamp_speed};

/// Every colour of one mode, none left to derive.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColorTokens {
    pub background: Color,
    pub wallpaper: Gradient,
    pub wallpaper_glows: Gradient,
    pub surface: Color,
    pub surface_variant: Color,
    pub surface_strong: Color,
    pub on_surface: Color,
    pub on_surface_muted: Color,
    pub on_surface_faint: Color,
    pub accent: Gradient,
    pub on_accent: Color,
    pub focus: Gradient,
    pub focus_glow: Color,
    pub favorite: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub info: Color,
    pub divider: Color,
    pub shadow: Color,
    pub scrim: Color,
    pub tile_background: Color,
    pub tile_border: Color,
    pub on_art: Color,
    pub art_scrim: Color,
}

/// Everything the UI needs to draw one mode.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tokens {
    pub theme_id: String,
    pub theme_name: String,
    pub mode: Mode,
    pub colors: ColorTokens,
    /// How strongly the focused item's colour washes over the wallpaper.
    pub focus_wash: f64,
    pub surface: SurfaceTokens,
    pub radii: Radii,
    pub focus: FocusTokens,
    pub typography: TypographyTokens,
    pub icons: IconSet,
    pub motion: MotionTokens,
    pub layout: LayoutTokens,
    /// Sound files by event name (07 §7.2), in the list's order.
    pub sounds: Vec<(String, Option<String>)>,
    /// Performance mode is on: solid panels, no tilt or video wallpapers.
    pub performance_mode: bool,
}

/// The panel material as drawn. In performance mode it is always solid.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SurfaceTokens {
    pub material: Material,
    /// Backdrop blur sigma; 0 for solid panels.
    pub blur: f64,
    /// Edge refraction strength; 0 for solid panels.
    pub refraction: f64,
    pub tint_mix: f64,
    pub rim_width: f64,
    pub sheen: f64,
    pub radius: f64,
    pub pill_radius: f64,
    pub glass_on_tiles: bool,
    /// A panel's fill: the glass tint, or the opaque surface at
    /// `solid_opacity` for solid panels.
    pub fill: Color,
    /// A dialog's or toast's fill.
    pub fill_strong: Color,
    /// The rim highlight.
    pub rim_color: Color,
    pub shadow_blur: f64,
    pub shadow_offset: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FocusTokens {
    pub style: FocusStyle,
    pub width: f64,
    pub gap: f64,
    /// The focus ring's gradient (the accent choice changes it too).
    pub gradient: Gradient,
    pub glow: Color,
    /// The glow's blur radius.
    pub glow_radius: f64,
    pub scale: f64,
}

/// One style of the type ramp, resolved.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResolvedStyle {
    /// Logical pixels, `scale` applied.
    pub size: f64,
    /// A weight the style's font has.
    pub weight: u16,
    pub tracking: f64,
    pub height: Option<f64>,
}

/// A font role (display, body or mono) as the UI loads and uses it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FontTokens {
    /// The family the theme asks for.
    pub requested: String,
    /// The family to draw with; None when it is not bundled (the platform's
    /// font is used).
    pub family: Option<String>,
    /// The files to load for it.
    pub files: Vec<FontFile>,
    /// A variable font: the UI sets the weight axis itself.
    pub variable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TypographyTokens {
    pub display: Option<FontTokens>,
    pub body: Option<FontTokens>,
    pub mono: Option<FontTokens>,
    pub scale: f64,
    /// Display text in tight spots is scaled by this (very wide families).
    pub display_tight: f64,
    /// By name, in ramp order ([`crate::model::TypeStyles::named`]).
    pub styles: Vec<(String, ResolvedStyle)>,
}

impl TypographyTokens {
    pub fn style(&self, name: &str) -> Option<&ResolvedStyle> {
        self.styles.iter().find(|(n, _)| n == name).map(|(_, s)| s)
    }
}

/// Motion with the preset, overrides and global speed applied (05 §5.8).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MotionTokens {
    pub fast_ms: u32,
    pub medium_ms: u32,
    pub slow_ms: u32,
    pub hero_ms: u32,
    /// The focus scale's spring.
    pub focus: Spring,
    pub snappy: Spring,
    pub gentle: Spring,
    pub calm: Spring,
    /// The global speed these values already include.
    pub speed: f64,
    /// Some when the user forced reduce motion on or off; None follows the OS.
    pub reduce_motion: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutTokens {
    pub home_rows: HomeRows,
    pub tile_shape: TileShape,
    /// Corner radius as a fraction of one grid cell's side.
    pub tile_corner: f64,
    /// The circular corner to use where continuous ones cannot be drawn.
    pub tile_corner_fallback: f64,
    pub tile_border_width: f64,
    pub hero: HeroStyle,
    pub folder_colors: BTreeMap<String, Gradient>,
    /// The layout of each library page: the theme's default unless the user
    /// chose one (`UiPreferences::page_layouts`, which may name more pages).
    pub page_layouts: BTreeMap<String, String>,
    pub carousel_focus_scale: f64,
    pub tab_bar: TabBarPosition,
    pub hints: ButtonHints,
}

/// A duration at `speed` (2× halves it).
pub fn scaled_ms(ms: u32, speed: f64) -> u32 {
    (f64::from(ms) / clamp_speed(speed)).round() as u32
}

/// A spring at `speed`: time runs `speed` times faster, so the natural
/// frequency is multiplied; the damping ratio (the shape) is unchanged.
pub fn scaled_spring(spring: Spring, speed: f64) -> Spring {
    Spring {
        damping: spring.damping,
        frequency: spring.frequency * clamp_speed(speed),
    }
}

/// A tile's corner as a fraction of a cell's side: the theme's, or fully
/// round for circles.
pub fn tile_corner(shape: TileShape, corner: f64) -> f64 {
    match shape {
        TileShape::Circle => 0.5,
        TileShape::Squircle | TileShape::Rounded | TileShape::Square => corner.clamp(0.0, 0.5),
    }
}

fn half_step(v: f64) -> f64 {
    (v * 2.0).round() / 2.0
}

/// The radius scale of a theme that does not give one: proportions of its
/// panel radius, so crisp looks stay crisp and soft looks stay soft.
pub fn radii_for(panel: f64) -> Radii {
    Radii {
        xs: half_step(panel * 0.25),
        sm: half_step(panel * 0.4),
        md: half_step(panel * 0.6),
        lg: half_step(panel * 0.75),
        xl: half_step(panel),
    }
}

/// Every colour of one mode, deriving those the theme leaves out:
/// - `wallpaper`: the background, tinted 5–6% towards the accent's first
///   colour at the top and 8–10% towards its last at the bottom;
/// - `wallpaper_glows`: the accent's first and last colours, faint;
/// - `surface_strong`: the glass tint at 92%;
/// - `on_surface_faint`: `on_surface_muted`, 40% of the way to the background;
/// - `favorite`: `error`; `info`: the accent's first colour.
pub fn derive_colors(c: &Colors, glass: &GlassColors, mode: Mode) -> ColorTokens {
    let dark = mode == Mode::Dark;
    let (first, last) = (c.accent.primary(), c.accent.last());
    ColorTokens {
        background: c.background,
        wallpaper: c.wallpaper.clone().unwrap_or_else(|| {
            Gradient(vec![
                c.background.mix(first, if dark { 0.06 } else { 0.05 }),
                c.background.mix(last, if dark { 0.08 } else { 0.10 }),
            ])
        }),
        wallpaper_glows: c.wallpaper_glows.clone().unwrap_or_else(|| {
            Gradient(vec![
                first.with_opacity(if dark { 0.28 } else { 0.22 }),
                last.with_opacity(if dark { 0.18 } else { 0.16 }),
            ])
        }),
        surface: c.surface,
        surface_variant: c.surface_variant,
        surface_strong: c
            .surface_strong
            .unwrap_or_else(|| glass.tint.with_opacity(0.92)),
        on_surface: c.on_surface,
        on_surface_muted: c.on_surface_muted,
        on_surface_faint: c
            .on_surface_faint
            .unwrap_or_else(|| c.on_surface_muted.mix(c.background, 0.4)),
        accent: c.accent.clone(),
        on_accent: c.on_accent,
        focus: c.focus.clone(),
        focus_glow: c.focus_glow,
        favorite: c.favorite.unwrap_or(c.error),
        success: c.success,
        warning: c.warning,
        error: c.error,
        info: c.info.unwrap_or(first),
        divider: c.divider,
        shadow: c.shadow,
        scrim: c.scrim,
        tile_background: c.tile_background,
        tile_border: c.tile_border,
        on_art: c.on_art,
        art_scrim: c.art_scrim,
    }
}

/// A font role: the bundled family and files, or none.
fn font_tokens(spec: &FontSpec) -> FontTokens {
    match fonts::bundled(&spec.family) {
        Some(info) => FontTokens {
            requested: spec.family.clone(),
            family: Some(spec.family.clone()),
            files: info.files.clone(),
            variable: info.variable(),
        },
        None => FontTokens {
            requested: spec.family.clone(),
            family: None,
            files: Vec::new(),
            variable: false,
        },
    }
}

/// The weight a style draws with: its own, else its group's (display and
/// headline styles prefer the display font's `use_weight`), snapped to the
/// nearest weight the theme uses and the bundled font has.
fn style_weight(name: &str, style: &TypeStyle, theme: &Theme) -> u16 {
    let ty = &theme.look.typography;
    let display_role = name.starts_with("display") || name.starts_with("headline");
    let spec = if display_role {
        ty.display.as_ref()
    } else {
        ty.body.as_ref()
    };
    let wanted = style.weight.unwrap_or_else(|| {
        spec.and_then(|s| s.use_weight)
            .filter(|_| display_role)
            .unwrap_or_else(|| ty.weights.for_style(name))
    });
    let Some(spec) = spec else { return wanted };
    let available = match fonts::bundled(&spec.family) {
        Some(info) => info.available(&spec.weights),
        None => spec.weights.clone(),
    };
    fonts::nearest_weight(&available, wanted)
}

fn mode_look(theme: &Theme, mode: Mode) -> &crate::model::ModeLook {
    match mode {
        Mode::Light => &theme.look.modes.light,
        Mode::Dark => &theme.look.modes.dark,
    }
}

/// The tokens for `mode`, with `prefs` and performance mode applied.
pub fn resolve(theme: &Theme, prefs: &UiPreferences, mode: Mode, performance: bool) -> Tokens {
    let look = &theme.look;
    let ml = mode_look(theme, mode);
    let mut raw = ml.colors.clone();
    let accent_theme = prefs
        .accent
        .as_deref()
        .and_then(crate::builtin::theme)
        .filter(|other| other.id != theme.id);
    if let Some(other) = accent_theme {
        // Another theme's accent for the same mode: its fills, the text on
        // them, the focus ring and its glow travel together.
        let o = &mode_look(other, mode).colors;
        raw.accent = o.accent.clone();
        raw.on_accent = o.on_accent;
        raw.focus = o.focus.clone();
        raw.focus_glow = o.focus_glow;
        raw.info = o.info;
    }
    let colors = derive_colors(&raw, &ml.glass, mode);

    let s = &look.surface;
    let glass = s.material == Material::Glass && !performance;
    let surface = SurfaceTokens {
        material: if glass {
            Material::Glass
        } else {
            Material::Solid
        },
        blur: if glass { s.blur } else { 0.0 },
        refraction: if glass { s.refraction } else { 0.0 },
        tint_mix: s.tint_mix,
        rim_width: s.rim_width,
        sheen: s.sheen,
        radius: s.radius,
        pill_radius: s.pill_radius,
        glass_on_tiles: glass && s.glass_on_tiles,
        // Without a blur behind it a panel needs a denser fill to be legible.
        fill: if glass {
            ml.glass.tint
        } else {
            colors.surface.with_opacity(s.solid_opacity)
        },
        fill_strong: if glass {
            colors.surface_strong
        } else {
            colors.surface
        },
        rim_color: ml.glass.rim,
        shadow_blur: s.elevation.blur,
        shadow_offset: s.elevation.offset,
    };

    let focus = FocusTokens {
        style: look.focus.style,
        width: look.focus.width,
        gap: look.focus.gap,
        gradient: colors.focus.clone(),
        glow: colors.focus_glow,
        glow_radius: look.focus.glow,
        scale: look.focus.scale,
    };

    let ty = &look.typography;
    let display = ty.display.as_ref().map(font_tokens);
    let typography = TypographyTokens {
        display_tight: display
            .as_ref()
            .and_then(|d| d.family.as_deref())
            .and_then(fonts::bundled)
            .map_or(1.0, |f| f.tight_scale),
        display,
        body: ty.body.as_ref().map(font_tokens),
        mono: ty.mono.as_ref().map(font_tokens),
        scale: ty.scale,
        styles: ty
            .styles
            .named()
            .iter()
            .map(|(name, style)| {
                let resolved = ResolvedStyle {
                    size: style.size * ty.scale,
                    weight: style_weight(name, style, theme),
                    tracking: style.tracking,
                    height: style.height,
                };
                ((*name).to_owned(), resolved)
            })
            .collect(),
    };

    let m = &look.motion;
    let preset = m.presets.get(m.preset);
    let o = &m.overrides;
    let speed = clamp_speed(prefs.motion_speed);
    let focus_spring = *m.springs.get(o.focus.unwrap_or(preset.focus));
    let motion = MotionTokens {
        fast_ms: scaled_ms(o.fast.unwrap_or(preset.fast), speed),
        medium_ms: scaled_ms(o.medium.unwrap_or(preset.medium), speed),
        slow_ms: scaled_ms(o.slow.unwrap_or(preset.slow), speed),
        hero_ms: scaled_ms(o.hero.unwrap_or(preset.hero), speed),
        focus: scaled_spring(focus_spring, speed),
        snappy: scaled_spring(m.springs.snappy, speed),
        gentle: scaled_spring(m.springs.gentle, speed),
        calm: scaled_spring(m.springs.calm, speed),
        speed,
        reduce_motion: prefs.reduce_motion.forced(),
    };

    let l = &theme.layout;
    let mut page_layouts = BTreeMap::from([
        ("platforms".to_owned(), l.library.platforms.clone()),
        ("games".to_owned(), l.library.games.clone()),
    ]);
    page_layouts.extend(prefs.page_layouts.clone());
    let corner = tile_corner(l.home.tile_shape, l.home.tile_corner);
    let layout = LayoutTokens {
        home_rows: l.home.rows.clone(),
        tile_shape: l.home.tile_shape,
        tile_corner: corner,
        tile_corner_fallback: l.home.tile_corner_fallback_circular.unwrap_or(corner),
        tile_border_width: l.home.tile_border_width,
        hero: l.home.hero,
        folder_colors: l.folder_colors.clone(),
        page_layouts,
        carousel_focus_scale: l.carousel_focus_scale,
        tab_bar: l.tab_bar,
        hints: prefs.button_hints.unwrap_or(l.hints),
    };

    Tokens {
        theme_id: theme.id.clone(),
        theme_name: theme.name.clone(),
        mode,
        colors,
        focus_wash: ml.focus_wash,
        surface,
        radii: look.radii.clone().unwrap_or_else(|| radii_for(s.radius)),
        focus,
        typography,
        icons: look.icons.clone(),
        motion,
        layout,
        sounds: theme
            .sounds
            .named()
            .iter()
            .map(|(name, file)| ((*name).to_owned(), file.map(str::to_owned)))
            .collect(),
        performance_mode: performance,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin;
    use crate::model::{MotionPreset, SpringName};
    use crate::prefs::ReduceMotion;

    fn theme(id: &str) -> &'static Theme {
        builtin::theme(id).unwrap()
    }

    fn tokens(prefs: &UiPreferences, mode: Mode, performance: bool) -> Tokens {
        resolve(theme("frost"), prefs, mode, performance)
    }

    fn light(id: &str) -> Tokens {
        resolve(theme(id), &UiPreferences::default(), Mode::Light, false)
    }

    #[test]
    fn defaults_match_the_design() {
        let t = tokens(&UiPreferences::default(), Mode::Light, false);
        // 05 §5.8
        assert_eq!(
            (t.motion.fast_ms, t.motion.medium_ms, t.motion.slow_ms),
            (120, 220, 360)
        );
        assert_eq!(t.motion.hero_ms, 400);
        assert_eq!(
            t.motion.focus,
            Spring {
                damping: 0.75,
                frequency: 10.0
            }
        );
        assert_eq!(t.motion.gentle.damping, 1.0);
        assert_eq!(
            t.motion.calm,
            Spring {
                damping: 1.0,
                frequency: 6.5
            }
        );
        assert_eq!(t.motion.reduce_motion, None);
        assert_eq!(t.focus.scale, 1.08);
        assert_eq!(t.surface.material, Material::Glass);
        assert_eq!(t.layout.hints, ButtonHints::Contextual);
        assert_eq!(t.layout.page_layouts["games"], "grid");
        assert_eq!(t.sounds.len(), 16);
        // RommDeck's own sound for every event (app/assets/sounds/<event>.wav).
        for (event, file) in &t.sounds {
            assert_eq!(file.as_deref(), Some(format!("{event}.wav").as_str()));
        }
        assert_eq!(t.typography.styles.len(), 15);
    }

    #[test]
    fn frost_is_the_style_board_s_frost() {
        let l = tokens(&UiPreferences::default(), Mode::Light, false);
        let d = tokens(&UiPreferences::default(), Mode::Dark, false);
        // (token, light, dark, expected light, expected dark)
        let table = [
            (
                "background",
                l.colors.background,
                d.colors.background,
                0xFFEC_F2F5,
                0xFF0D_141A,
            ),
            (
                "on_accent",
                l.colors.on_accent,
                d.colors.on_accent,
                0xFFFF_FFFF,
                0xFF03_201D,
            ),
            (
                "success",
                l.colors.success,
                d.colors.success,
                0xFF16_7A4C,
                0xFF4A_CF95,
            ),
            (
                "glass tint",
                l.surface.fill,
                d.surface.fill,
                0x9EF4_F8FA,
                0x990F_1820,
            ),
            (
                "rim",
                l.surface.rim_color,
                d.surface.rim_color,
                0xB2FF_FFFF,
                0x24CF_EFF7,
            ),
            ("glow", l.focus.glow, d.focus.glow, 0x6622_C9B4, 0x732C_C9B6),
            (
                "divider",
                l.colors.divider,
                d.colors.divider,
                0xFFD6_E0E7,
                0xFF24_323D,
            ),
        ];
        for (name, lv, dv, el, ed) in table {
            assert_eq!(lv, Color(el), "light {name}");
            assert_eq!(dv, Color(ed), "dark {name}");
        }
        assert_eq!(l.surface.blur, 32.0);
        assert_eq!(l.surface.refraction, 0.15);
        assert_eq!(l.surface.radius, 16.0);
        assert_eq!(l.surface.pill_radius, 12.0);
        assert_eq!(
            (l.focus.width, l.focus.gap, l.focus.glow_radius),
            (2.5, 2.5, 14.0)
        );
        assert_eq!(l.layout.tile_shape, TileShape::Square);
        assert_eq!(l.layout.tile_corner, 0.1);
        assert_eq!(l.layout.tile_border_width, 1.0);
        let display = l.typography.display.as_ref().unwrap();
        assert_eq!(display.family.as_deref(), Some("Sora"));
        assert!(display.variable);
        let body = l.typography.body.as_ref().unwrap();
        assert_eq!(body.family.as_deref(), Some("Atkinson Hyperlegible"));
        assert_eq!(body.files.len(), 2);
        assert_eq!(l.typography.style("display_small").unwrap().weight, 600);
        assert_eq!(l.typography.style("body_medium").unwrap().weight, 400);
        assert_eq!(l.typography.style("label_large").unwrap().weight, 700);
        assert_eq!(l.icons.set, "tabler");
        assert_eq!(l.layout.folder_colors.len(), 4);
    }

    #[test]
    fn missing_colours_are_derived_from_the_theme() {
        for info in builtin::themes() {
            let t = theme(&info.id);
            for mode in [Mode::Light, Mode::Dark] {
                let ml = mode_look(t, mode);
                let c = derive_colors(&ml.colors, &ml.glass, mode);
                let id = &info.id;
                assert_eq!(
                    c.favorite,
                    ml.colors.favorite.unwrap_or(ml.colors.error),
                    "{id}"
                );
                assert_eq!(
                    c.info,
                    ml.colors.info.unwrap_or(ml.colors.accent.primary()),
                    "{id}"
                );
                assert_eq!(c.surface_strong.alpha(), 235, "{id} {mode:?}");
                assert_eq!(c.wallpaper.colors().len(), 2, "{id}");
                // Faint text sits between muted text and the background.
                let to_bg = |x: Color| x.contrast(c.background);
                assert!(
                    to_bg(c.on_surface_faint) < to_bg(c.on_surface_muted),
                    "{id} {mode:?}"
                );
                assert!(to_bg(c.on_surface_faint) > 1.2, "{id} {mode:?}");
            }
        }
    }

    #[test]
    fn radii_follow_the_panel_radius_unless_given() {
        // (panel, xs, md, xl)
        let table = [
            (16.0, 4.0, 9.5, 16.0),
            (28.0, 7.0, 17.0, 28.0),
            (24.0, 6.0, 14.5, 24.0),
        ];
        for (panel, xs, md, xl) in table {
            let r = radii_for(panel);
            assert_eq!((r.xs, r.md, r.xl), (xs, md, xl), "{panel}");
        }
        assert_eq!(light("daybreak").radii.xl, 28.0);
    }

    #[test]
    fn speed_scales_durations_and_springs() {
        // (speed, medium ms, snappy frequency)
        let table = [
            (1.0, 220, 10.0),
            (2.0, 110, 20.0),
            (0.5, 440, 5.0),
            (4.0, 110, 20.0),
        ];
        for (speed, medium, freq) in table {
            let prefs = UiPreferences {
                motion_speed: speed,
                ..UiPreferences::default()
            };
            let m = tokens(&prefs, Mode::Light, false).motion;
            assert_eq!(m.medium_ms, medium, "speed {speed}");
            assert_eq!(m.snappy.frequency, freq, "speed {speed}");
            assert_eq!(m.snappy.damping, 0.75, "the shape stays");
        }
    }

    #[test]
    fn presets_and_overrides() {
        let mut t = theme("frost").clone();
        t.look.motion.preset = MotionPreset::Calm;
        let calm = resolve(&t, &UiPreferences::default(), Mode::Light, false).motion;
        assert!(calm.medium_ms > 220);
        assert_eq!(
            calm.focus,
            Spring {
                damping: 1.0,
                frequency: 6.5
            }
        );
        t.look.motion.overrides.medium = Some(200);
        t.look.motion.overrides.focus = Some(SpringName::Snappy);
        let m = resolve(&t, &UiPreferences::default(), Mode::Light, false).motion;
        assert_eq!(m.medium_ms, 200);
        assert_eq!(m.fast_ms, calm.fast_ms);
        assert_eq!(m.focus.damping, 0.75);
        // A look the style board marked calm.
        assert_eq!(light("amber").motion.focus.frequency, 6.5);
    }

    #[test]
    fn performance_mode_draws_solid_panels() {
        let prefs = UiPreferences::default();
        for info in builtin::themes() {
            let t = theme(&info.id);
            for mode in [Mode::Light, Mode::Dark] {
                let glass = resolve(t, &prefs, mode, false).surface;
                let solid = resolve(t, &prefs, mode, true).surface;
                let id = &info.id;
                assert_eq!(solid.material, Material::Solid);
                assert_eq!((solid.blur, solid.refraction), (0.0, 0.0));
                assert!(!solid.glass_on_tiles);
                assert!(solid.fill.alpha() >= glass.fill.alpha(), "{id} {mode:?}");
                assert_eq!(solid.fill.alpha(), 240, "{id} {mode:?}: 94%");
            }
        }
    }

    #[test]
    fn accent_from_another_theme_follows_the_mode() {
        let prefs = UiPreferences {
            accent: Some("sherbet".into()),
            ..UiPreferences::default()
        };
        for mode in [Mode::Light, Mode::Dark] {
            let base = tokens(&UiPreferences::default(), mode, false);
            let t = tokens(&prefs, mode, false);
            let s = &mode_look(theme("sherbet"), mode).colors;
            assert_eq!(t.colors.accent, s.accent, "{mode:?}");
            assert_eq!(t.colors.on_accent, s.on_accent, "{mode:?}");
            assert_eq!(t.focus.gradient, s.focus, "{mode:?}");
            assert_eq!(t.focus.glow, s.focus_glow, "{mode:?}");
            assert_eq!(t.colors.background, base.colors.background, "{mode:?}");
        }
        // An unknown accent is ignored.
        let odd = UiPreferences {
            accent: Some("aurora".into()),
            ..UiPreferences::default()
        };
        assert_eq!(
            tokens(&odd, Mode::Light, false).colors.accent,
            tokens(&UiPreferences::default(), Mode::Light, false)
                .colors
                .accent
        );
    }

    #[test]
    fn user_choices_win_over_theme_layout() {
        let mut prefs = UiPreferences {
            button_hints: Some(ButtonHints::Off),
            reduce_motion: ReduceMotion::On,
            ..UiPreferences::default()
        };
        prefs.page_layouts.insert("games".into(), "carousel".into());
        prefs
            .page_layouts
            .insert("games/snes".into(), "list".into());
        let t = tokens(&prefs, Mode::Light, false);
        assert_eq!(t.layout.hints, ButtonHints::Off);
        assert_eq!(t.layout.page_layouts["games"], "carousel");
        assert_eq!(t.layout.page_layouts["games/snes"], "list");
        assert_eq!(t.layout.page_layouts["platforms"], "grid");
        assert_eq!(t.motion.reduce_motion, Some(true));
    }

    #[test]
    fn tile_corners_follow_the_shape() {
        // (shape, theme corner, used)
        let table = [
            (TileShape::Squircle, 0.4, 0.4),
            (TileShape::Rounded, 0.22, 0.22),
            (TileShape::Rounded, 0.9, 0.5),
            (TileShape::Square, 0.1, 0.1),
            (TileShape::Circle, 0.1, 0.5),
        ];
        for (shape, corner, used) in table {
            assert_eq!(tile_corner(shape, corner), used, "{shape:?} {corner}");
        }
        let daybreak = light("daybreak");
        assert_eq!(daybreak.layout.tile_corner, 0.4);
        assert_eq!(daybreak.layout.tile_corner_fallback, 0.24);
        assert_eq!(light("mochi").layout.tile_corner, 0.5);
    }

    #[test]
    fn fonts_resolve_to_bundled_files_or_the_platform_font() {
        // (theme, display family drawn, body family drawn, headline weight)
        let table = [
            ("frost", Some("Sora"), Some("Atkinson Hyperlegible"), 600),
            ("daybreak", Some("Fredoka"), Some("Figtree"), 600),
            ("sherbet", Some("Unbounded"), Some("Plus Jakarta Sans"), 700),
            ("beacon", Some("Lexend"), Some("Inclusive Sans"), 700),
            ("folio", Some("Fraunces"), Some("Instrument Sans"), 600),
            ("marquee", Some("Bungee"), Some("Chivo"), 400),
            ("amber", Some("VT323"), Some("IBM Plex Sans"), 400),
            ("moss", Some("Young Serif"), Some("Karla"), 400),
            ("afterglow", Some("Orbitron"), Some("Exo 2"), 700),
            ("lagoon", Some("Baloo 2"), Some("Mulish"), 700),
            ("mochi", Some("Coiny"), Some("Quicksand"), 400),
            ("graphite", Some("Space Grotesk"), Some("Geist"), 600),
            ("gumball", Some("Lilita One"), Some("Rubik"), 400),
        ];
        for (id, display, body, weight) in table {
            let t = light(id);
            let ty = &t.typography;
            assert_eq!(
                ty.display.as_ref().unwrap().family.as_deref(),
                display,
                "{id}"
            );
            assert_eq!(ty.body.as_ref().unwrap().family.as_deref(), body, "{id}");
            assert_eq!(ty.style("headline_small").unwrap().weight, weight, "{id}");
        }
        assert_eq!(light("sherbet").typography.display_tight, 0.84);
        assert_eq!(light("frost").typography.display_tight, 1.0);
        // A family RommDeck does not bundle draws with the platform's font.
        let mut t = theme("frost").clone();
        t.look.typography.display.as_mut().unwrap().family = "Comic Sans".into();
        let r = resolve(&t, &UiPreferences::default(), Mode::Light, false);
        let display = r.typography.display.as_ref().unwrap();
        assert_eq!((display.family.as_deref(), display.files.len()), (None, 0));
        assert_eq!(display.requested, "Comic Sans");
        assert_eq!(r.typography.display_tight, 1.0);
    }

    #[test]
    fn typography_scale_and_weights() {
        let mut t = theme("frost").clone();
        t.look.typography.scale = 1.25;
        t.look.typography.styles.title_large.weight = Some(500);
        let r = resolve(&t, &UiPreferences::default(), Mode::Light, false);
        let body = r.typography.style("body_medium").unwrap();
        assert_eq!(body.size, t.look.typography.styles.body_medium.size * 1.25);
        // Atkinson Hyperlegible is bundled at 400 and 700 only.
        assert_eq!(r.typography.style("title_large").unwrap().weight, 400);
        assert_eq!(r.typography.style("title_medium").unwrap().weight, 700);
    }
}
