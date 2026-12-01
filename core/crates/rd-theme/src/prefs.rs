//! The user's appearance and interface preferences (design 05 §5.1, §5.7–5.10,
//! 07 §7.3). rd-core stores them in the `setting` table; this module only
//! knows their values and how to make them valid.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::builtin::{self, DEFAULT_THEME_ID};
use crate::model::{ButtonHints, Mode};

/// Light, dark, or whatever the OS uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// The mode to draw, given whether the OS is in dark mode.
    pub fn resolve(self, os_dark: bool) -> Mode {
        match self {
            ThemeMode::Light => Mode::Light,
            ThemeMode::Dark => Mode::Dark,
            ThemeMode::System if os_dark => Mode::Dark,
            ThemeMode::System => Mode::Light,
        }
    }
}

/// Reduce motion (05 §5.10): follow the OS unless the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReduceMotion {
    #[default]
    System,
    On,
    Off,
}

impl ReduceMotion {
    /// The user's choice when they made one; None follows the OS setting,
    /// which only the UI can read.
    pub fn forced(self) -> Option<bool> {
        match self {
            ReduceMotion::System => None,
            ReduceMotion::On => Some(true),
            ReduceMotion::Off => Some(false),
        }
    }
}

/// Performance mode (05 §5.7, §5.9): solid panels instead of glass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceMode {
    /// Glass, until the frame monitor finds the device cannot keep up.
    #[default]
    Auto,
    On,
    Off,
}

/// The global motion speed range (05 §5.8).
pub const MIN_MOTION_SPEED: f64 = 0.5;
pub const MAX_MOTION_SPEED: f64 = 2.0;

/// Longest page id and layout name kept in `page_layouts`.
pub const MAX_PAGE_ID_LEN: usize = 96;
pub const MAX_LAYOUT_LEN: usize = 32;
/// Most per-page layout choices kept (one per platform page, and a few more).
pub const MAX_PAGE_LAYOUTS: usize = 512;

/// The UI sound volume when the user has not chosen one (0–1).
pub const DEFAULT_SOUND_VOLUME: f64 = 0.6;

/// Everything the user can choose about how RommDeck looks and responds.
/// Missing fields (an older store) take their defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPreferences {
    /// The built-in theme: its file name ("frost", "daybreak", …).
    pub theme: String,
    pub theme_mode: ThemeMode,
    /// Another built-in theme whose accent (accent, on_accent, focus and
    /// focus glow, per mode) replaces the theme's own (07 §7.3: parts can
    /// come from another theme). None: the theme's own.
    pub accent: Option<String>,
    /// Multiplies the speed of every animation, 0.5–2.
    pub motion_speed: f64,
    pub reduce_motion: ReduceMotion,
    pub performance_mode: PerformanceMode,
    /// None: the theme's choice (07 §7.2 layout `hints`).
    pub button_hints: Option<ButtonHints>,
    /// Swap A/B and X/Y (05 §5.1).
    pub nintendo_layout: bool,
    /// The layout chosen on each library page, by page id ("platforms",
    /// "games", "games/snes", …). Pages not listed use the theme's default.
    pub page_layouts: BTreeMap<String, String>,
    /// UI sounds (07 §7.2 event set). Off until the user turns them on
    /// (05 §5.5 Sound and music: a first run is quiet).
    pub sounds: bool,
    /// UI sound volume, 0–1.
    pub sound_volume: f64,
    /// The interface language as a BCP 47 tag ("en", "pt-BR"); None
    /// follows the OS (05 §5.10). The UI decides which it has
    /// translations for.
    pub language: Option<String>,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: DEFAULT_THEME_ID.to_owned(),
            theme_mode: ThemeMode::System,
            accent: None,
            motion_speed: 1.0,
            reduce_motion: ReduceMotion::System,
            performance_mode: PerformanceMode::Auto,
            button_hints: None,
            nintendo_layout: false,
            page_layouts: BTreeMap::new(),
            sounds: false,
            sound_volume: DEFAULT_SOUND_VOLUME,
            language: None,
        }
    }
}

