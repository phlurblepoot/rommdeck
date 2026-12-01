//! Appearance (design 05 §5.7–5.10, 07 §7.2–7.3): the user's interface
//! preferences, the design tokens the UI draws with, and performance mode.
//!
//! - **Preferences** live in the `setting` table, one key each under `ui.`,
//!   so that Milestone 4 can sync them key by key (03 §3.17). Choices that
//!   describe the person (light/dark, accent, speed, hints, button layout,
//!   page layouts) are [`Scope::Synced`]; those that describe this device
//!   (reduce motion, performance mode and what the monitor found) are
//!   [`Scope::Local`].
//! - **Tokens** are the active theme (RommDeck's default until theme packs
//!   arrive in Milestone 5) for one mode, with the preferences and
//!   performance mode applied ([`rd_theme::tokens`]).
//! - **Performance mode** is the user's choice, or in auto mode the frame
//!   monitor's ([`rd_theme::perf`]): when frame times stay over budget it
//!   switches on, and stays on across restarts until the user changes the
//!   setting. The first-run benchmark only suggests it. Both decisions are
//!   logged at info level.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rd_db::rusqlite::Connection;
use rd_theme::model::ButtonHints;
use rd_theme::perf::{self, BenchmarkVerdict, FrameMonitor, MonitorVerdict};
use rd_theme::{Mode, PerformanceMode, ReduceMotion, Theme, ThemeMode, Tokens, UiPreferences};
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};
use crate::settings::{self, Scope};
use crate::{Core, Db};

/// The built-in theme ("frost", "daybreak", "sherbet").
pub const THEME: &str = "ui.theme";
pub const THEME_MODE: &str = "ui.theme_mode";
pub const ACCENT: &str = "ui.accent";
pub const MOTION_SPEED: &str = "ui.motion_speed";
pub const REDUCE_MOTION: &str = "ui.reduce_motion";
pub const PERFORMANCE_MODE: &str = "ui.performance_mode";
pub const BUTTON_HINTS: &str = "ui.button_hints";
pub const NINTENDO_LAYOUT: &str = "ui.nintendo_layout";
/// UI sounds on or off, and their volume (05 §5.5 Sound and music); per
/// device, like performance mode.
pub const SOUNDS: &str = "ui.sounds";
pub const SOUND_VOLUME: &str = "ui.sound_volume";
/// The interface language (05 §5.10); absent follows the OS. It describes
/// the person, so it syncs.
pub const LANGUAGE: &str = "ui.language";
/// Followed by the page id: `ui.layout/games/snes`.
pub const PAGE_LAYOUT_PREFIX: &str = "ui.layout/";
/// The frame monitor switched performance mode on (auto mode).
pub const PERFORMANCE_AUTO_ENGAGED: &str = "ui.performance_auto_engaged";
/// The first-run benchmark's result.
pub const PERFORMANCE_BENCHMARK: &str = "ui.performance_benchmark";

/// What the first-run benchmark measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenchmarkRecord {
    pub verdict: BenchmarkVerdict,
    pub frames: u32,
    pub p90_us: u32,
    pub budget_us: u32,
}

/// Performance mode as the UI needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerformanceStatus {
    pub mode: PerformanceMode,
    /// The monitor switched it on (auto mode).
    pub auto_engaged: bool,
    /// Performance mode is on now.
    pub effective: bool,
    /// The UI should report frame times.
    pub monitoring: bool,
    /// None until a benchmark has given a clear answer.
    pub benchmark: Option<BenchmarkRecord>,
}

/// The appearance service over one database. Keep one per process: it
/// holds the frame monitor's count of slow windows.
pub struct Appearance {
    db: Db,
    monitor: Mutex<FrameMonitor>,
}

impl std::fmt::Debug for Appearance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Appearance").finish_non_exhaustive()
    }
}

impl Core {
    /// The appearance service over this core's database. Create it once and
    /// keep it (it holds the frame monitor).
    pub fn appearance(&self) -> Appearance {
        Appearance::new(self.shared.db.clone())
    }
}

impl Appearance {
    pub fn new(db: Db) -> Self {
        Self {
            db,
            monitor: Mutex::new(FrameMonitor::default()),
        }
    }

