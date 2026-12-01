//! Laying a theme over RommDeck's defaults (design 07 §7.3: anything a theme
//! leaves out keeps the default).
//!
//! The defaults file lists every token, so it doubles as the schema:
//! - a key the defaults do not have is unknown, and is dropped with a warning;
//! - `null` in a theme means "keep the default";
//! - objects merge key by key; anything else (numbers, strings, lists such
//!   as gradients) replaces the default whole;
//! - a value of the wrong kind or out of range is replaced by the default,
//!   or clamped, with a warning. A theme therefore always loads (07 §7.3).

use serde_json::{Map, Value};

use crate::model::{MotionTimings, Theme, TypeStyle};

/// Top-level sections of a theme pack that later milestones use (07 §7.1):
/// accepted without a warning, not part of the tokens.
pub const RESERVED_SECTIONS: &[&str] = &["wallpapers", "music", "platform_art", "overlays"];

/// Maps whose keys a theme chooses: every key is accepted.
pub const OPEN_MAPS: &[&[&str]] = &[&["layout", "folder_colors"]];

/// A theme laid over the defaults, and what was wrong with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub theme: Theme,
    pub warnings: Vec<String>,
}

/// Lays `theme` over `defaults` (both in `theme.json` form). `defaults`
/// must be a complete, valid theme; [`crate::defaults_json`] is one.
pub fn overlay(defaults: &Value, theme: &Value) -> Resolved {
    let mut warnings = Vec::new();
    let mut leaves = Vec::new();
    match theme {
        Value::Object(_) => collect(defaults, theme, &mut Vec::new(), &mut leaves, &mut warnings),
        Value::Null => {}
        _ => warnings.push("the theme is not a JSON object; using the defaults".into()),
    }

    // Usually every value is fine: apply them all at once.
    let mut all = defaults.clone();
    for (path, value) in &leaves {
        set(&mut all, path, value.clone());
    }
    let mut theme = match serde_json::from_value::<Theme>(all) {
        Ok(theme) => theme,
        Err(_) => {
            // Find the values that break it, one by one, and keep the rest.
            let mut acc = defaults.clone();
            for (path, value) in &leaves {
                let mut trial = acc.clone();
                set(&mut trial, path, value.clone());
                match serde_json::from_value::<Theme>(trial.clone()) {
                    Ok(_) => acc = trial,
                    Err(e) => warnings.push(format!(
                        "{}: {}; using the default",
                        path.join("."),
                        strip_position(&e.to_string())
                    )),
                }
            }
            serde_json::from_value(acc).expect("the defaults are a valid theme")
        }
    };
    sanitise(&mut theme, &mut warnings);
    Resolved { theme, warnings }
}

/// The leaves of `over` that the defaults know, as (path, value).
fn collect(
    base: &Value,
    over: &Value,
    path: &mut Vec<String>,
    leaves: &mut Vec<(Vec<String>, Value)>,
    warnings: &mut Vec<String>,
) {
    let (Value::Object(base), Value::Object(over)) = (base, over) else {
        return;
    };
    let open = OPEN_MAPS.iter().any(|m| m.iter().eq(path.iter()));
    for (key, value) in over {
        if open {
            path.push(key.clone());
            if !value.is_null() {
                leaves.push((path.clone(), value.clone()));
            }
            path.pop();
            continue;
        }
        if path.is_empty() && RESERVED_SECTIONS.contains(&key.as_str()) {
            continue;
        }
        path.push(key.clone());
        match (base.get(key), value) {
            (None, _) => warnings.push(format!("{}: unknown key, ignored", path.join("."))),
            (Some(_), Value::Null) => {}
            (Some(b @ Value::Object(_)), Value::Object(_)) => {
                collect(b, value, path, leaves, warnings)
            }
            (Some(Value::Object(_)), _) => warnings.push(format!(
                "{}: expected an object; using the default",
                path.join(".")
            )),
            (Some(_), _) => leaves.push((path.clone(), value.clone())),
        }
        path.pop();
    }
}

fn set(root: &mut Value, path: &[String], value: Value) {
    let mut node = root;
    for key in &path[..path.len() - 1] {
        if !node.is_object() {
            *node = Value::Object(Map::new());
        }
        node = node
            .as_object_mut()
            .expect("an object")
            .entry(key.clone())
            .or_insert(Value::Null);
    }
    if let Some(obj) = node.as_object_mut() {
        obj.insert(path[path.len() - 1].clone(), value);
    }
}

