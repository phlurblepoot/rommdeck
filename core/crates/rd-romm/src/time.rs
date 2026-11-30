//! Timestamp parsing that tolerates RomM's quirks.
//!
//! RomM normally sends ISO 8601 with a UTC offset, but some values have been
//! seen without a zone (NeoStation hit this). A zone-less value is RomM's UTC,
//! so it is read as UTC, never as device-local time. Python's `str(datetime)`
//! form with a space instead of `T` is accepted too.

use chrono::{DateTime, NaiveDate, NaiveDateTime, SecondsFormat, Utc};
use serde::{Deserialize, Deserializer, Serializer};

/// Parse a RomM timestamp. Returns `None` for anything unrecognisable.
///
/// Accepted forms (with optional fractional seconds):
/// `2026-11-30T17:43:41+00:00`, `…Z`, `…+0100`, `2026-11-30 17:43:41+00:00`,
/// `2026-11-30T17:43:41` (zone-less, read as UTC) and `2026-11-30` (midnight UTC).
pub fn parse_datetime(input: &str) -> Option<DateTime<Utc>> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    // Python's isoformat with a space separator, or an offset without a colon.
    let normalised = s.replacen(' ', "T", 1);
    if let Ok(dt) = DateTime::parse_from_rfc3339(&normalised) {
        return Some(dt.with_timezone(&Utc));
    }
    for fmt in ["%Y-%m-%dT%H:%M:%S%.f%z", "%Y-%m-%dT%H:%M%z"] {
        if let Ok(dt) = DateTime::parse_from_str(&normalised, fmt) {
            return Some(dt.with_timezone(&Utc));
        }
    }
    // Zone-less: RomM stores UTC, so read it as UTC.
    let naive = normalised.trim_end_matches(['Z', 'z']);
    for fmt in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(naive, fmt) {
            return Some(dt.and_utc());
        }
    }
    if let Ok(date) = NaiveDate::parse_from_str(naive, "%Y-%m-%d") {
        return date.and_hms_opt(0, 0, 0).map(|dt| dt.and_utc());
    }
    None
}

/// Format a timestamp the way RomM's query parameters want it: RFC 3339 with
/// an explicit UTC offset (`Z`) and microseconds when there are any.
pub fn format_query(dt: &DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

/// Format a timestamp truncated to whole seconds (play sessions are
/// de-duplicated on their start time, which the server truncates).
pub fn format_seconds(dt: &DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Serde helper: an optional, tolerant timestamp. Missing, `null`, empty and
/// unparseable values all become `None`.
pub(crate) mod opt {
    use super::*;

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<DateTime<Utc>>, D::Error> {
        let raw = Option::<serde_json::Value>::deserialize(d)?;
        Ok(match raw {
            Some(serde_json::Value::String(s)) => {
                let parsed = parse_datetime(&s);
                if parsed.is_none() {
                    tracing::debug!(value = %s, "ignoring unparseable timestamp");
                }
                parsed
            }
            // Epoch seconds or milliseconds, should a field ever arrive that way.
            Some(serde_json::Value::Number(n)) => n.as_i64().and_then(|v| {
                if v.abs() > 100_000_000_000 {
                    DateTime::from_timestamp_millis(v)
                } else {
                    DateTime::from_timestamp(v, 0)
                }
            }),
            _ => None,
        })
    }

    pub fn serialize<S: Serializer>(v: &Option<DateTime<Utc>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(dt) => s.serialize_str(&format_query(dt)),
            None => s.serialize_none(),
        }
    }
}

/// Serde helper: a required timestamp serialised as RFC 3339 UTC.
pub(crate) mod required {
    use super::*;

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        let s = String::deserialize(d)?;
        parse_datetime(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid timestamp {s:?}")))
    }

    pub fn serialize<S: Serializer>(v: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format_query(v))
    }
}

/// Serde helper: a required timestamp serialised in whole seconds.
pub(crate) mod seconds {
    use super::*;

    pub fn serialize<S: Serializer>(v: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format_seconds(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
        super::required::deserialize(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, s).unwrap()
    }

    #[test]
    fn parses_offsets_and_naive_values_as_utc() {
        let cases = [
            ("2026-11-30T17:43:41+00:00", utc(2026, 11, 30, 17, 43, 41)),
            ("2026-11-30T17:43:41Z", utc(2026, 11, 30, 17, 43, 41)),
            ("2026-11-30T18:43:41+01:00", utc(2026, 11, 30, 17, 43, 41)),
            ("2026-11-30T18:43:41+0100", utc(2026, 11, 30, 17, 43, 41)),
            ("2026-11-30 17:43:41+00:00", utc(2026, 11, 30, 17, 43, 41)),
            ("2026-11-30T17:43:41", utc(2026, 11, 30, 17, 43, 41)),
            ("2026-11-30 17:43:41", utc(2026, 11, 30, 17, 43, 41)),
            ("2026-11-30", utc(2026, 11, 30, 0, 0, 0)),
        ];
        for (input, want) in cases {
            assert_eq!(parse_datetime(input), Some(want), "{input}");
        }
        let micro = parse_datetime("2026-11-30T18:11:33.385369").unwrap();
        assert_eq!(micro.timestamp_subsec_micros(), 385_369);
        assert_eq!(micro.timezone(), Utc);
        assert_eq!(parse_datetime("yesterday"), None);
        assert_eq!(parse_datetime(""), None);
    }

    #[test]
    fn formats_for_queries() {
        let dt = utc(2026, 11, 30, 17, 43, 41);
        assert_eq!(format_query(&dt), "2026-11-30T17:43:41Z");
        let micro = parse_datetime("2026-11-30T17:43:41.250+00:00").unwrap();
        assert_eq!(format_query(&micro), "2026-11-30T17:43:41.250Z");
        assert_eq!(format_seconds(&micro), "2026-11-30T17:43:41Z");
    }
}
