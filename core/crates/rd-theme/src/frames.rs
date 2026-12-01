//! Frame-time measurement per page, for Milestone 2's acceptance numbers
//! (design 09 §9.6 item 12: "60 fps, frame times under 16.7 ms at the 99th
//! percentile, while scrolling Home and each library layout").
//!
//! The UI collects Flutter's `FrameTiming`s while measurement is on (the
//! "Show frame times" switch) and sends them here, tagged with the page they
//! were drawn on. A [`PageMeter`] keeps the current page's frames in
//! histograms and decides when to log:
//!
//! - **Leaving a page** logs the whole visit ([`ReportKind::Left`]).
//! - **While frames keep coming** (scrolling, an animation), every
//!   [`REPORT_INTERVAL_US`] of frame time on the page logs the frames since
//!   the last line ([`ReportKind::Interval`]), so a long scroll test gives
//!   several lines.
//! - Fewer than [`MIN_REPORT_FRAMES`] frames are not worth a line.
//!
//! A frame's cost is the larger of its build and raster times, as for the
//! performance-mode monitor ([`crate::perf`]). Each report gives the 50th,
//! 90th and 99th percentile costs, the worst frame, the build and raster
//! 99th percentiles (which thread is the problem), and the share of frames
//! over the display's budget (one refresh interval). It also says whether
//! the page met the acceptance target, which is 60 fps whatever the
//! display: a 99th percentile of at most [`TARGET_BUDGET_US`].
//!
//! Costs are counted in [`BUCKET_US`] buckets (up to [`MAX_TRACKED_US`];
//! slower frames share the last one), so a visit of any length takes the
//! same memory. A percentile is the upper edge of its bucket, or the worst
//! frame when it falls among the slowest: it never reads lower than the
//! frames were. The worst frame is exact.

use std::collections::VecDeque;
use std::fmt::Write as _;

use crate::perf::budget_us;

/// Width of a histogram bucket.
pub const BUCKET_US: u32 = 100;
/// Costs above this share the last bucket.
pub const MAX_TRACKED_US: u32 = 250_000;
/// Frame time on a page between two interval reports.
pub const REPORT_INTERVAL_US: u64 = 10_000_000;
/// A report needs at least this many frames.
pub const MIN_REPORT_FRAMES: u32 = 30;
/// The overlay's "now" numbers cover the latest frames, this many.
pub const LIVE_FRAMES: usize = 120;
/// The acceptance target: 60 fps on any display.
pub const TARGET_BUDGET_US: u32 = 16_667;

const BUCKETS: usize = (MAX_TRACKED_US / BUCKET_US) as usize + 1;

/// One frame as Flutter timed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Frame {
    pub build_us: u32,
    pub raster_us: u32,
    /// When its vsync started, in the engine's clock (microseconds).
    pub vsync_us: u64,
}

impl Frame {
    /// Build and raster run in parallel; the slower sets the frame rate.
    pub fn cost_us(&self) -> u32 {
        self.build_us.max(self.raster_us)
    }
}

/// Frame times counted in fixed buckets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Histogram {
    counts: Vec<u32>,
    frames: u32,
    worst_us: u32,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            counts: vec![0; BUCKETS],
            frames: 0,
            worst_us: 0,
        }
    }
}

