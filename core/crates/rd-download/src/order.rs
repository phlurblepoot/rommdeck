//! The queue's order and speed (design 02 §2.6, 05 §5.5): reordering the
//! games waiting to download, and the smoothed transfer rate with the time
//! left. Pure functions; the manager applies them.
//!
//! **Order.** Running downloads stay on top and are never interrupted. The
//! games after them, queued or paused, wait in one order: highest priority
//! first, then the oldest. A paused game keeps its place (the workers skip
//! it), and failed games come last. Moving a waiting game renumbers the
//! waiting games' priorities from `n - 1` (first) down to `0` (last), so a
//! game queued later (priority 0, newer) joins at the end and "Play now"
//! (the highest priority plus one) still jumps ahead of everything.

/// `order` with `game` moved to position `to` (clamped to the end). None
/// when `game` is not in `order`.
pub fn moved(order: &[i64], game: i64, to: usize) -> Option<Vec<i64>> {
    let from = order.iter().position(|&g| g == game)?;
    let mut out = order.to_vec();
    out.remove(from);
    let to = to.min(out.len());
    out.insert(to, game);
    Some(out)
}

/// The priority of each game in a waiting order: the first gets the
/// highest, `n - 1`, and the last gets `0`.
pub fn priorities(order: &[i64]) -> Vec<(i64, i32)> {
    let n = order.len();
    order
        .iter()
        .enumerate()
        .map(|(i, &g)| (g, i32::try_from(n - 1 - i).unwrap_or(i32::MAX)))
        .collect()
}

/// How quickly the smoothed rate follows a change of speed, in milliseconds.
pub const RATE_TIME_CONSTANT_MS: f64 = 3000.0;
/// Samples closer together than this are skipped: too short to measure.
pub const MIN_SAMPLE_GAP_MS: u64 = 100;
/// A transfer that has received nothing for this long has no known speed.
pub const STALLED_AFTER_MS: u64 = 5000;

/// A download's speed: an exponentially weighted moving average of the
/// bytes per second between samples, so a short burst or pause does not
/// make the time left jump about.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RateMeter {
    /// The last sample: bytes received so far and when (ms on any clock).
    last: Option<(u64, u64)>,
    /// When bytes last arrived.
    last_progress_ms: u64,
    rate: Option<f64>,
}

impl RateMeter {
    /// Record that `bytes` have been received in all by `at_ms`; returns the
    /// smoothed rate in bytes per second, once there is one.
    pub fn sample(&mut self, bytes: u64, at_ms: u64) -> Option<u64> {
        match self.last {
            None => {
                self.last = Some((bytes, at_ms));
                self.last_progress_ms = at_ms;
            }
            // The transfer started over (a file is fetched again): measure afresh.
            Some((prev, _)) if bytes < prev => {
                *self = Self::default();
                self.last = Some((bytes, at_ms));
                self.last_progress_ms = at_ms;
            }
            Some((prev, prev_ms)) => {
                let gap = at_ms.saturating_sub(prev_ms);
                if gap >= MIN_SAMPLE_GAP_MS {
                    let instant = (bytes - prev) as f64 * 1000.0 / gap as f64;
                    let alpha = 1.0 - (-(gap as f64) / RATE_TIME_CONSTANT_MS).exp();
                    self.rate = Some(match self.rate {
                        None => instant,
                        Some(r) => r + alpha * (instant - r),
                    });
                    self.last = Some((bytes, at_ms));
                    if bytes > prev {
                        self.last_progress_ms = at_ms;
                    }
                }
            }
        }
        self.rate_at(at_ms)
    }

    /// The smoothed rate at `now_ms`: None before two samples, and when
    /// nothing has arrived for [`STALLED_AFTER_MS`].
    pub fn rate_at(&self, now_ms: u64) -> Option<u64> {
        let rate = self.rate?;
        if now_ms.saturating_sub(self.last_progress_ms) >= STALLED_AFTER_MS || rate < 1.0 {
            return None;
        }
        Some(rate.round() as u64)
    }
}

