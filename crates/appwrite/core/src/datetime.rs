//! Dates of Appwrite's documents, in the formats of `Utopia\Database\DateTime`.
//!
//! * storage format: `Y-m-d H:i:s.v` (UTC), what a document is written with
//! * API format (`formatTz`): `Y-m-d\TH:i:s.vP`, always `+00:00`, what a
//!   read document holds (the `datetime` filter) and responses show

use time::{Duration, OffsetDateTime, PrimitiveDateTime, UtcOffset};

/// A UTC date and time, without an offset: how documents hold dates.
pub type DateTime = PrimitiveDateTime;

/// Current UTC time truncated to milliseconds (`DateTime::now()`).
pub fn now() -> DateTime {
    truncate(utc(OffsetDateTime::now_utc()))
}

/// Drops sub-millisecond precision (TIMESTAMP(3) semantics).
pub fn truncate(dt: DateTime) -> DateTime {
    dt.replace_millisecond(dt.millisecond()).unwrap_or(dt)
}

/// `Y-m-d H:i:s.v`.
pub fn format_db(dt: &DateTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        dt.year(),
        u8::from(dt.month()),
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second(),
        dt.millisecond()
    )
}

/// `Y-m-d\TH:i:s.v+00:00`.
pub fn format_tz(dt: &DateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}+00:00",
        dt.year(),
        u8::from(dt.month()),
        dt.day(),
        dt.hour(),
        dt.minute(),
        dt.second(),
        dt.millisecond()
    )
}

/// Adds seconds (`DateTime::addSeconds`).
pub fn add_seconds(dt: DateTime, seconds: i64) -> DateTime {
    dt.saturating_add(Duration::seconds(seconds))
}

/// `new \DateTime($input)` in UTC, as `Utopia\Database\DateTime` reads a document's dates:
/// any form PHP accepts (`Y-m-d`, `Y-m-d H:i:s.v`, ISO 8601 with an offset, ...), normalised
/// to UTC with PHP's microseconds. `None` for an empty value, one PHP refuses, or one whose UTC
/// instant falls outside years 1 to 9999, which no SQL `DATETIME` holds.
pub fn parse(input: &str) -> Option<DateTime> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let parsed = php_std::datetime::DateTime::new(s.as_bytes(), None, &php_std::datetime::TzInfo::utc()).ok()?;
    let instant = OffsetDateTime::from_unix_timestamp(parsed.timestamp()).ok()?;
    let micros = u32::try_from(parsed.microsecond()).ok()?;
    let at = utc(instant);
    if !(1..=9999).contains(&at.year()) {
        return None;
    }
    at.replace_microsecond(micros).ok()
}

/// An instant at UTC, as a document holds it.
fn utc(dt: OffsetDateTime) -> DateTime {
    let dt = dt.to_offset(UtcOffset::UTC);
    PrimitiveDateTime::new(dt.date(), dt.time())
}

/// Converts a stored value into the API format; invalid input is returned unchanged.
pub fn format_tz_str(stored: &str) -> String {
    match parse(stored) {
        Some(dt) => format_tz(&dt),
        None => stored.to_owned(),
    }
}

/// The UTC date of a Unix timestamp; the epoch when it is out of range.
pub fn from_unix(secs: i64) -> DateTime {
    utc(OffsetDateTime::from_unix_timestamp(secs).unwrap_or(OffsetDateTime::UNIX_EPOCH))
}

/// Seconds since the Unix epoch of a UTC date.
pub fn unix(dt: &DateTime) -> i64 {
    dt.assume_utc().unix_timestamp()
}

/// A document's date attribute (the `datetime` filter's output): `None`
/// when unset or not a date.
pub fn of(value: Option<&utopia_database::Value>) -> Option<DateTime> {
    value.and_then(utopia_database::value::as_str).and_then(parse)
}

/// A date as a document attribute is written (`Y-m-d H:i:s.v`).
pub fn value(dt: &DateTime) -> utopia_database::Value {
    utopia_database::Value::from(format_db(dt).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let dt = parse("2024-01-02 03:04:05.6").unwrap();
        assert_eq!(format_db(&dt), "2024-01-02 03:04:05.600");
        assert_eq!(format_tz(&dt), "2024-01-02T03:04:05.600+00:00");
        let dt = parse("2024-01-02T05:04:05.123+02:00").unwrap();
        assert_eq!(format_db(&dt), "2024-01-02 03:04:05.123");
        assert_eq!(format_db(&parse("2024-01-02").unwrap()), "2024-01-02 00:00:00.000");
        assert!(parse("nope").is_none());
    }

    #[test]
    fn every_accepted_form() {
        let cases = [
            ("2024-01-02T03:04:05Z", "2024-01-02 03:04:05.000"),
            ("2024-01-02T03:04:05.123456Z", "2024-01-02 03:04:05.123"),
            ("2024-01-02T03:04:05-0130", "2024-01-02 04:34:05.000"),
            ("2024-01-02 03:04:05.5+02:00", "2024-01-02 01:04:05.500"),
            ("2024-01-02 03:04:05+0200", "2024-01-02 01:04:05.000"),
            ("2024-01-02T03:04:05.250", "2024-01-02 03:04:05.250"),
            ("2024-01-02 03:04:05", "2024-01-02 03:04:05.000"),
            ("2024-01-02T03:04", "2024-01-02 03:04:00.000"),
            ("2024-01-02 03:04", "2024-01-02 03:04:00.000"),
            ("  2024-12-31 23:59:59.999  ", "2024-12-31 23:59:59.999"),
            // What PHP's own parser makes of looser input, as `new \DateTime()` does.
            ("2024-02-30", "2024-03-01 00:00:00.000"),
            ("2024-01-02 3:04", "2024-01-02 03:04:00.000"),
            ("2024-01-02 03:04+02:00", "2024-01-02 01:04:00.000"),
            ("2024-01-02T03:04:05+24:00", "2024-01-01 03:04:05.000"),
        ];
        for (input, stored) in cases {
            assert_eq!(parse(input).map(|d| format_db(&d)).as_deref(), Some(stored), "{input}");
        }
        for refused in ["", "   ", "nope", "2024-13-01", "9999-12-31T23:00:00-02:00"] {
            assert!(parse(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn now_is_milliseconds_and_unix_round_trips() {
        assert_eq!(now().nanosecond() % 1_000_000, 0);
        assert_eq!(format_db(&from_unix(0)), "1970-01-01 00:00:00.000");
        assert_eq!(unix(&from_unix(1_700_000_000)), 1_700_000_000);
        assert_eq!(format_db(&add_seconds(from_unix(0), 90)), "1970-01-01 00:01:30.000");
    }
}
