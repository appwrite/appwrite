//! [`Timestamp`]: a date as a typed value.

use time::{Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

use crate::value::{self, Value};

/// A UTC date and time, as a document's date attribute holds it: `Copy` and
/// ordered, so it compares and shifts without parsing. Written in the
/// database format ([`super::FORMAT_DB`]) and shown in the API's
/// ([`super::FORMAT_TZ`]), both to the millisecond.
///
/// ```
/// use utopia_database::datetime::Timestamp;
///
/// let at = Timestamp::parse("2024-01-02T05:04:05.123+02:00").unwrap();
/// assert_eq!(at.format(), "2024-01-02 03:04:05.123");
/// assert_eq!(at.add_seconds(60).format_tz(), "2024-01-02T03:05:05.123+00:00");
/// assert!(at < Timestamp::now());
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(PrimitiveDateTime);

/// The first and last moments a SQL `DATETIME` can hold.
const FIRST: PrimitiveDateTime = match Date::from_calendar_date(1, Month::January, 1) {
    Ok(date) => PrimitiveDateTime::new(date, Time::MIDNIGHT),
    Err(_) => panic!("year 1 is a date"),
};
const LAST: PrimitiveDateTime = match Date::from_calendar_date(9999, Month::December, 31) {
    Ok(date) => PrimitiveDateTime::new(date, Time::MAX),
    Err(_) => panic!("year 9999 is a date"),
};

impl Timestamp {
    /// The current time to the millisecond (`DateTime::now()`).
    pub fn now() -> Self {
        let now = utc(OffsetDateTime::now_utc());
        Timestamp(now.replace_millisecond(now.millisecond()).unwrap_or(now))
    }

    /// `new \DateTime($input)` in UTC, as `Utopia\Database\DateTime` reads a
    /// document's dates: any form PHP accepts (`Y-m-d`, `Y-m-d H:i:s.v`, ISO
    /// 8601 with an offset, ...), with PHP's microseconds. `None` for an
    /// empty value, one PHP refuses, or one whose UTC instant falls outside
    /// years 1 to 9999, which no SQL `DATETIME` holds.
    pub fn parse(input: &str) -> Option<Self> {
        let input = input.trim();
        if input.is_empty() {
            return None;
        }
        let parsed =
            php_std::datetime::DateTime::new(input.as_bytes(), None, &php_std::datetime::TzInfo::utc()).ok()?;
        let instant = OffsetDateTime::from_unix_timestamp(parsed.timestamp()).ok()?;
        let microseconds = u32::try_from(parsed.microsecond()).ok()?;
        let at = utc(instant);
        if !(1..=9999).contains(&at.year()) {
            return None;
        }
        at.replace_microsecond(microseconds).ok().map(Timestamp)
    }

    /// A document's date attribute (the `datetime` filter's output): `None`
    /// when unset or not a date.
    pub fn of(value: Option<&Value>) -> Option<Self> {
        value.and_then(value::as_str).and_then(Self::parse)
    }

    /// `seconds` later (earlier when negative), saturating
    /// (`DateTime::addSeconds()`).
    pub fn add_seconds(self, seconds: i64) -> Self {
        Timestamp(self.0.saturating_add(Duration::seconds(seconds)))
    }

    /// In the database format, `Y-m-d H:i:s.v` (`DateTime::format()`).
    pub fn format(&self) -> String {
        let at = &self.0;
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
            at.year(),
            u8::from(at.month()),
            at.day(),
            at.hour(),
            at.minute(),
            at.second(),
            at.millisecond()
        )
    }

    /// In the API format, `Y-m-d\TH:i:s.v+00:00` (`DateTime::formatTz()`).
    pub fn format_tz(&self) -> String {
        let at = &self.0;
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}+00:00",
            at.year(),
            u8::from(at.month()),
            at.day(),
            at.hour(),
            at.minute(),
            at.second(),
            at.millisecond()
        )
    }

    /// Seconds since the Unix epoch.
    pub fn unix(&self) -> i64 {
        self.0.assume_utc().unix_timestamp()
    }
}

/// The same moment in UTC, to the nanosecond. One outside years 1 to 9999, which
/// no SQL `DATETIME` holds, becomes the nearest moment inside them.
///
/// ```
/// use time::macros::datetime;
/// use utopia_database::datetime::Timestamp;
///
/// let at = Timestamp::from(datetime!(2024-01-02 05:04:05.123 +2));
/// assert_eq!(at.format(), "2024-01-02 03:04:05.123");
/// ```
impl From<OffsetDateTime> for Timestamp {
    fn from(at: OffsetDateTime) -> Self {
        let year = at.year();
        // `None` is past what `time` represents, which only an offset at either end reaches.
        let at = at.checked_to_offset(UtcOffset::UTC).map(|at| PrimitiveDateTime::new(at.date(), at.time()));
        Timestamp(at.unwrap_or(if year > 0 { LAST } else { FIRST }).clamp(FIRST, LAST))
    }
}

