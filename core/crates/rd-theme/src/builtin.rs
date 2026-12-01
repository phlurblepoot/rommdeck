//! RommDeck's built-in themes: the 13 looks the owner chose
//! (`docs/design/looks/`, roadmap §9.6 item 1). Each is the style board's
//! `theme.json`, unchanged, in `themes/builtin/<id>.json`, embedded at build
//! time and laid over the defaults (`themes/defaults.json`) like any theme.
//! The file name is the theme's id in preferences. Adding a look is adding
//! a file; its fonts are bundled separately (`themes/fonts.json`), and until
//! they are it draws with the platform's font.

use std::sync::OnceLock;

use crate::color::{Color, Gradient};
use crate::merge;
use crate::model::{Mode, Theme, TileShape};

include!(concat!(env!("OUT_DIR"), "/builtin_themes.rs"));

/// The theme a new install uses, and the fallback for an unknown id.
pub const DEFAULT_THEME_ID: &str = "frost";

/// A few colours of one mode, for the theme picker's preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swatch {
    pub background: Color,
    pub surface: Color,
    pub glass_tint: Color,
    pub on_surface: Color,
    pub on_surface_muted: Color,
    pub accent: Gradient,
    pub on_accent: Color,
    pub focus: Gradient,
    pub tile_background: Color,
    pub tile_border: Color,
}

/// A built-in theme as Settings lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeInfo {
    /// The preference value ("frost").
    pub id: String,
    pub name: String,
    /// One line.
    pub description: String,
    pub light: Swatch,
    pub dark: Swatch,
    /// The display family the look asks for, and whether it is bundled.
    pub display_family: String,
    pub display_bundled: bool,
    pub tile_shape: TileShape,
    pub tile_corner: f64,
    pub panel_radius: f64,
}

struct Builtin {
    info: ThemeInfo,
    theme: Theme,
}

fn swatch(theme: &Theme, mode: Mode) -> Swatch {
    let ml = match mode {
        Mode::Light => &theme.look.modes.light,
        Mode::Dark => &theme.look.modes.dark,
    };
    let c = crate::tokens::derive_colors(&ml.colors, &ml.glass, mode);
    Swatch {
        background: c.background,
        surface: c.surface,
        glass_tint: ml.glass.tint,
        on_surface: c.on_surface,
        on_surface_muted: c.on_surface_muted,
        accent: c.accent,
        on_accent: c.on_accent,
        focus: c.focus,
        tile_background: c.tile_background,
        tile_border: c.tile_border,
    }
}

fn all() -> &'static [Builtin] {
    static ALL: OnceLock<Vec<Builtin>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut themes: Vec<Builtin> = FILES
            .iter()
            .map(|(stem, json)| {
                let value = serde_json::from_str(json)
                    .unwrap_or_else(|e| panic!("built-in theme {stem} is not JSON: {e}"));
                let theme = merge::overlay(crate::defaults_json(), &value).theme;
                let display = theme.look.typography.display.as_ref();
                let display_family = display.map(|d| d.family.clone()).unwrap_or_default();
                let info = ThemeInfo {
                    id: (*stem).to_owned(),
                    name: theme.name.clone(),
                    description: theme.description.clone().unwrap_or_default(),
                    light: swatch(&theme, Mode::Light),
                    dark: swatch(&theme, Mode::Dark),
                    display_bundled: crate::fonts::bundled(&display_family).is_some(),
                    display_family,
                    tile_shape: theme.layout.home.tile_shape,
                    tile_corner: crate::tokens::tile_corner(
                        theme.layout.home.tile_shape,
                        theme.layout.home.tile_corner,
                    ),
                    panel_radius: theme.look.surface.radius,
                };
                Builtin { info, theme }
            })
            .collect();
        // The default first, then by name.
        themes.sort_by(|a, b| {
            (a.info.id != DEFAULT_THEME_ID, &a.info.name)
                .cmp(&(b.info.id != DEFAULT_THEME_ID, &b.info.name))
        });
        themes
    })
}

/// Every built-in theme: the default first, then by name.
pub fn themes() -> Vec<ThemeInfo> {
    all().iter().map(|b| b.info.clone()).collect()
}

pub fn is_builtin(id: &str) -> bool {
    all().iter().any(|b| b.info.id == id)
}

/// The built-in theme `id`, laid over the defaults.
pub fn theme(id: &str) -> Option<&'static Theme> {
    all().iter().find(|b| b.info.id == id).map(|b| &b.theme)
}