/// Longest language tag kept.
pub const MAX_LANGUAGE_LEN: usize = 35;

/// A language tag as stored: trimmed, `_` written `-` ("pt_BR" is
/// "pt-BR"); None when it is not a plausible BCP 47 tag.
pub fn normalise_language(tag: &str) -> Option<String> {
    let tag = tag.trim().replace('_', "-");
    let parts_ok = tag
        .split('-')
        .all(|p| !p.is_empty() && p.len() <= 8 && p.bytes().all(|b| b.is_ascii_alphanumeric()));
    let first_ok = tag
        .split('-')
        .next()
        .is_some_and(|p| (2..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphabetic()));
    (tag.len() <= MAX_LANGUAGE_LEN && parts_ok && first_ok).then_some(tag)
}

/// A sound volume in range; anything unreadable is the default.
pub fn clamp_volume(volume: f64) -> f64 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        DEFAULT_SOUND_VOLUME
    }
}

/// A motion speed in range; anything unreadable is 1×.
pub fn clamp_speed(speed: f64) -> f64 {
    if speed.is_finite() {
        speed.clamp(MIN_MOTION_SPEED, MAX_MOTION_SPEED)
    } else {
        1.0
    }
}

fn valid_page_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_PAGE_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-./:".contains(&b))
}

fn valid_layout(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_LAYOUT_LEN
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
}

/// Whether `page` / `layout` can be stored as a per-page layout choice.
pub fn valid_page_layout(page: &str, layout: &str) -> bool {
    valid_page_id(page) && valid_layout(layout)
}

