//! UTC datetime parsing and formatting matching `Utopia\Database\DateTime`.

use time::format_description::well_known::Rfc3339;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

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

/// Parses an ISO-8601/RFC-3339 or `YYYY-MM-DD[ T]HH:MM[:SS[.fff...]][offset]` string into UTC.
///
/// Matches PHP's `new \DateTimeImmutable($stamp)` under UTC default timezone, including
/// minute-precision ISO-8601 timestamps accepted by `Executions\Create` (`scheduledAt`).
pub fn parse_datetime(raw: &str) -> Option<OffsetDateTime> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(dt) = OffsetDateTime::parse(trimmed, &Rfc3339) {
        return Some(dt.to_offset(UtcOffset::UTC));
    }

    let bytes = trimmed.as_bytes();
    if bytes.len() < 10
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || bytes[4] != b'-'
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || bytes[7] != b'-'
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return None;
    }

    let year: i32 = trimmed[0..4].parse().ok()?;
    let month: u8 = trimmed[5..7].parse().ok()?;
    let day: u8 = trimmed[8..10].parse().ok()?;
    let month = Month::try_from(month).ok()?;
    let date = Date::from_calendar_date(year, month, day).ok()?;

    if bytes.len() == 10 {
        let time = Time::from_hms(0, 0, 0).ok()?;
        return Some(PrimitiveDateTime::new(date, time).assume_offset(UtcOffset::UTC));
    }

    if bytes.len() < 16
        || (bytes[10] != b' ' && bytes[10] != b'T' && bytes[10] != b't')
        || !bytes[11..13].iter().all(u8::is_ascii_digit)
        || bytes[13] != b':'
        || !bytes[14..16].iter().all(u8::is_ascii_digit)
    {
        return None;
    }

    let hour: u8 = trimmed[11..13].parse().ok()?;
    let minute: u8 = trimmed[14..16].parse().ok()?;

    let mut rest = &trimmed[16..];
    let second: u8;
    let mut nanos: u32 = 0;

    if let Some(after_colon) = rest.strip_prefix(':') {
        if after_colon.len() < 2 || !after_colon.as_bytes()[..2].iter().all(u8::is_ascii_digit) {
            return None;
        }
        second = after_colon[..2].parse().ok()?;
        rest = &after_colon[2..];

        if let Some(after_dot) = rest.strip_prefix('.') {
            let frac_len = after_dot.bytes().take_while(|b| b.is_ascii_digit()).count();
            if frac_len == 0 {
                return None;
            }
            let frac_str = &after_dot[..frac_len];
            let mut scaled: u32 = 0;
            for (idx, byte) in frac_str.bytes().take(9).enumerate() {
                let digit = u32::from(byte - b'0');
                scaled += digit * 10u32.pow(8 - idx as u32);
            }
            nanos = scaled;
            rest = &after_dot[frac_len..];
        }
    } else {
        second = 0;
    }

    let offset = parse_offset(rest.trim())?;
    let time = Time::from_hms_nano(hour, minute, second, nanos).ok()?;
    Some(PrimitiveDateTime::new(date, time).assume_offset(offset).to_offset(UtcOffset::UTC))
}

fn parse_offset(rest: &str) -> Option<UtcOffset> {
    if rest.is_empty() || rest == "Z" || rest == "z" || rest == "UTC" {
        return Some(UtcOffset::UTC);
    }
    let sign: i8 = match rest.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = &rest[1..];
    if !digits.is_ascii() {
        return None;
    }
    let (hours, minutes): (i8, i8) = if let Some((h, m)) = digits.split_once(':') {
        if h.len() != 2
            || m.len() != 2
            || !h.bytes().all(|b| b.is_ascii_digit())
            || !m.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        (h.parse().ok()?, m.parse().ok()?)
    } else if digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()) {
        (digits[0..2].parse().ok()?, digits[2..4].parse().ok()?)
    } else if digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()) {
        (digits.parse().ok()?, 0)
    } else {
        return None;
    };
    UtcOffset::from_hms(sign * hours, sign * minutes, 0).ok()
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
        assert_eq!(parse_datetime("not-a-date"), None);
        assert_eq!(parse_datetime("2026-12-17T15:04+-1:00"), None);
        assert_eq!(parse_datetime("2026-+1-+2"), None);
    }
}