/// The built-in theme `id`, or the default theme when there is none.
pub fn theme_or_default(id: &str) -> &'static Theme {
    theme(id).unwrap_or_else(|| theme(DEFAULT_THEME_ID).expect("the default theme is built in"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::Value;

    use super::*;

    /// The design records the embedded themes come from.
    fn looks_dir() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/design/looks")
    }

    #[test]
    fn the_embedded_themes_are_the_design_records() {
        // Every look in docs/design/looks is built in, with the same values.
        let mut records = Vec::new();
        for entry in std::fs::read_dir(looks_dir()).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "json") {
                records.push(path);
            }
        }
        records.sort();
        assert_eq!(records.len(), FILES.len(), "one built-in theme per look");
        for path in records {
            let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
            let (_, embedded) = FILES
                .iter()
                .find(|(s, _)| *s == stem)
                .unwrap_or_else(|| panic!("{stem} is not built in"));
            let record: Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let embedded: Value = serde_json::from_str(embedded).unwrap();
            assert_eq!(
                embedded, record,
                "{stem} differs from docs/design/looks/{stem}.json"
            );
        }
    }

    #[test]
    fn every_builtin_theme_loads_cleanly() {
        assert_eq!(FILES.len(), 13);
        for (stem, json) in FILES {
            let r = crate::resolve_theme(json).unwrap();
            assert!(r.warnings.is_empty(), "{stem}: {:?}", r.warnings);
            assert!(!r.theme.name.is_empty(), "{stem}");
            let description = r.theme.description.as_deref().unwrap_or("");
            assert!(
                !description.is_empty() && !description.contains('\n'),
                "{stem}: needs a one-line description"
            );
            assert!(
                r.theme.license.is_some(),
                "{stem}: a theme declares a licence (07 §7.3)"
            );
        }
    }

    #[test]
    fn the_registry_lists_the_default_first() {
        let list = themes();
        assert_eq!(list.len(), 13);
        assert_eq!(list[0].id, DEFAULT_THEME_ID);
        assert_eq!(
            theme(DEFAULT_THEME_ID).unwrap().status.as_deref(),
            Some("default")
        );
        let names: Vec<&str> = list[1..].iter().map(|t| t.name.as_str()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        for id in ["frost", "daybreak", "sherbet", "beacon", "mochi", "gumball"] {
            assert!(is_builtin(id), "{id}");
        }
        assert!(!is_builtin("aurora"));
        assert_eq!(theme_or_default("aurora").name, "Frost");
    }

    #[test]
    fn text_meets_wcag_aa_in_every_look() {
        // Text, muted text, text on the accent and the status colours, on
        // the backgrounds they are drawn on: at least 4.5:1 (WCAG 2 AA).
        for info in themes() {
            let t = theme(&info.id).unwrap();
            for (mode, ml) in [("light", &t.look.modes.light), ("dark", &t.look.modes.dark)] {
                let c = &ml.colors;
                let id = &info.id;
                let pairs = [
                    ("on_surface", c.on_surface, c.background),
                    ("on_surface on surface", c.on_surface, c.surface),
                    ("on_surface_muted", c.on_surface_muted, c.background),
                    ("on_accent", c.on_accent, c.accent.primary()),
                    // Status colours are text on cards and panels.
                    ("success on surface", c.success, c.surface),
                    ("warning on surface", c.warning, c.surface),
                    ("error on surface", c.error, c.surface),
                ];
                for (name, fg, bg) in pairs {
                    let ratio = fg.contrast(bg);
                    assert!(ratio >= 4.5, "{id} {mode}: {name} is {ratio:.2}:1");
                }
                // The style board measured its own pairs (on glass); they
                // are AA too.
                if let Some(x) = ml.contrast.as_ref() {
                    for (name, ratio) in [
                        ("text", x.text),
                        ("muted", x.muted),
                        ("on_accent", x.on_accent),
                        ("semantic", x.semantic),
                    ] {
                        if let Some(ratio) = ratio {
                            assert!(ratio >= 4.5, "{id} {mode}: the board's {name} is {ratio}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_style_board_values_reach_the_first_three() {
        use crate::color::Color;
        // (theme, light background, light success, dark accent start, blur,
        //  panel radius, tile shape, corner, display font)
        let table = [
            (
                "frost",
                0xFFEC_F2F5,
                0xFF16_7A4C,
                0xFF2C_C9B6,
                32.0,
                16.0,
                TileShape::Square,
                0.10,
                "Sora",
            ),
            (
                "daybreak",
                0xFFFF_F6EE,
                0xFF17_855A,
                0xFFFF_B27A,
                24.0,
                28.0,
                TileShape::Squircle,
                0.40,
                "Fredoka",
            ),
            (
                "sherbet",
                0xFFF6_FBEC,
                0xFF0B_8552,
                0xFFA8_F04C,
                16.0,
                24.0,
                TileShape::Rounded,
                0.22,
                "Unbounded",
            ),
        ];
        for (id, bg, success, accent, blur, radius, shape, corner, display) in table {
            let t = theme(id).unwrap();
            assert_eq!(t.look.modes.light.colors.background, Color(bg), "{id}");
            assert_eq!(t.look.modes.light.colors.success, Color(success), "{id}");
            assert_eq!(
                t.look.modes.dark.colors.accent.primary(),
                Color(accent),
                "{id}"
            );
            assert_eq!(t.look.surface.blur, blur, "{id}");
            assert_eq!(t.look.surface.radius, radius, "{id}");
            assert_eq!(t.layout.home.tile_shape, shape, "{id}");
            assert_eq!(t.layout.home.tile_corner, corner, "{id}");
            assert_eq!(
                t.look.typography.display.as_ref().unwrap().family,
                display,
                "{id}"
            );
        }
        let info = themes().into_iter().find(|t| t.id == "daybreak").unwrap();
        assert!(info.display_bundled);
        assert_eq!(info.light.background, Color(0xFFFF_F6EE));
        for info in themes() {
            assert!(
                info.display_bundled,
                "{}: {} is not bundled",
                info.id, info.display_family
            );
        }
    }
}
