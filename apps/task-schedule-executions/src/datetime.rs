//! UTC datetime parsing and formatting matching `Utopia\Database\DateTime`.

use php_std::datetime::{DateTime as PhpDateTime, TzInfo};
use time::{OffsetDateTime, UtcOffset};

/// Formats `moment` in UTC as `YYYY-MM-DD HH:MM:SS.mmm` (`Utopia\Database\DateTime::format()`).
pub fn format_db(moment: OffsetDateTime) -> String {
    let utc = moment.to_offset(UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second(),
        utc.millisecond(),
    )
}

/// Formats `moment` in UTC as `YYYY-MM-DDTHH:MM:SS.mmm+00:00` (`Utopia\Database\DateTime::formatTz()`).
pub fn format_tz(moment: OffsetDateTime) -> String {
    let utc = moment.to_offset(UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}+00:00",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second(),
        utc.millisecond(),
    )
}

/// Formats `moment` in UTC matching PHP's `DateTimeImmutable::format('c')` (`YYYY-MM-DDTHH:MM:SS+00:00`).
pub fn format_rfc3339_seconds(moment: OffsetDateTime) -> String {
    let utc = moment.to_offset(UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second(),
    )
}

/// Parses a datetime string into UTC matching PHP's `new \DateTimeImmutable($stamp)` under UTC,
/// including minute-precision ISO-8601 timestamps accepted by `Executions\Create` (`scheduledAt`).
pub fn parse_datetime(raw: &str) -> Option<OffsetDateTime> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let parsed = PhpDateTime::new(trimmed.as_bytes(), None, &TzInfo::utc()).ok()?;
    let instant = OffsetDateTime::from_unix_timestamp(parsed.timestamp()).ok()?;
    if !(1..=9999).contains(&instant.year()) {
        return None;
    }
    let microseconds = u32::try_from(parsed.microsecond()).ok()?;
    instant.replace_microsecond(microseconds).ok()
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::{format_db, format_rfc3339_seconds, format_tz, parse_datetime};

    #[test]
    fn formats_and_parses_appwrite_datetimes() {
        let dt = datetime!(2026-12-17 15:04:05.678 UTC);
        assert_eq!(format_db(dt), "2026-12-17 15:04:05.678");
        assert_eq!(format_tz(dt), "2026-12-17T15:04:05.678+00:00");
        assert_eq!(format_rfc3339_seconds(dt), "2026-12-17T15:04:05+00:00");

        assert_eq!(parse_datetime("2026-12-17 15:04:05.678"), Some(dt));
        assert_eq!(parse_datetime("2026-12-17T15:04:05.678+00:00"), Some(dt));
        assert_eq!(parse_datetime("2026-12-17T15:04:05.678Z"), Some(dt));
        assert_eq!(parse_datetime("2026-12-17 17:04:05.678+02:00"), Some(dt));
        assert_eq!(parse_datetime("2026-12-17 15:04:05"), Some(datetime!(2026-12-17 15:04:05 UTC)));
        assert_eq!(parse_datetime("2026-12-17T15:04Z"), Some(datetime!(2026-12-17 15:04:00 UTC)));
        assert_eq!(parse_datetime("2026-12-17T17:04+02:00"), Some(datetime!(2026-12-17 15:04:00 UTC)));
        assert_eq!(parse_datetime("2026-12-17T09:34-05:30"), Some(datetime!(2026-12-17 15:04:00 UTC)));
        assert_eq!(parse_datetime("2026-12-17 15:04"), Some(datetime!(2026-12-17 15:04:00 UTC)));
        assert_eq!(parse_datetime("2026-12-17"), Some(datetime!(2026-12-17 00:00:00 UTC)));
        assert_eq!(parse_datetime(""), None);
        assert_eq!(parse_datetime("0000-00-00 00:00:00"), None);
        assert_eq!(parse_datetime("not-a-date"), None);
        assert_eq!(parse_datetime("2026-12-17T15:04+-1:00"), None);
        assert_eq!(parse_datetime("2026-+1-+2"), None);
    }
}
