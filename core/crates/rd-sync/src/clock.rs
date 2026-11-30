//! Time source. Device clocks never decide anything (design 03 §3.2 rule 6):
//! times are only recorded for display and sent where the RomM API asks for
//! them. Tests inject a deterministic clock.

use std::sync::Mutex;

use chrono::{DateTime, Duration, SecondsFormat, Utc};

pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

/// The system clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// A test clock that moves forward by `step` on every reading, so every event
/// has a distinct, ordered time. Shared between simulated devices and the fake
/// server, it stands in for real time passing.
#[derive(Debug)]
pub struct TickingClock {
    now: Mutex<DateTime<Utc>>,
    step: Duration,
}

impl TickingClock {
    pub fn new(start: DateTime<Utc>, step: Duration) -> Self {
        Self {
            now: Mutex::new(start),
            step,
        }
    }

    /// Starts at 2026-01-01T00:00:00Z and ticks one second per reading.
    pub fn seconds() -> Self {
        Self::new(
            DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
                .expect("valid")
                .with_timezone(&Utc),
            Duration::seconds(1),
        )
    }

    /// Jump forward, e.g. to simulate a day passing.
    pub fn advance(&self, by: Duration) {
        let mut now = self.now.lock().expect("clock lock");
        *now += by;
    }
}

impl Clock for TickingClock {
    fn now(&self) -> DateTime<Utc> {
        let mut now = self.now.lock().expect("clock lock");
        *now += self.step;
        *now
    }
}

/// The database's timestamp format: ISO-8601 UTC with milliseconds and `Z`,
/// so timestamps sort as strings.
pub fn db_time(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Parse a database timestamp. Bad values read as the Unix epoch: timestamps
/// are only displayed, never decide.
pub fn parse_db_time(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or(DateTime::<Utc>::UNIX_EPOCH)
}

/// Truncate to whole seconds (RomM de-duplicates play sessions on whole-second
/// start times).
pub fn whole_seconds(t: DateTime<Utc>) -> DateTime<Utc> {
    DateTime::from_timestamp(t.timestamp(), 0).unwrap_or(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticking_clock_is_strictly_increasing() {
        let c = TickingClock::seconds();
        let a = c.now();
        let b = c.now();
        assert!(b > a);
    }

    #[test]
    fn db_time_round_trips_and_sorts() {
        let t = DateTime::parse_from_rfc3339("2026-03-04T05:06:07.890Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(db_time(t), "2026-03-04T05:06:07.890Z");
        assert_eq!(parse_db_time(&db_time(t)), t);
        assert_eq!(db_time(whole_seconds(t)), "2026-03-04T05:06:07.000Z");
    }
}
