//! When to use performance mode (design 05 §5.7, §5.9): the rules behind the
//! frame-time monitor and the first-run benchmark. The UI measures frames
//! (Flutter's `FrameTiming`) and sends them here in windows; these pure
//! functions decide.
//!
//! - A frame's cost is the larger of its build and raster times: the two run
//!   in parallel on different threads, so the slower one sets the frame rate.
//! - The budget is one refresh interval of the display (16.7 ms at 60 Hz).
//! - A window is **slow** when its 90th-percentile cost is over budget, that
//!   is when more than one frame in ten misses. Windows with fewer than
//!   [`MIN_WINDOW_FRAMES`] frames are not judged: Flutter only draws while
//!   something moves, so a short burst says little.
//! - In auto mode the monitor switches performance mode on after
//!   [`SLOW_WINDOWS_TO_ENGAGE`] slow windows in a row ("frame times stay over
//!   budget"); a good window starts the count again.
//! - The first-run benchmark is one window of a glass-heavy animation; a
//!   slow result suggests performance mode to the user.

use serde::{Deserialize, Serialize};

use crate::prefs::PerformanceMode;

/// Frames the UI collects before it reports a window.
pub const WINDOW_FRAMES: usize = 120;
/// A window with fewer frames than this is not judged.
pub const MIN_WINDOW_FRAMES: u32 = 60;
/// Slow windows in a row that switch performance mode on in auto mode.
pub const SLOW_WINDOWS_TO_ENGAGE: u32 = 3;
/// The benchmark needs at least this many frames to say anything.
pub const MIN_BENCHMARK_FRAMES: u32 = 30;
/// Refresh rates outside this range are treated as its ends.
pub const MIN_REFRESH_HZ: f64 = 30.0;
pub const MAX_REFRESH_HZ: f64 = 120.0;

/// One refresh interval in microseconds. An unknown rate counts as 60 Hz.
pub fn budget_us(refresh_hz: f64) -> u32 {
    let hz = if refresh_hz.is_finite() && refresh_hz > 0.0 {
        refresh_hz.clamp(MIN_REFRESH_HZ, MAX_REFRESH_HZ)
    } else {
        60.0
    };
    (1_000_000.0 / hz).round() as u32
}

/// A summary of one window of frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameStats {
    pub frames: u32,
    pub budget_us: u32,
    pub p50_us: u32,
    pub p90_us: u32,
    pub p99_us: u32,
    pub worst_us: u32,
    /// Frames whose cost was over budget.
    pub over_budget: u32,
}

impl FrameStats {
    /// More than one frame in ten missed, over enough frames to judge.
    pub fn is_slow(&self) -> bool {
        self.frames >= MIN_WINDOW_FRAMES && self.p90_us > self.budget_us
    }
}

/// Nearest-rank percentile of sorted values.
fn percentile(sorted: &[u32], p: f64) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (p * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// Summarises frame costs (microseconds) against the display's refresh rate.
pub fn frame_stats(frame_costs_us: &[u32], refresh_hz: f64) -> FrameStats {
    let budget = budget_us(refresh_hz);
    let mut sorted = frame_costs_us.to_vec();
    sorted.sort_unstable();
    FrameStats {
        frames: sorted.len() as u32,
        budget_us: budget,
        p50_us: percentile(&sorted, 0.50),
        p90_us: percentile(&sorted, 0.90),
        p99_us: percentile(&sorted, 0.99),
        worst_us: sorted.last().copied().unwrap_or(0),
        over_budget: sorted.iter().filter(|&&c| c > budget).count() as u32,
    }
}

/// What the monitor made of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorVerdict {
    /// Too few frames to judge; the count is unchanged.
    Skipped,
    Fine,
    /// Slow, but not yet for long enough.
    Slow {
        streak: u32,
    },
    /// Frame times stayed over budget: switch performance mode on.
    Engage,
}

/// The auto-mode frame monitor's memory between windows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameMonitor {
    slow_streak: u32,
}

impl FrameMonitor {
    pub fn observe(&mut self, stats: &FrameStats) -> MonitorVerdict {
        if stats.frames < MIN_WINDOW_FRAMES {
            return MonitorVerdict::Skipped;
        }
        if !stats.is_slow() {
            self.slow_streak = 0;
            return MonitorVerdict::Fine;
        }
        self.slow_streak += 1;
        if self.slow_streak >= SLOW_WINDOWS_TO_ENGAGE {
            self.slow_streak = 0;
            MonitorVerdict::Engage
        } else {
            MonitorVerdict::Slow {
                streak: self.slow_streak,
            }
        }
    }

    pub fn reset(&mut self) {
        self.slow_streak = 0;
    }
}

/// What the first-run benchmark found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchmarkVerdict {
    /// Glass runs within budget.
    Smooth,
    /// Glass misses the budget: suggest performance mode.
    SuggestPerformanceMode,
    /// Too few frames to tell (the window was hidden, or the app paused).
    Inconclusive,
}

