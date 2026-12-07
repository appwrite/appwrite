//! Moments at the precision the scheduler keeps them: whole microseconds, written as Unix
//! seconds with six decimals wherever one leaves the process (a claim in Redis, an occurrence's
//! key).

use std::time::Duration;

use time::OffsetDateTime;

const NANOS_PER_MICRO: i128 = 1_000;
const NANOS_PER_SECOND: i128 = 1_000_000_000;

/// The moment `nanos` after the Unix epoch, or the epoch itself beyond any date.
fn from_nanos(nanos: i128) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos(nanos).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// `moment`, in UTC, without what is finer than a microsecond. Windows tile on the watermark a
/// store hands back, so a moment must survive being written and read again exactly.
pub(crate) fn truncated(moment: OffsetDateTime) -> OffsetDateTime {
    let nanos = moment.unix_timestamp_nanos();
    from_nanos(nanos - nanos.rem_euclid(NANOS_PER_MICRO))
}

/// `moment` plus `by`, stopping at the last moment there is.
pub(crate) fn later(moment: OffsetDateTime, by: Duration) -> OffsetDateTime {
    moment.saturating_add(time::Duration::try_from(by).unwrap_or(time::Duration::MAX))
}

/// `moment` minus `by`, stopping at the first moment there is.
pub(crate) fn earlier(moment: OffsetDateTime, by: Duration) -> OffsetDateTime {
    moment.saturating_sub(time::Duration::try_from(by).unwrap_or(time::Duration::MAX))
}

/// `seconds.micros`, as in `1787022060.000000`.
pub(crate) fn text(moment: OffsetDateTime) -> String {
    let micros = moment.unix_timestamp_nanos().div_euclid(NANOS_PER_MICRO);
    format!("{}.{:06}", micros.div_euclid(1_000_000), micros.rem_euclid(1_000_000))
}

/// The moment [`text`] wrote: seconds, optionally followed by a decimal fraction (read to the
/// microsecond).
pub(crate) fn parse(text: &str) -> Option<OffsetDateTime> {
    let (seconds, fraction) = text.split_once('.').unwrap_or((text, ""));
    if !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let seconds: i64 = seconds.parse().ok()?;
    let micros: i128 = format!("{fraction:0<6}")[..6].parse().ok()?;
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(seconds) * NANOS_PER_SECOND + micros * NANOS_PER_MICRO).ok()
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn a_moment_is_written_to_the_microsecond_and_read_back() {
        let moment = datetime!(2026-08-18 03:01:00.000_001_999 UTC);
        assert_eq!(text(moment), "1787022060.000001");
        assert_eq!(parse(&text(moment)), Some(truncated(moment)));
        assert_eq!(truncated(moment), datetime!(2026-08-18 03:01:00.000_001 UTC));
    }

    #[test]
    fn a_moment_before_the_epoch_keeps_its_place() {
        let moment = datetime!(1969-12-31 23:59:59.5 UTC);
        assert_eq!(text(moment), "-1.500000");
        assert_eq!(parse("-1.500000"), Some(moment));
    }

    #[test]
    fn text_that_is_not_a_moment_is_refused() {
        assert_eq!(parse("100"), Some(datetime!(1970-01-01 00:01:40 UTC)));
        assert_eq!(parse("100.5"), Some(datetime!(1970-01-01 00:01:40.5 UTC)));
        for text in ["", "abc", "1.2.3", "1.-5", "1e9"] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }
}