    /// Over its own database file (the demo backend, which has no core).
    /// Falls back to memory, with a warning, when the file cannot be opened.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = match rd_db::open(path) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "appearance settings will not be kept");
                rd_db::open_in_memory()?
            }
        };
        Ok(Self::new(Arc::new(Mutex::new(conn))))
    }

    pub fn in_memory() -> Result<Self> {
        Ok(Self::new(Arc::new(Mutex::new(rd_db::open_in_memory()?))))
    }

    /// The theme the user chose: a built-in theme, laid over the defaults.
    /// (Theme packs from disk arrive in Milestone 5.)
    pub fn theme(&self) -> Result<&'static Theme> {
        Ok(rd_theme::builtin::theme_or_default(
            &self.preferences()?.theme,
        ))
    }

    fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self
            .db
            .lock()
            .map_err(|_| CoreError::Internal("database lock poisoned".into()))?;
        f(&conn)
    }

    fn monitor(&self) -> std::sync::MutexGuard<'_, FrameMonitor> {
        self.monitor.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // ------------------------------------------------------- preferences

    pub fn preferences(&self) -> Result<UiPreferences> {
        self.with_db(read_preferences)
    }

    /// Stores `prefs` (made valid first) and returns what was stored.
    /// Changing the performance mode clears what the monitor found, so auto
    /// starts afresh.
    pub fn set_preferences(&self, prefs: UiPreferences) -> Result<UiPreferences> {
        let prefs = prefs.normalised();
        let mode_changed = self.with_db(|c| {
            let before = read_preferences(c)?;
            write_preferences(c, &prefs)?;
            if before.performance_mode != prefs.performance_mode {
                settings::set_scoped(c, PERFORMANCE_AUTO_ENGAGED, &false, Scope::Local)?;
                return Ok(Some(before.performance_mode));
            }
            Ok(None)
        })?;
        if let Some(before) = mode_changed {
            self.monitor().reset();
            tracing::info!(from = ?before, to = ?prefs.performance_mode, "performance mode set by the user");
        }
        Ok(prefs)
    }

    /// Remembers the layout chosen on one library page; None forgets it.
    pub fn set_page_layout(&self, page: &str, layout: Option<&str>) -> Result<()> {
        let page = page.trim();
        let key = format!("{PAGE_LAYOUT_PREFIX}{page}");
        match layout.map(str::trim) {
            Some(layout) => {
                if !rd_theme::prefs::valid_page_layout(page, layout) {
                    return Err(CoreError::Invalid(format!(
                        "{page:?} / {layout:?} is not a page layout"
                    )));
                }
                self.with_db(|c| settings::set_scoped(c, &key, &layout, Scope::Synced))
            }
            None => self.with_db(|c| settings::delete(c, &key)),
        }
    }

    // ------------------------------------------------------------ tokens

    /// The tokens for `mode`, with the preferences and performance mode applied.
    pub fn tokens(&self, mode: Mode) -> Result<Tokens> {
        let (prefs, engaged) = self.with_db(|c| Ok((read_preferences(c)?, auto_engaged(c)?)))?;
        let performance = perf::effective(prefs.performance_mode, engaged);
        let theme = rd_theme::builtin::theme_or_default(&prefs.theme);
        let mut tokens = rd_theme::tokens_for(theme, &prefs, mode, performance);
        // A built-in theme is known by its file name, as in the preference.
        tokens.theme_id = prefs.theme;
        Ok(tokens)
    }

    // ------------------------------------------------- performance mode

    pub fn performance(&self) -> Result<PerformanceStatus> {
        self.with_db(performance_status)
    }

    /// One window of frame costs (microseconds) from the UI's frame-time
    /// monitor. In auto mode, frame times that stay over budget switch
    /// performance mode on.
    pub fn report_frames(
        &self,
        frame_costs_us: &[u32],
        refresh_hz: f64,
    ) -> Result<PerformanceStatus> {
        let status = self.performance()?;
        if !status.monitoring {
            return Ok(status);
        }
        let stats = perf::frame_stats(frame_costs_us, refresh_hz);
        match self.monitor().observe(&stats) {
            MonitorVerdict::Engage => {
                tracing::info!(
                    frames = stats.frames,
                    p90_ms = ms(stats.p90_us),
                    p99_ms = ms(stats.p99_us),
                    budget_ms = ms(stats.budget_us),
                    "frame times stayed over budget: performance mode on (auto)"
                );
                self.with_db(|c| {
                    settings::set_scoped(c, PERFORMANCE_AUTO_ENGAGED, &true, Scope::Local)
                })?;
                self.performance()
            }
            MonitorVerdict::Slow { streak } => {
                tracing::debug!(streak, p90_ms = ms(stats.p90_us), "a slow frame window");
                Ok(status)
            }
            MonitorVerdict::Fine | MonitorVerdict::Skipped => Ok(status),
        }
    }

    /// The first-run benchmark's frame costs (microseconds). A clear answer
    /// is stored, so the benchmark runs once; an inconclusive one is not.
    pub fn record_benchmark(
        &self,
        frame_costs_us: &[u32],
        refresh_hz: f64,
    ) -> Result<BenchmarkRecord> {
        let stats = perf::frame_stats(frame_costs_us, refresh_hz);
        let record = BenchmarkRecord {
            verdict: perf::benchmark_verdict(&stats),
            frames: stats.frames,
            p90_us: stats.p90_us,
            budget_us: stats.budget_us,
        };
        tracing::info!(
            verdict = ?record.verdict,
            frames = stats.frames,
            p90_ms = ms(stats.p90_us),
            budget_ms = ms(stats.budget_us),
            "first-run glass benchmark"
        );
        if record.verdict != BenchmarkVerdict::Inconclusive {
            self.with_db(|c| {
                settings::set_scoped(c, PERFORMANCE_BENCHMARK, &record, Scope::Local)
            })?;
        }
        Ok(record)
    }
}