/// The same moment, at UTC.
impl From<Timestamp> for OffsetDateTime {
    fn from(at: Timestamp) -> Self {
        at.0.assume_utc()
    }
}

/// The date as a document attribute is written ([`Timestamp::format`]).
impl From<Timestamp> for Value {
    fn from(at: Timestamp) -> Value {
        Value::from(at.format().as_str())
    }
}

/// An instant at UTC, without its offset.
fn utc(at: OffsetDateTime) -> PrimitiveDateTime {
    let at = at.to_offset(UtcOffset::UTC);
    PrimitiveDateTime::new(at.date(), at.time())
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    fn stored(input: &str) -> Option<String> {
        Timestamp::parse(input).map(|at| at.format())
    }

    #[test]
    fn formats() {
        let at = Timestamp::parse("2024-01-02 03:04:05.6").unwrap();
        assert_eq!(at.format(), "2024-01-02 03:04:05.600");
        assert_eq!(at.format_tz(), "2024-01-02T03:04:05.600+00:00");
        assert_eq!(stored("2024-01-02T05:04:05.123+02:00").as_deref(), Some("2024-01-02 03:04:05.123"));
        assert_eq!(stored("2024-01-02").as_deref(), Some("2024-01-02 00:00:00.000"));
        assert!(Timestamp::parse("nope").is_none());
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
            ("2024-01-02T03:04Z", "2024-01-02 03:04:00.000"),
            ("2024-01-02T03:04-05:30", "2024-01-02 08:34:00.000"),
            ("2024-01-02T03:04:05+24:00", "2024-01-01 03:04:05.000"),
        ];
        for (input, expected) in cases {
            assert_eq!(stored(input).as_deref(), Some(expected), "{input}");
        }
        for refused in [
            "",
            "   ",
            "nope",
            "2024-13-01",
            "0000-00-00 00:00:00",
            "2024-01-02T03:04+-1:00",
            "2024-+1-+2",
            "9999-12-31T23:00:00-02:00",
        ] {
            assert!(Timestamp::parse(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn now_is_milliseconds_and_unix_round_trips() {
        assert_eq!(Timestamp::now().0.nanosecond() % 1_000_000, 0);
        let epoch = Timestamp::parse("1970-01-01").unwrap();
        assert_eq!(epoch.unix(), 0);
        assert_eq!(epoch.add_seconds(90).format(), "1970-01-01 00:01:30.000");
    }

    #[test]
    fn converts_to_and_from_an_instant() {
        let instant = datetime!(2026-12-17 17:04:05.678912345 +2);
        let at = Timestamp::from(instant);
        assert_eq!(at.format(), "2026-12-17 15:04:05.678");
        assert_eq!(OffsetDateTime::from(at), instant);
        assert_eq!(OffsetDateTime::from(at).offset(), UtcOffset::UTC);
        let parsed = Timestamp::parse("2026-12-17 17:04:05.678912+02:00").unwrap();
        assert_eq!(Timestamp::from(OffsetDateTime::from(parsed)), parsed);
    }

    #[test]
    fn an_instant_no_datetime_holds_becomes_the_nearest_one() {
        for late in [datetime!(9999-12-31 23:00 -2), datetime!(9999-12-31 23:59:59.999999999 UTC)] {
            assert_eq!(Timestamp::from(late).format(), "9999-12-31 23:59:59.999");
        }
        for early in [datetime!(0001-01-01 00:00 +2), datetime!(0000-06-01 00:00 UTC), datetime!(-9999-01-01 00:00 +2)]
        {
            assert_eq!(Timestamp::from(early).format(), "0001-01-01 00:00:00.000");
        }
    }

    #[test]
    fn formats_as_the_text_functions_do() {
        for input in ["2024-01-02 01:04:05.678", "2024-02-29 23:59:59.999", "1970-01-01", "2024-01-02T03:04:05+02:00"] {
            let at = Timestamp::parse(input).unwrap();
            assert_eq!(at.format(), super::super::set_timezone(input).unwrap(), "{input}");
            assert_eq!(Some(at.format_tz()), super::super::format_tz(Some(&at.format())), "{input}");
        }
    }
}