pub fn benchmark_verdict(stats: &FrameStats) -> BenchmarkVerdict {
    if stats.frames < MIN_BENCHMARK_FRAMES {
        BenchmarkVerdict::Inconclusive
    } else if stats.p90_us > stats.budget_us {
        BenchmarkVerdict::SuggestPerformanceMode
    } else {
        BenchmarkVerdict::Smooth
    }
}

/// Whether performance mode is on: the user's choice, or in auto mode the
/// monitor's finding.
pub fn effective(mode: PerformanceMode, auto_engaged: bool) -> bool {
    match mode {
        PerformanceMode::On => true,
        PerformanceMode::Off => false,
        PerformanceMode::Auto => auto_engaged,
    }
}

/// Whether the UI should measure frames for the monitor.
pub fn monitoring(mode: PerformanceMode, auto_engaged: bool) -> bool {
    mode == PerformanceMode::Auto && !auto_engaged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_is_one_refresh_interval() {
        // (refresh Hz, budget µs)
        let table = [
            (60.0, 16_667),
            (120.0, 8_333),
            (90.0, 11_111),
            (144.0, 8_333),
            (24.0, 33_333),
            (0.0, 16_667),
            (f64::NAN, 16_667),
        ];
        for (hz, budget) in table {
            assert_eq!(budget_us(hz), budget, "{hz} Hz");
        }
    }

    #[test]
    fn stats_use_nearest_rank_percentiles() {
        let costs: Vec<u32> = (1..=100).map(|i| i * 1000).collect();
        let s = frame_stats(&costs, 60.0);
        assert_eq!(s.frames, 100);
        assert_eq!(s.p50_us, 50_000);
        assert_eq!(s.p90_us, 90_000);
        assert_eq!(s.p99_us, 99_000);
        assert_eq!(s.worst_us, 100_000);
        assert_eq!(s.over_budget, 84, "frames over 16.667 ms");
        assert_eq!(frame_stats(&[], 60.0).p90_us, 0);
    }

    fn window(frames: usize, fast_us: u32, slow_us: u32, slow_count: usize) -> FrameStats {
        let mut costs = vec![fast_us; frames - slow_count];
        costs.extend(std::iter::repeat_n(slow_us, slow_count));
        frame_stats(&costs, 60.0)
    }

    #[test]
    fn a_window_is_slow_when_more_than_one_frame_in_ten_misses() {
        // (frames, slow frames, slow?)
        let table = [
            (120, 0, false),
            (120, 12, false), // exactly 10%: p90 still on time
            (120, 13, true),
            (120, 120, true),
            (59, 59, false), // too few frames to judge
            (60, 60, true),
        ];
        for (frames, slow, expected) in table {
            let s = window(frames, 8_000, 25_000, slow);
            assert_eq!(s.is_slow(), expected, "{frames} frames, {slow} slow");
        }
    }

    #[test]
    fn the_monitor_engages_after_three_slow_windows_in_a_row() {
        let slow = window(120, 8_000, 25_000, 60);
        let fine = window(120, 8_000, 25_000, 0);
        let tiny = window(10, 8_000, 25_000, 10);
        // (window, verdict)
        let script = [
            (slow, MonitorVerdict::Slow { streak: 1 }),
            (slow, MonitorVerdict::Slow { streak: 2 }),
            (tiny, MonitorVerdict::Skipped),
            (fine, MonitorVerdict::Fine),
            (slow, MonitorVerdict::Slow { streak: 1 }),
            (slow, MonitorVerdict::Slow { streak: 2 }),
            (slow, MonitorVerdict::Engage),
            (slow, MonitorVerdict::Slow { streak: 1 }),
        ];
        let mut monitor = FrameMonitor::default();
        for (i, (stats, verdict)) in script.into_iter().enumerate() {
            assert_eq!(monitor.observe(&stats), verdict, "window {i}");
        }
    }

    #[test]
    fn benchmark_verdicts() {
        // (frames, slow frames, verdict)
        let table = [
            (90, 0, BenchmarkVerdict::Smooth),
            (90, 30, BenchmarkVerdict::SuggestPerformanceMode),
            (20, 20, BenchmarkVerdict::Inconclusive),
        ];
        for (frames, slow, verdict) in table {
            assert_eq!(
                benchmark_verdict(&window(frames, 8_000, 25_000, slow)),
                verdict,
                "{frames} frames, {slow} slow"
            );
        }
    }

    #[test]
    fn effective_and_monitoring() {
        use PerformanceMode::*;
        // (mode, auto engaged, on, monitoring)
        let table = [
            (Auto, false, false, true),
            (Auto, true, true, false),
            (On, false, true, false),
            (On, true, true, false),
            (Off, false, false, false),
            (Off, true, false, false),
        ];
        for (mode, engaged, on, watching) in table {
            assert_eq!(effective(mode, engaged), on, "{mode:?} {engaged}");
            assert_eq!(monitoring(mode, engaged), watching, "{mode:?} {engaged}");
        }
    }
}