impl Histogram {
    pub fn add(&mut self, us: u32) {
        let bucket = (us.min(MAX_TRACKED_US) / BUCKET_US) as usize;
        self.counts[bucket] += 1;
        self.frames += 1;
        self.worst_us = self.worst_us.max(us);
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn worst_us(&self) -> u32 {
        self.worst_us
    }

    /// The nearest-rank percentile `p` (0–1), as the upper edge of its
    /// bucket and never above the worst frame; the worst frame when it is
    /// in the last bucket (past [`MAX_TRACKED_US`]); 0 when empty.
    pub fn percentile(&self, p: f64) -> u32 {
        if self.frames == 0 {
            return 0;
        }
        let rank = ((p * f64::from(self.frames)).ceil() as u32).clamp(1, self.frames);
        let mut seen = 0;
        for (bucket, &count) in self.counts.iter().enumerate() {
            seen += count;
            if seen >= rank {
                if bucket == BUCKETS - 1 {
                    return self.worst_us;
                }
                let edge = (bucket as u32 + 1) * BUCKET_US;
                return edge.min(self.worst_us);
            }
        }
        self.worst_us
    }

    /// Frames that took longer than `budget_us`, counted exactly up to
    /// bucket precision (a bucket straddling the budget counts as over).
    pub fn over(&self, budget_us: u32) -> u32 {
        let first_over = (budget_us.min(MAX_TRACKED_US) / BUCKET_US) as usize;
        self.counts[first_over..].iter().sum()
    }
}

/// Frames counted three ways: cost, build and raster.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Tally {
    cost: Histogram,
    build: Histogram,
    raster: Histogram,
    first_vsync_us: Option<u64>,
    last_vsync_us: u64,
}

impl Tally {
    fn add(&mut self, f: &Frame) {
        self.cost.add(f.cost_us());
        self.build.add(f.build_us);
        self.raster.add(f.raster_us);
        self.first_vsync_us.get_or_insert(f.vsync_us);
        self.last_vsync_us = self.last_vsync_us.max(f.vsync_us);
    }

    fn span_us(&self) -> u64 {
        self.first_vsync_us
            .map_or(0, |first| self.last_vsync_us.saturating_sub(first))
    }

    fn summary(&self, refresh_hz: f64) -> FrameSummary {
        let budget = budget_us(refresh_hz);
        FrameSummary {
            frames: self.cost.frames(),
            budget_us: budget,
            p50_us: self.cost.percentile(0.50),
            p90_us: self.cost.percentile(0.90),
            p99_us: self.cost.percentile(0.99),
            worst_us: self.cost.worst_us(),
            build_p99_us: self.build.percentile(0.99),
            raster_p99_us: self.raster.percentile(0.99),
            over_budget: self.cost.over(budget),
            span_us: self.span_us(),
        }
    }
}

/// What a stretch of frames on one page looked like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameSummary {
    pub frames: u32,
    /// One refresh interval of the display.
    pub budget_us: u32,
    pub p50_us: u32,
    pub p90_us: u32,
    pub p99_us: u32,
    pub worst_us: u32,
    pub build_p99_us: u32,
    pub raster_p99_us: u32,
    /// Frames over the display's budget.
    pub over_budget: u32,
    /// From the first frame's vsync to the last one's.
    pub span_us: u64,
}

impl FrameSummary {
    /// The share of frames over the display's budget, in percent.
    pub fn over_budget_percent(&self) -> f64 {
        if self.frames == 0 {
            0.0
        } else {
            f64::from(self.over_budget) * 100.0 / f64::from(self.frames)
        }
    }

    /// The acceptance target: the 99th percentile at 60 fps or better.
    pub fn meets_target(&self) -> bool {
        self.frames > 0 && self.p99_us <= TARGET_BUDGET_US
    }
}

/// Why a report was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    /// [`REPORT_INTERVAL_US`] of frames while the page stayed on screen.
    Interval,
    /// The whole visit, when the page was left.
    Left,
}

/// One log line's worth.
#[derive(Debug, Clone, PartialEq)]
pub struct PageReport {
    pub page: String,
    pub kind: ReportKind,
    pub refresh_hz: f64,
    pub summary: FrameSummary,
}

fn ms(us: u32) -> f64 {
    f64::from(us) / 1000.0
}