impl UiPreferences {
    /// The same preferences, made valid: a known theme, the speed in range,
    /// page layouts with sensible ids and names, a known accent.
    pub fn normalised(mut self) -> Self {
        // Built-in themes only until theme packs arrive (Milestone 5).
        if !builtin::is_builtin(self.theme.trim()) {
            self.theme = DEFAULT_THEME_ID.to_owned();
        } else {
            self.theme = self.theme.trim().to_owned();
        }
        self.accent = self
            .accent
            .take()
            .map(|a| a.trim().to_owned())
            .filter(|a| builtin::is_builtin(a) && *a != self.theme);
        self.motion_speed = clamp_speed(self.motion_speed);
        self.sound_volume = clamp_volume(self.sound_volume);
        self.language = self.language.as_deref().and_then(normalise_language);
        self.page_layouts = std::mem::take(&mut self.page_layouts)
            .into_iter()
            .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
            .filter(|(k, v)| valid_page_layout(k, v))
            .take(MAX_PAGE_LAYOUTS)
            .collect();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_resolves_against_the_os() {
        // (choice, OS dark, drawn)
        let table = [
            (ThemeMode::System, false, Mode::Light),
            (ThemeMode::System, true, Mode::Dark),
            (ThemeMode::Light, true, Mode::Light),
            (ThemeMode::Dark, false, Mode::Dark),
        ];
        for (choice, os_dark, mode) in table {
            assert_eq!(
                choice.resolve(os_dark),
                mode,
                "{choice:?} os_dark={os_dark}"
            );
        }
    }

    #[test]
    fn reduce_motion_follows_the_os_unless_chosen() {
        assert_eq!(ReduceMotion::System.forced(), None);
        assert_eq!(ReduceMotion::On.forced(), Some(true));
        assert_eq!(ReduceMotion::Off.forced(), Some(false));
    }

    #[test]
    fn speed_is_clamped() {
        // (stored, used)
        let table = [
            (1.0, 1.0),
            (0.5, 0.5),
            (2.0, 2.0),
            (0.1, 0.5),
            (5.0, 2.0),
            (f64::NAN, 1.0),
            (f64::INFINITY, 1.0),
        ];
        for (stored, used) in table {
            assert_eq!(clamp_speed(stored), used, "{stored}");
        }
    }

    #[test]
    fn page_layouts_keep_only_sensible_entries() {
        // (page, layout, kept)
        let table = [
            ("games", "carousel", true),
            ("games/snes", "list", true),
            ("platforms", "xmb", true),
            (" games/gba ", " rows ", true),
            ("", "grid", false),
            ("games", "", false),
            ("games", "Grid", false),
            ("games", "grid!", false),
            ("games snes", "grid", false),
        ];
        for (page, layout, kept) in table {
            let mut prefs = UiPreferences::default();
            prefs.page_layouts.insert(page.into(), layout.into());
            let n = prefs.normalised();
            assert_eq!(!n.page_layouts.is_empty(), kept, "{page:?} -> {layout:?}");
        }
        let mut many = UiPreferences::default();
        for i in 0..(MAX_PAGE_LAYOUTS + 10) {
            many.page_layouts
                .insert(format!("games/p{i}"), "grid".into());
        }
        assert_eq!(many.normalised().page_layouts.len(), MAX_PAGE_LAYOUTS);
    }

    #[test]
    fn theme_and_accent_must_be_built_in() {
        // (theme, accent, kept theme, kept accent)
        let table = [
            ("daybreak", Some("sherbet"), "daybreak", Some("sherbet")),
            (" sherbet ", None, "sherbet", None),
            ("aurora", None, "frost", None),
            ("frost", Some("aurora"), "frost", None),
            ("frost", Some("frost"), "frost", None),
            ("", Some("daybreak"), "frost", Some("daybreak")),
        ];
        for (theme, accent, kept_theme, kept_accent) in table {
            let p = UiPreferences {
                theme: theme.into(),
                accent: accent.map(str::to_owned),
                ..UiPreferences::default()
            }
            .normalised();
            assert_eq!(p.theme, kept_theme, "{theme:?}");
            assert_eq!(p.accent.as_deref(), kept_accent, "{theme:?} {accent:?}");
        }
    }

    #[test]
    fn sounds_start_off_and_the_volume_is_clamped() {
        let p = UiPreferences::default();
        assert!(!p.sounds, "a first run is quiet");
        assert_eq!(p.sound_volume, DEFAULT_SOUND_VOLUME);
        // (stored, used)
        let table = [
            (0.0, 0.0),
            (0.35, 0.35),
            (1.0, 1.0),
            (-0.5, 0.0),
            (3.0, 1.0),
            (f64::NAN, DEFAULT_SOUND_VOLUME),
        ];
        for (stored, used) in table {
            let p = UiPreferences {
                sound_volume: stored,
                ..UiPreferences::default()
            }
            .normalised();
            assert_eq!(p.sound_volume, used, "{stored}");
        }
        // A store from before sounds existed reads as off.
        let old: UiPreferences = serde_json::from_str(r#"{"theme": "frost"}"#).unwrap();
        assert!(!old.sounds);
        assert_eq!(old.sound_volume, DEFAULT_SOUND_VOLUME);
    }

    #[test]
    fn language_tags_are_kept_only_when_plausible() {
        // (stored, kept)
        let table = [
            (Some("en"), Some("en")),
            (Some(" pt_BR "), Some("pt-BR")),
            (Some("zh-Hant-TW"), Some("zh-Hant-TW")),
            (Some("fil"), Some("fil")),
            (Some(""), None),
            (Some("e"), None),
            (Some("english"), None),
            (Some("en--GB"), None),
            (Some("en GB"), None),
            (Some("12"), None),
            (None, None),
        ];
        for (stored, kept) in table {
            let p = UiPreferences {
                language: stored.map(str::to_owned),
                ..UiPreferences::default()
            }
            .normalised();
            assert_eq!(p.language.as_deref(), kept, "{stored:?}");
        }
        let old: UiPreferences = serde_json::from_str(r#"{"theme": "frost"}"#).unwrap();
        assert_eq!(
            old.language, None,
            "a store from before languages follows the OS"
        );
    }

    #[test]
    fn missing_fields_take_defaults() {
        let p: UiPreferences = serde_json::from_str(r#"{"nintendo_layout": true}"#).unwrap();
        assert!(p.nintendo_layout);
        assert_eq!(p.motion_speed, 1.0);
        assert_eq!(p.performance_mode, PerformanceMode::Auto);
        assert_eq!(p.theme, "frost");
    }
}