/// serde_json's "at line 1 column 2" is meaningless for a merged value.
fn strip_position(message: &str) -> &str {
    message.split(" at line ").next().unwrap_or(message)
}

/// Clamps a number into its range, with a warning when it was outside.
fn clamp(value: &mut f64, lo: f64, hi: f64, name: &str, warnings: &mut Vec<String>) {
    if !value.is_finite() || *value < lo || *value > hi {
        let fixed = if value.is_finite() {
            value.clamp(lo, hi)
        } else {
            lo
        };
        warnings.push(format!(
            "{name}: {value} is outside {lo}–{hi}; using {fixed}"
        ));
        *value = fixed;
    }
}

fn clamp_u32(value: &mut u32, lo: u32, hi: u32, name: &str, warnings: &mut Vec<String>) {
    if *value < lo || *value > hi {
        let fixed = (*value).clamp(lo, hi);
        warnings.push(format!(
            "{name}: {value} is outside {lo}–{hi}; using {fixed}"
        ));
        *value = fixed;
    }
}

/// The longest duration a motion token may have, in milliseconds.
pub const MAX_DURATION_MS: u32 = 2000;

fn clamp_timings(t: &mut MotionTimings, name: &str, w: &mut Vec<String>) {
    for (field, v) in [
        ("fast", &mut t.fast),
        ("medium", &mut t.medium),
        ("slow", &mut t.slow),
        ("hero", &mut t.hero),
    ] {
        clamp_u32(v, 0, MAX_DURATION_MS, &format!("{name}.{field}"), w);
    }
}

/// A weight in 100–900, rounded to a hundred.
fn clamp_weight(weight: &mut u16, name: &str, w: &mut Vec<String>) {
    let mut v = u32::from(*weight);
    clamp_u32(&mut v, 100, 900, name, w);
    *weight = (v.div_ceil(50) / 2 * 100).clamp(100, 900) as u16;
}

fn clamp_style(s: &mut TypeStyle, name: &str, w: &mut Vec<String>) {
    clamp(&mut s.size, 6.0, 96.0, &format!("{name}.size"), w);
    if let Some(weight) = s.weight.as_mut() {
        clamp_weight(weight, &format!("{name}.weight"), w);
    }
    clamp(&mut s.tracking, -4.0, 4.0, &format!("{name}.tracking"), w);
    if let Some(h) = s.height.as_mut() {
        clamp(h, 0.8, 2.5, &format!("{name}.height"), w);
    }
}