/// Seconds left for `remaining` bytes at `bytes_per_sec`, rounded up; None
/// without a rate.
pub fn eta_secs(remaining: u64, bytes_per_sec: Option<u64>) -> Option<u64> {
    let rate = bytes_per_sec.filter(|&r| r > 0)?;
    Some(remaining.div_ceil(rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (order, game, to, the order after it moved).
    type MoveCase<'a> = (&'a [i64], i64, usize, Option<&'a [i64]>);
    /// (order, each game's priority).
    type PriorityCase<'a> = (&'a [i64], &'a [(i64, i32)]);

    #[test]
    fn moving_a_game_in_the_waiting_order() {
        // (order, game, to, result)
        let table: &[MoveCase] = &[
            (&[1, 2, 3, 4], 3, 0, Some(&[3, 1, 2, 4])),
            (&[1, 2, 3, 4], 1, 3, Some(&[2, 3, 4, 1])),
            (&[1, 2, 3, 4], 1, 99, Some(&[2, 3, 4, 1])),
            (&[1, 2, 3, 4], 2, 1, Some(&[1, 2, 3, 4])),
            (&[1, 2, 3, 4], 4, 2, Some(&[1, 2, 4, 3])),
            (&[1, 2, 3, 4], 2, 2, Some(&[1, 3, 2, 4])),
            (&[7], 7, 0, Some(&[7])),
            (&[1, 2], 9, 0, None),
            (&[], 1, 0, None),
        ];
        for (order, game, to, want) in table {
            assert_eq!(
                moved(order, *game, *to).as_deref(),
                *want,
                "{order:?} move {game} to {to}"
            );
        }
    }

    #[test]
    fn priorities_count_down_to_zero() {
        // (order, priorities)
        let table: &[PriorityCase] = &[
            (&[], &[]),
            (&[5], &[(5, 0)]),
            (&[3, 1, 2], &[(3, 2), (1, 1), (2, 0)]),
        ];
        for (order, want) in table {
            assert_eq!(priorities(order), want.to_vec(), "{order:?}");
        }
    }

    #[test]
    fn the_rate_is_smoothed_and_forgets_stalls() {
        let mut m = RateMeter::default();
        // (bytes so far, at ms, rate reported)
        let table: &[(u64, u64, Option<u64>)] = &[
            (0, 0, None),
            // Too soon after the last sample: skipped.
            (500, 50, None),
            // 1000 bytes in 1 s: the first rate is taken as it is.
            (1000, 1000, Some(1000)),
            // 3000 bytes in 1 s: the average moves part of the way.
            (4000, 2000, Some(1567)),
            // Steady at 3000/s: closing in.
            (7000, 3000, Some(1973)),
            (10_000, 4000, Some(2264)),
            // Nothing arrives: the rate falls.
            (10_000, 5000, Some(1622)),
            // Over five seconds without a byte: no speed is known.
            (10_000, 9000, None),
            // Bytes again: a rate, though a low one.
            (11_000, 10_000, Some(590)),
        ];
        for (i, (bytes, at, want)) in table.iter().enumerate() {
            assert_eq!(m.sample(*bytes, *at), *want, "sample {i}: {bytes} at {at}");
        }
        assert_eq!(m.rate_at(16_000), None, "stalled since 10 s");

        // A transfer that starts over is measured afresh.
        let mut m = RateMeter::default();
        m.sample(0, 0);
        m.sample(5000, 1000);
        assert_eq!(m.sample(100, 1200), None);
        assert_eq!(m.sample(2100, 2200), Some(2000));
    }

    #[test]
    fn time_left_rounds_up() {
        // (remaining, rate, eta)
        let table = [
            (0, Some(100), Some(0)),
            (1000, Some(100), Some(10)),
            (1001, Some(100), Some(11)),
            (1000, Some(0), None),
            (1000, None, None),
        ];
        for (remaining, rate, want) in table {
            assert_eq!(eta_secs(remaining, rate), want, "{remaining} at {rate:?}");
        }
    }
}
