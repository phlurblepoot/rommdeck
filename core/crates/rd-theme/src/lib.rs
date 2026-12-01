//! Theme and overlay pack loading, validation and design-token resolution
//! (design 07 §7.1–7.3).
//!
//! - [`model`]: a theme as `theme.json` writes it, with every token of
//!   07 §7.2 (colours per mode, surface material, focus, typography, icons,
//!   motion, sounds and layout parameters).
//! - Themes are data. `themes/defaults.json` gives every token a value, or
//!   leaves it to a derivation rule (the layer under every theme);
//!   [`builtin`] embeds RommDeck's 13 looks from `themes/builtin/`, the
//!   style board's files unchanged (Frost is the default). Changing a look,
//!   or adding one, is a change to those files. [`fonts`] lists the bundled
//!   font files (`themes/fonts.json`).
//! - [`merge`]: lays a theme over the defaults, keeping what it leaves out
//!   and warning about what it gets wrong. Theme packs from disk arrive in
//!   Milestone 5 and will use it too.
//! - [`prefs`]: the user's appearance and interface preferences.
//! - [`tokens`]: one mode of a theme with the preferences and performance
//!   mode applied, which is what the UI draws with.
//! - [`perf`]: the frame-time rules for performance mode.
//! - [`frames`]: frame-time measurement per page, for the acceptance
//!   numbers (a log line per page and the frame-time overlay).

use std::sync::OnceLock;

use serde_json::Value;

pub mod builtin;
pub mod color;
pub mod fonts;
pub mod frames;
pub mod merge;
pub mod model;
pub mod perf;
pub mod prefs;
pub mod tokens;

pub use builtin::{DEFAULT_THEME_ID, ThemeInfo};
pub use color::{Color, Gradient};
pub use merge::Resolved;
pub use model::{Mode, Theme};
pub use prefs::{PerformanceMode, ReduceMotion, ThemeMode, UiPreferences};
pub use tokens::Tokens;

/// The defaults: every token with a value, in the format of 07 §7.1.
pub const DEFAULTS_JSON: &str = include_str!("../themes/defaults.json");

/// The defaults as JSON: the base every theme is laid over.
pub fn defaults_json() -> &'static Value {
    static JSON: OnceLock<Value> = OnceLock::new();
    JSON.get_or_init(|| serde_json::from_str(DEFAULTS_JSON).expect("the defaults are valid JSON"))
}

/// The defaults as a theme. Their validity is checked by this crate's tests.
pub fn defaults() -> &'static Theme {
    static THEME: OnceLock<Theme> = OnceLock::new();
    THEME.get_or_init(|| {
        serde_json::from_value(defaults_json().clone()).expect("the defaults are a valid theme")
    })
}

/// RommDeck's default theme (Frost), laid over the defaults.
pub fn default_theme() -> &'static Theme {
    builtin::theme_or_default(DEFAULT_THEME_ID)
}

/// Lays a `theme.json` over the defaults. Fails only when the text is not
/// JSON; everything else becomes a warning (07 §7.3).
pub fn resolve_theme(theme_json: &str) -> Result<Resolved, String> {
    let value: Value = serde_json::from_str(theme_json)
        .map_err(|e| format!("the theme is not valid JSON: {e}"))?;
    Ok(merge::overlay(defaults_json(), &value))
}

/// The tokens for one mode of `theme`.
pub fn tokens_for(theme: &Theme, prefs: &UiPreferences, mode: Mode, performance: bool) -> Tokens {
    tokens::resolve(theme, prefs, mode, performance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_complete_and_clean() {
        // Loaded strictly (unknown keys refused, every token present), and
        // laid over themselves they change nothing and warn about nothing.
        let d = defaults();
        assert_eq!(d.schema, 1);
        let again = resolve_theme(DEFAULTS_JSON).unwrap();
        assert!(again.warnings.is_empty(), "{:?}", again.warnings);
        assert_eq!(&again.theme, d);
    }

    #[test]
    fn the_default_theme_is_frost() {
        assert_eq!(default_theme().name, "Frost");
        assert_eq!(default_theme().status.as_deref(), Some("default"));
    }

    #[test]
    fn invalid_json_is_an_error() {
        assert!(resolve_theme("{ not json").is_err());
    }
}