/// Keeps every number inside the range RommDeck can draw.
fn sanitise(t: &mut Theme, w: &mut Vec<String>) {
    if t.schema != 1 {
        w.push(format!(
            "schema {} is not 1; this theme may need a newer RommDeck",
            t.schema
        ));
    }
    for (mode, look) in [
        ("light", &mut t.look.modes.light),
        ("dark", &mut t.look.modes.dark),
    ] {
        clamp(
            &mut look.focus_wash,
            0.0,
            1.0,
            &format!("look.modes.{mode}.focus_wash"),
            w,
        );
    }
    let s = &mut t.look.surface;
    clamp(&mut s.blur, 0.0, 64.0, "look.surface.blur", w);
    clamp(&mut s.refraction, 0.0, 1.0, "look.surface.refraction", w);
    clamp(&mut s.rim_width, 0.0, 4.0, "look.surface.rim_width", w);
    clamp(&mut s.radius, 0.0, 64.0, "look.surface.radius", w);
    clamp(
        &mut s.pill_radius,
        0.0,
        999.0,
        "look.surface.pill_radius",
        w,
    );
    clamp(&mut s.tint_mix, 0.0, 1.0, "look.surface.tint_mix", w);
    clamp(&mut s.sheen, 0.0, 1.0, "look.surface.sheen", w);
    clamp(
        &mut s.solid_opacity,
        0.5,
        1.0,
        "look.surface.solid_opacity",
        w,
    );
    clamp(
        &mut s.elevation.blur,
        0.0,
        64.0,
        "look.surface.elevation.blur",
        w,
    );
    clamp(
        &mut s.elevation.offset,
        0.0,
        32.0,
        "look.surface.elevation.offset",
        w,
    );
    if let Some(r) = t.look.radii.as_mut() {
        for (name, v) in [
            ("xs", &mut r.xs),
            ("sm", &mut r.sm),
            ("md", &mut r.md),
            ("lg", &mut r.lg),
            ("xl", &mut r.xl),
        ] {
            clamp(v, 0.0, 64.0, &format!("look.radii.{name}"), w);
        }
    }
    let f = &mut t.look.focus;
    clamp(&mut f.width, 0.0, 8.0, "look.focus.width", w);
    clamp(&mut f.gap, 0.0, 8.0, "look.focus.gap", w);
    clamp(&mut f.glow, 0.0, 64.0, "look.focus.glow", w);
    clamp(&mut f.scale, 1.0, 1.25, "look.focus.scale", w);
    let ty = &mut t.look.typography;
    clamp(&mut ty.scale, 0.75, 1.5, "look.typography.scale", w);
    for (name, weight) in ty.weights.all_mut() {
        clamp_weight(weight, &format!("look.typography.weights.{name}"), w);
    }
    for (role, font) in [
        ("display", ty.display.as_mut()),
        ("body", ty.body.as_mut()),
        ("mono", ty.mono.as_mut()),
    ] {
        if let Some(font) = font {
            for weight in &mut font.weights {
                clamp_weight(weight, &format!("look.typography.{role}.weights"), w);
            }
            if let Some(weight) = font.use_weight.as_mut() {
                clamp_weight(weight, &format!("look.typography.{role}.use_weight"), w);
            }
        }
    }
    let names = ty.styles.named().map(|(n, _)| n);
    for (name, style) in names.into_iter().zip(ty.styles.named_mut()) {
        clamp_style(style, &format!("look.typography.styles.{name}"), w);
    }
    if let Some(stroke) = t.look.icons.stroke.as_mut() {
        clamp(stroke, 0.5, 3.0, "look.icons.stroke", w);
    }
    let m = &mut t.look.motion;
    for (name, timings) in ["snappy", "gentle", "calm"]
        .into_iter()
        .zip(m.presets.all_mut())
    {
        clamp_timings(timings, &format!("look.motion.presets.{name}"), w);
    }
    for (name, spring) in m.springs.all_mut() {
        clamp(
            &mut spring.damping,
            0.2,
            2.0,
            &format!("look.motion.springs.{name}.damping"),
            w,
        );
        clamp(
            &mut spring.frequency,
            2.0,
            40.0,
            &format!("look.motion.springs.{name}.frequency"),
            w,
        );
    }
    let o = &mut m.overrides;
    for (field, v) in [
        ("fast", &mut o.fast),
        ("medium", &mut o.medium),
        ("slow", &mut o.slow),
        ("hero", &mut o.hero),
    ] {
        if let Some(v) = v {
            clamp_u32(
                v,
                0,
                MAX_DURATION_MS,
                &format!("look.motion.overrides.{field}"),
                w,
            );
        }
    }
    let l = &mut t.layout;
    for (name, v) in [
        ("handheld", &mut l.home.rows.handheld),
        ("tablet", &mut l.home.rows.tablet),
        ("desktop", &mut l.home.rows.desktop),
        ("tv", &mut l.home.rows.tv),
    ] {
        clamp_u32(v, 1, 8, &format!("layout.home.rows.{name}"), w);
    }
    clamp(
        &mut l.home.tile_corner,
        0.0,
        0.5,
        "layout.home.tile_corner",
        w,
    );
    if let Some(c) = l.home.tile_corner_fallback_circular.as_mut() {
        clamp(c, 0.0, 0.5, "layout.home.tile_corner_fallback_circular", w);
    }
    clamp(
        &mut l.home.tile_border_width,
        0.0,
        4.0,
        "layout.home.tile_border_width",
        w,
    );
    clamp(
        &mut l.carousel_focus_scale,
        1.0,
        1.5,
        "layout.carousel_focus_scale",
        w,
    );
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::color::Color;
    use crate::model::{Material, MotionPreset};

    fn defaults() -> Value {
        crate::defaults_json().clone()
    }

    #[test]
    fn an_empty_theme_is_the_defaults() {
        for empty in [json!({}), Value::Null] {
            let r = overlay(&defaults(), &empty);
            assert!(r.warnings.is_empty(), "{:?}", r.warnings);
            assert_eq!(&r.theme, crate::defaults());
        }
    }

    #[test]
    fn a_theme_changes_only_what_it_lists() {
        let theme = json!({
            "schema": 1, "id": "dev.example.aurora", "name": "Aurora",
            "look": {
                "modes": { "dark": { "colors": { "accent": ["#5B8CFF", "#2ED3E0"] } } },
                "surface": { "blur": 24, "radius": 20 },
                "typography": { "display": { "family": "Fredoka", "weights": [500, 600] } },
                "motion": { "preset": "calm" }
            },
            "layout": {
                "library": { "games": "carousel" },
                "folder_colors": { "fav": ["#FF0000"], "beach": ["#00FFFF", "#0000FF"] }
            }
        });
        let r = overlay(&defaults(), &theme);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        let d = crate::defaults();
        let t = &r.theme;
        assert_eq!(t.id, "dev.example.aurora");
        assert_eq!(
            t.look.modes.dark.colors.accent.colors(),
            &[Color(0xFF5B_8CFF), Color(0xFF2E_D3E0)]
        );
        // Light keeps its accent; dark keeps its other colours.
        assert_eq!(
            t.look.modes.light.colors.accent,
            d.look.modes.light.colors.accent
        );
        assert_eq!(
            t.look.modes.dark.colors.background,
            d.look.modes.dark.colors.background
        );
        assert_eq!(t.look.surface.blur, 24.0);
        assert_eq!(t.look.surface.radius, 20.0);
        assert_eq!(t.look.surface.material, d.look.surface.material);
        let display = t.look.typography.display.as_ref().unwrap();
        assert_eq!(display.family, "Fredoka");
        assert_eq!(display.weights, [500, 600]);
        assert_eq!(t.look.motion.preset, MotionPreset::Calm);
        assert_eq!(t.layout.library.games, "carousel");
        assert_eq!(t.layout.library.platforms, d.layout.library.platforms);
        // Folder colours are an open map: new keys are welcome.
        assert_eq!(
            t.layout.folder_colors["fav"].colors(),
            &[Color(0xFFFF_0000)]
        );
        assert!(t.layout.folder_colors.contains_key("beach"));
        assert_eq!(
            t.layout.folder_colors["inst"],
            d.layout.folder_colors["inst"]
        );
    }

    #[test]
    fn bad_parts_fall_back_with_a_warning() {
        // (theme, what the warning mentions)
        let table = [
            (
                json!({ "look": { "sparkle": 3 } }),
                "look.sparkle: unknown key",
            ),
            (
                json!({ "look": { "surface": 5 } }),
                "look.surface: expected an object",
            ),
            (
                json!({ "look": { "surface": { "material": "chrome" } } }),
                "look.surface.material",
            ),
            (
                json!({ "look": { "modes": { "light": { "colors": { "surface": "white" } } } } }),
                "look.modes.light.colors.surface",
            ),
            (
                json!({ "look": { "modes": { "dark": { "colors": { "accent": [] } } } } }),
                "look.modes.dark.colors.accent",
            ),
            (
                json!({ "layout": { "folder_colors": { "fav": "pink" } } }),
                "layout.folder_colors.fav",
            ),
            (
                json!({ "look": { "focus": { "scale": 3.0 } } }),
                "look.focus.scale: 3 is outside",
            ),
            (
                json!({ "look": { "motion": { "overrides": { "fast": 99999 } } } }),
                "look.motion.overrides.fast: 99999 is outside",
            ),
            (json!({ "schema": 2 }), "schema 2 is not 1"),
            (json!([1, 2]), "not a JSON object"),
        ];
        for (theme, expected) in table {
            let r = overlay(&defaults(), &theme);
            assert!(
                r.warnings.iter().any(|w| w.contains(expected)),
                "{theme}: expected a warning containing {expected:?}, got {:?}",
                r.warnings
            );
        }
    }

    #[test]
    fn good_values_survive_next_to_bad_ones() {
        let theme = json!({
            "look": {
                "surface": { "material": "chrome", "blur": 12 },
                "focus": { "scale": 3.0, "width": 4 }
            }
        });
        let r = overlay(&defaults(), &theme);
        let d = crate::defaults();
        assert_eq!(r.theme.look.surface.material, d.look.surface.material);
        assert_eq!(r.theme.look.surface.blur, 12.0);
        assert_eq!(r.theme.look.focus.scale, 1.25, "clamped");
        assert_eq!(r.theme.look.focus.width, 4.0);
        assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);
    }

    #[test]
    fn null_keeps_the_default_and_reserved_sections_are_quiet() {
        let theme = json!({
            "look": { "surface": { "material": null } },
            "wallpapers": { "control": "wallpapers/control.webp" },
            "music": { "mode": "playlist" }
        });
        let r = overlay(&defaults(), &theme);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        assert_eq!(r.theme.look.surface.material, Material::Glass);
    }
}