impl PageReport {
    /// The log line, for example
    /// `home (left): 812 frames over 14.2 s; p50 4.1 ms, p90 7.0 ms,
    /// p99 12.9 ms, worst 31.2 ms; 0.6% over the 16.7 ms budget (60 Hz);
    /// build p99 3.2 ms, raster p99 12.7 ms; 60 fps target met`.
    pub fn log_line(&self) -> String {
        let s = &self.summary;
        let kind = match self.kind {
            ReportKind::Interval => "while on screen",
            ReportKind::Left => "left",
        };
        let mut line = format!(
            "{} ({kind}): {} frames over {:.1} s; p50 {:.1} ms, p90 {:.1} ms, p99 {:.1} ms, worst {:.1} ms; ",
            self.page,
            s.frames,
            s.span_us as f64 / 1_000_000.0,
            ms(s.p50_us),
            ms(s.p90_us),
            ms(s.p99_us),
            ms(s.worst_us),
        );
        let _ = write!(
            line,
            "{:.1}% over the {:.1} ms budget ({} Hz); build p99 {:.1} ms, raster p99 {:.1} ms; 60 fps target {}",
            s.over_budget_percent(),
            ms(s.budget_us),
            self.refresh_hz.round(),
            ms(s.build_p99_us),
            ms(s.raster_p99_us),
            if s.meets_target() { "met" } else { "missed" },
        );
        line
    }
}

/// What the overlay shows: the current page's latest frames and its visit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LiveFrames {
    pub page: String,
    pub refresh_hz: f64,
    /// The latest [`LIVE_FRAMES`] frames.
    pub now: FrameSummary,
    /// Every frame since the page was entered.
    pub visit: FrameSummary,
}

/// The current page's frames, and when to report them.
#[derive(Debug, Clone, Default)]
pub struct PageMeter {
    page: Option<String>,
    refresh_hz: f64,
    visit: Tally,
    interval: Tally,
    latest: VecDeque<Frame>,
}

impl PageMeter {
    /// Frames drawn on `page`. Returns the reports to log: the previous
    /// page's visit when `page` is another one, and an interval report when
    /// enough frame time has passed on this page.
    pub fn add(&mut self, page: &str, frames: &[Frame], refresh_hz: f64) -> Vec<PageReport> {
        let mut reports = Vec::new();
        if self.page.as_deref() != Some(page) {
            reports.extend(self.leave());
            self.page = Some(page.to_owned());
        }
        self.refresh_hz = refresh_hz;
        for f in frames {
            self.visit.add(f);
            self.interval.add(f);
            if self.latest.len() == LIVE_FRAMES {
                self.latest.pop_front();
            }
            self.latest.push_back(*f);
        }
        if self.interval.span_us() >= REPORT_INTERVAL_US {
            let interval = std::mem::take(&mut self.interval);
            if interval.cost.frames() >= MIN_REPORT_FRAMES {
                reports.push(self.report(ReportKind::Interval, &interval));
            } else {
                // Too few frames for a line (a mostly idle page): keep
                // counting from the latest.
                self.interval = Tally::default();
            }
        }
        reports
    }

    /// The page was left (or the app went to the background): its visit's
    /// report when it has enough frames. The meter starts empty.
    pub fn leave(&mut self) -> Option<PageReport> {
        let report = (self.visit.cost.frames() >= MIN_REPORT_FRAMES)
            .then(|| self.report(ReportKind::Left, &self.visit));
        *self = Self {
            refresh_hz: self.refresh_hz,
            ..Self::default()
        };
        report
    }

    /// The overlay's numbers; None before the first frame on a page.
    pub fn live(&self) -> Option<LiveFrames> {
        let page = self.page.clone()?;
        let mut now = Tally::default();
        for f in &self.latest {
            now.add(f);
        }
        Some(LiveFrames {
            page,
            refresh_hz: self.refresh_hz,
            now: now.summary(self.refresh_hz),
            visit: self.visit.summary(self.refresh_hz),
        })
    }