fn ms(us: u32) -> f64 {
    (f64::from(us) / 100.0).round() / 10.0
}

fn auto_engaged(c: &Connection) -> Result<bool> {
    Ok(settings::get::<bool>(c, PERFORMANCE_AUTO_ENGAGED)?.unwrap_or(false))
}

fn performance_status(c: &Connection) -> Result<PerformanceStatus> {
    let mode = settings::get::<PerformanceMode>(c, PERFORMANCE_MODE)?.unwrap_or_default();
    let engaged = auto_engaged(c)?;
    Ok(PerformanceStatus {
        mode,
        auto_engaged: engaged,
        effective: perf::effective(mode, engaged),
        monitoring: perf::monitoring(mode, engaged),
        benchmark: settings::get(c, PERFORMANCE_BENCHMARK)?,
    })
}

fn read_preferences(c: &Connection) -> Result<UiPreferences> {
    let d = UiPreferences::default();
    let prefs = UiPreferences {
        theme: settings::get::<String>(c, THEME)?.unwrap_or(d.theme),
        theme_mode: settings::get::<ThemeMode>(c, THEME_MODE)?.unwrap_or(d.theme_mode),
        accent: settings::get::<String>(c, ACCENT)?,
        motion_speed: settings::get::<f64>(c, MOTION_SPEED)?.unwrap_or(d.motion_speed),
        reduce_motion: settings::get::<ReduceMotion>(c, REDUCE_MOTION)?.unwrap_or(d.reduce_motion),
        performance_mode: settings::get::<PerformanceMode>(c, PERFORMANCE_MODE)?
            .unwrap_or(d.performance_mode),
        button_hints: settings::get::<ButtonHints>(c, BUTTON_HINTS)?,
        nintendo_layout: settings::get::<bool>(c, NINTENDO_LAYOUT)?.unwrap_or(d.nintendo_layout),
        page_layouts: settings::get_prefixed::<String>(c, PAGE_LAYOUT_PREFIX)?
            .into_iter()
            .collect(),
        sounds: settings::get::<bool>(c, SOUNDS)?.unwrap_or(d.sounds),
        sound_volume: settings::get::<f64>(c, SOUND_VOLUME)?.unwrap_or(d.sound_volume),
        language: settings::get::<String>(c, LANGUAGE)?,
    };
    Ok(prefs.normalised())
}

fn set_or_delete<T: Serialize>(
    c: &Connection,
    key: &str,
    value: Option<&T>,
    scope: Scope,
) -> Result<()> {
    match value {
        Some(v) => settings::set_scoped(c, key, v, scope),
        None => settings::delete(c, key),
    }
}

fn write_preferences(c: &Connection, p: &UiPreferences) -> Result<()> {
    settings::set_scoped(c, THEME, &p.theme, Scope::Synced)?;
    settings::set_scoped(c, THEME_MODE, &p.theme_mode, Scope::Synced)?;
    set_or_delete(c, ACCENT, p.accent.as_ref(), Scope::Synced)?;
    settings::set_scoped(c, MOTION_SPEED, &p.motion_speed, Scope::Synced)?;
    settings::set_scoped(c, REDUCE_MOTION, &p.reduce_motion, Scope::Local)?;
    settings::set_scoped(c, PERFORMANCE_MODE, &p.performance_mode, Scope::Local)?;
    set_or_delete(c, BUTTON_HINTS, p.button_hints.as_ref(), Scope::Synced)?;
    settings::set_scoped(c, NINTENDO_LAYOUT, &p.nintendo_layout, Scope::Synced)?;
    settings::set_scoped(c, SOUNDS, &p.sounds, Scope::Local)?;
    settings::set_scoped(c, SOUND_VOLUME, &p.sound_volume, Scope::Local)?;
    set_or_delete(c, LANGUAGE, p.language.as_ref(), Scope::Synced)?;
    let stored: Vec<(String, String)> = settings::get_prefixed(c, PAGE_LAYOUT_PREFIX)?;
    for (page, _) in stored {
        if !p.page_layouts.contains_key(&page) {
            settings::delete(c, &format!("{PAGE_LAYOUT_PREFIX}{page}"))?;
        }
    }
    for (page, layout) in &p.page_layouts {
        settings::set_scoped(
            c,
            &format!("{PAGE_LAYOUT_PREFIX}{page}"),
            layout,
            Scope::Synced,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use rd_theme::model::Material;

    use super::*;

    fn slow_window() -> Vec<u32> {
        vec![30_000; 120]
    }

    fn fine_window() -> Vec<u32> {
        vec![6_000; 120]
    }

    #[test]
    fn preferences_default_and_round_trip() {
        let a = Appearance::in_memory().unwrap();
        assert_eq!(a.preferences().unwrap(), UiPreferences::default());

        let mut prefs = UiPreferences {
            theme: "daybreak".into(),
            theme_mode: ThemeMode::Dark,
            accent: Some("sherbet".into()),
            motion_speed: 1.5,
            reduce_motion: ReduceMotion::On,
            performance_mode: PerformanceMode::Off,
            button_hints: Some(ButtonHints::Always),
            nintendo_layout: true,
            sounds: true,
            sound_volume: 0.25,
            language: Some("pt-BR".into()),
            ..UiPreferences::default()
        };
        prefs
            .page_layouts
            .insert("games/snes".into(), "list".into());
        prefs.page_layouts.insert("platforms".into(), "xmb".into());
        assert_eq!(a.set_preferences(prefs.clone()).unwrap(), prefs);
        assert_eq!(a.preferences().unwrap(), prefs);

        // Clearing optional values and a page removes their keys.
        prefs.accent = None;
        prefs.language = None;
        prefs.button_hints = None;
        prefs.page_layouts.remove("platforms");
        a.set_preferences(prefs.clone()).unwrap();
        assert_eq!(a.preferences().unwrap(), prefs);
        a.with_db(|c| {
            assert_eq!(settings::get::<String>(c, ACCENT)?, None);
            assert_eq!(settings::get::<String>(c, LANGUAGE)?, None);
            assert_eq!(settings::get::<String>(c, "ui.layout/platforms")?, None);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn preferences_are_stored_valid() {
        let a = Appearance::in_memory().unwrap();
        let mut prefs = UiPreferences {
            motion_speed: 9.0,
            ..UiPreferences::default()
        };
        prefs
            .page_layouts
            .insert("games".into(), "Not A Layout".into());
        let stored = a.set_preferences(prefs).unwrap();
        assert_eq!(stored.motion_speed, 2.0);
        assert!(stored.page_layouts.is_empty());
        // A value written by something else is clamped when read.
        a.with_db(|c| settings::set(c, MOTION_SPEED, &0.1)).unwrap();
        assert_eq!(a.preferences().unwrap().motion_speed, 0.5);
    }

    #[test]
    fn synced_and_local_scopes() {
        let a = Appearance::in_memory().unwrap();
        a.set_preferences(UiPreferences::default()).unwrap();
        a.set_page_layout("games", Some("carousel")).unwrap();
        let scope = |key: &str| -> String {
            a.with_db(|c| {
                Ok(
                    c.query_row("SELECT scope FROM setting WHERE key = ?1", [key], |r| {
                        r.get(0)
                    })?,
                )
            })
            .unwrap()
        };
        // (key, scope)
        let table = [
            (THEME, "synced"),
            (THEME_MODE, "synced"),
            (MOTION_SPEED, "synced"),
            (NINTENDO_LAYOUT, "synced"),
            ("ui.layout/games", "synced"),
            (REDUCE_MOTION, "local"),
            (PERFORMANCE_MODE, "local"),
        ];
        for (key, expected) in table {
            assert_eq!(scope(key), expected, "{key}");
        }
    }

    #[test]
    fn page_layouts_one_at_a_time() {
        let a = Appearance::in_memory().unwrap();
        a.set_page_layout("games/snes", Some("list")).unwrap();
        a.set_page_layout("games", Some("carousel")).unwrap();
        assert!(a.set_page_layout("games", Some("Bad Name")).is_err());
        let p = a.preferences().unwrap();
        assert_eq!(p.page_layouts["games/snes"], "list");
        assert_eq!(p.page_layouts["games"], "carousel");
        let t = a.tokens(Mode::Light).unwrap();
        assert_eq!(t.layout.page_layouts["games/snes"], "list");
        a.set_page_layout("games/snes", None).unwrap();
        assert!(
            !a.preferences()
                .unwrap()
                .page_layouts
                .contains_key("games/snes")
        );
    }

    #[test]
    fn tokens_follow_the_preferences() {
        let a = Appearance::in_memory().unwrap();
        a.set_preferences(UiPreferences {
            motion_speed: 2.0,
            performance_mode: PerformanceMode::On,
            ..UiPreferences::default()
        })
        .unwrap();
        let t = a.tokens(Mode::Dark).unwrap();
        assert_eq!(t.mode, Mode::Dark);
        assert_eq!(t.motion.medium_ms, 110);
        assert!(t.performance_mode);
        assert_eq!(t.surface.material, Material::Solid);
        assert_eq!(t.theme_id, "frost");
        assert_eq!(a.theme().unwrap().name, "Frost");
        a.set_preferences(UiPreferences {
            theme: "sherbet".into(),
            ..UiPreferences::default()
        })
        .unwrap();
        assert_eq!(a.tokens(Mode::Light).unwrap().theme_id, "sherbet");
        // An unknown stored theme falls back to the default.
        a.with_db(|c| settings::set(c, THEME, &"aurora")).unwrap();
        assert_eq!(a.preferences().unwrap().theme, "frost");
        assert_eq!(a.tokens(Mode::Light).unwrap().theme_id, "frost");
    }

    #[test]
    fn the_monitor_engages_auto_mode_and_it_persists() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("appearance.sqlite");
        {
            let a = Appearance::open(&path).unwrap();
            let s = a.performance().unwrap();
            assert!(s.monitoring && !s.effective);
            // Two slow windows, a fine one, then three slow ones.
            for w in [
                slow_window(),
                slow_window(),
                fine_window(),
                slow_window(),
                slow_window(),
            ] {
                assert!(!a.report_frames(&w, 60.0).unwrap().effective);
            }
            let s = a.report_frames(&slow_window(), 60.0).unwrap();
            assert!(s.effective && s.auto_engaged && !s.monitoring);
            assert_eq!(
                a.tokens(Mode::Light).unwrap().surface.material,
                Material::Solid
            );
        }
        // A restart keeps it on.
        let a = Appearance::open(&path).unwrap();
        assert!(a.performance().unwrap().effective);
        // Choosing a mode starts auto afresh.
        a.set_preferences(UiPreferences {
            performance_mode: PerformanceMode::Off,
            ..UiPreferences::default()
        })
        .unwrap();
        let s = a.performance().unwrap();
        assert!(!s.effective && !s.auto_engaged && !s.monitoring);
        a.set_preferences(UiPreferences::default()).unwrap();
        let s = a.performance().unwrap();
        assert!(!s.effective && s.monitoring);
    }

    #[test]
    fn frames_are_ignored_unless_monitoring() {
        let a = Appearance::in_memory().unwrap();
        a.set_preferences(UiPreferences {
            performance_mode: PerformanceMode::Off,
            ..UiPreferences::default()
        })
        .unwrap();
        for _ in 0..5 {
            assert!(!a.report_frames(&slow_window(), 60.0).unwrap().effective);
        }
    }

    #[test]
    fn the_benchmark_is_stored_once_it_is_clear() {
        let a = Appearance::in_memory().unwrap();
        // (frames, verdict, stored)
        let table = [
            (vec![30_000; 10], BenchmarkVerdict::Inconclusive, false),
            (
                slow_window(),
                BenchmarkVerdict::SuggestPerformanceMode,
                true,
            ),
        ];
        for (frames, verdict, stored) in table {
            let r = a.record_benchmark(&frames, 60.0).unwrap();
            assert_eq!(r.verdict, verdict);
            assert_eq!(
                a.performance().unwrap().benchmark.is_some(),
                stored,
                "{verdict:?}"
            );
        }
        // The benchmark only suggests: performance mode is still off.
        assert!(!a.performance().unwrap().effective);
    }
}