    fn report(&self, kind: ReportKind, tally: &Tally) -> PageReport {
        PageReport {
            page: self.page.clone().unwrap_or_default(),
            kind,
            refresh_hz: self.refresh_hz,
            summary: tally.summary(self.refresh_hz),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` frames of `build`/`raster` µs, one per 60 Hz vsync from `start`.
    fn frames(n: usize, build: u32, raster: u32, start_us: u64) -> Vec<Frame> {
        (0..n)
            .map(|i| Frame {
                build_us: build,
                raster_us: raster,
                vsync_us: start_us + i as u64 * 16_667,
            })
            .collect()
    }

    #[test]
    fn percentiles_are_bucket_upper_edges_never_above_the_worst() {
        // (costs µs, p, expected µs)
        let table: &[(&[u32], f64, u32)] = &[
            (&[], 0.99, 0),
            (&[4_050], 0.5, 4_050),
            (&[4_000, 4_000, 4_000], 0.99, 4_000),
            (&[1_000, 2_000, 3_000, 4_000], 0.5, 2_100),
            (&[1_000, 2_000, 3_000, 4_000], 0.75, 3_100),
            (&[1_000, 2_000, 3_000, 4_000], 0.99, 4_000),
            (&[16_650, 16_700], 0.99, 16_700),
            // Past the last bucket's start: the worst frame.
            (&[300_000, 10], 0.99, 300_000),
            (&[300_000, 260_000, 10], 0.5, 300_000),
        ];
        for (costs, p, expected) in table {
            let mut h = Histogram::default();
            for &c in *costs {
                h.add(c);
            }
            assert_eq!(h.percentile(*p), *expected, "{costs:?} at {p}");
        }
        // Nearest rank over 100 frames, as perf::frame_stats does.
        let mut h = Histogram::default();
        for i in 1..=100 {
            h.add(i * 1000);
        }
        assert_eq!(
            (h.percentile(0.5), h.percentile(0.9), h.percentile(0.99)),
            (50_100, 90_100, 99_100)
        );
        assert_eq!(h.worst_us(), 100_000);
    }

    #[test]
    fn frames_over_budget_count_the_buckets_past_it() {
        // (costs µs, budget µs, over)
        let table: &[(&[u32], u32, u32)] = &[
            (&[], 16_667, 0),
            (&[8_000, 12_000, 16_000], 16_667, 0),
            (&[8_000, 17_000, 30_000], 16_667, 2),
            // The bucket holding the budget counts as over: 16.6–16.7 ms.
            (&[16_650], 16_667, 1),
            (&[16_599], 16_667, 0),
            (&[9_000, 8_000], 8_333, 1),
            (&[400_000], 16_667, 1),
        ];
        for (costs, budget, over) in table {
            let mut h = Histogram::default();
            for &c in *costs {
                h.add(c);
            }
            assert_eq!(h.over(*budget), *over, "{costs:?} over {budget}");
        }
    }

    #[test]
    fn a_summary_takes_the_slower_thread_and_the_display_budget() {
        let mut t = Tally::default();
        // Raster-bound frames, then one slow build.
        for f in frames(99, 3_000, 9_000, 0) {
            t.add(&f);
        }
        t.add(&Frame {
            build_us: 20_000,
            raster_us: 5_000,
            vsync_us: 99 * 16_667,
        });
        // (refresh Hz, budget µs, over budget, over %)
        let table = [
            (60.0, 16_667, 1, 1.0),
            (120.0, 8_333, 100, 100.0),
            (0.0, 16_667, 1, 1.0),
        ];
        for (hz, budget, over, percent) in table {
            let s = t.summary(hz);
            assert_eq!(s.frames, 100);
            assert_eq!(s.budget_us, budget, "{hz} Hz");
            assert_eq!(s.over_budget, over, "{hz} Hz");
            assert!((s.over_budget_percent() - percent).abs() < 1e-9, "{hz} Hz");
            // Percentiles read as their bucket's upper edge, never above the
            // worst frame (rasters: 9 ms).
            assert_eq!((s.p50_us, s.p99_us, s.worst_us), (9_100, 9_100, 20_000));
            assert_eq!((s.build_p99_us, s.raster_p99_us), (3_100, 9_000));
            assert_eq!(s.span_us, 99 * 16_667);
        }
    }

    #[test]
    fn the_target_is_60_fps_at_the_99th_percentile_whatever_the_display() {
        // (p99 µs, frames, met?)
        let table = [
            (16_000, 100, true),
            (16_667, 100, true),
            (16_700, 100, false),
            (0, 0, false),
        ];
        for (p99, frames, met) in table {
            let s = FrameSummary {
                frames,
                budget_us: 8_333,
                p99_us: p99,
                ..FrameSummary::default()
            };
            assert_eq!(s.meets_target(), met, "p99 {p99} over {frames} frames");
        }
    }

    #[test]
    fn leaving_a_page_reports_its_visit_and_starts_the_next() {
        let mut m = PageMeter::default();
        assert!(m.add("home", &frames(40, 2_000, 6_000, 0), 60.0).is_empty());
        let reports = m.add("games/grid", &frames(10, 2_000, 4_000, 2_000_000), 60.0);
        assert_eq!(reports.len(), 1);
        let r = &reports[0];
        assert_eq!((r.page.as_str(), r.kind), ("home", ReportKind::Left));
        assert_eq!(r.summary.frames, 40);
        assert_eq!(r.summary.p99_us, 6_000);
        // Too short a visit says nothing.
        assert_eq!(m.leave(), None);
        assert_eq!(m.live(), None);
        // Nor does a page entered again with no frames.
        assert!(m.add("home", &[], 60.0).is_empty());
        assert_eq!(m.live().map(|l| l.visit.frames), Some(0));
    }

    #[test]
    fn a_long_stay_reports_every_interval_of_frame_time() {
        let mut m = PageMeter::default();
        let second = 1_000_000;
        // (start s, frames at 60 Hz, interval reports)
        let script = [
            (0, 300, 0), // 0–5 s
            (6, 300, 1), // to 11 s: past 10 s, one line for 600 frames
            (12, 10, 0),
            // Idle until 40 s: 10 s have passed, but 15 frames are too few
            // for a line, so counting starts again.
            (40, 5, 0),
            (41, 660, 1), // 11 s of scrolling: a line
        ];
        let mut lines = Vec::new();
        for (start, n, expected) in script {
            let r = m.add("home", &frames(n, 1_000, 5_000, start * second), 60.0);
            assert_eq!(r.len(), expected, "at {start} s");
            lines.extend(r);
        }
        assert!(lines.iter().all(|r| r.kind == ReportKind::Interval));
        assert_eq!(lines[0].summary.frames, 600);
        assert_eq!(lines[1].summary.frames, 660);
        let visit = m.leave().unwrap();
        assert_eq!(visit.kind, ReportKind::Left);
        assert_eq!(visit.summary.frames, 300 + 300 + 10 + 5 + 660);
    }

    #[test]
    fn the_overlay_sees_the_latest_frames_and_the_whole_visit() {
        let mut m = PageMeter::default();
        m.add("home", &frames(200, 1_000, 20_000, 0), 60.0);
        m.add("home", &frames(LIVE_FRAMES, 1_000, 4_000, 10_000_000), 60.0);
        let live = m.live().unwrap();
        assert_eq!(live.page, "home");
        assert_eq!(live.now.frames, LIVE_FRAMES as u32);
        assert_eq!(live.now.p99_us, 4_000);
        assert_eq!(live.visit.frames, 200 + LIVE_FRAMES as u32);
        assert_eq!(live.visit.p99_us, 20_000);
        assert_eq!(live.now.budget_us, 16_667);
    }

    #[test]
    fn the_log_line_says_what_the_acceptance_check_needs() {
        let report = PageReport {
            page: "games/carousel".into(),
            kind: ReportKind::Left,
            refresh_hz: 120.0,
            summary: FrameSummary {
                frames: 812,
                budget_us: 8_333,
                p50_us: 4_100,
                p90_us: 7_000,
                p99_us: 12_900,
                worst_us: 31_200,
                build_p99_us: 3_200,
                raster_p99_us: 12_700,
                over_budget: 41,
                span_us: 14_200_000,
            },
        };
        assert_eq!(
            report.log_line(),
            "games/carousel (left): 812 frames over 14.2 s; p50 4.1 ms, p90 7.0 ms, \
             p99 12.9 ms, worst 31.2 ms; 5.0% over the 8.3 ms budget (120 Hz); \
             build p99 3.2 ms, raster p99 12.7 ms; 60 fps target met"
        );
    }
}
