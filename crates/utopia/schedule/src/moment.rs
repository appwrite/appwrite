//! Moments as Unix seconds with microsecond precision, the unit claims and
//! clocks work in, converted exactly as PHP converts them.

use std::time::Duration;

use php_std::datetime::{DateTime, Timestamp, TzInfo};
use php_std::format::{Arg, sprintf, str_to_float};

/// `(float) $moment->format('U.u')`: the decimal text, correctly rounded.
pub(crate) fn seconds(moment: &DateTime) -> f64 {
    str_to_float(text(moment).as_bytes())
}

/// `$moment->format('U.u')`: the timestamp and the microseconds (`-5.500000`
/// for half a second past -5, as PHP prints it).
pub(crate) fn text(moment: &DateTime) -> String {
    format!("{}.{:06}", moment.timestamp(), moment.microsecond())
}

/// `sprintf('%.6F', $seconds)`.
pub(crate) fn fixed(seconds: f64) -> Vec<u8> {
    sprintf(b"%.6F", &[Arg::Float(seconds)]).unwrap_or_default()
}

/// `DateTimeImmutable::createFromFormat('U.u', sprintf('%.6F', $seconds))`:
/// `None` where PHP gets `false`.
pub(crate) fn from_seconds(seconds: f64) -> Option<DateTime> {
    let text = fixed(seconds);
    DateTime::from_format(b"U.u", &text, None, &TzInfo::utc(), Timestamp { sec: 0, usec: 0 }).ok()?.ok()
}

/// `"{$seconds} seconds"`: the moment moved by whole seconds, in its own timezone.
pub(crate) fn by_seconds(moment: &DateTime, seconds: i64) -> DateTime {
    moment.modified(format!("{seconds} seconds").as_bytes()).unwrap_or_else(|_| moment.clone())
}

/// The moment `seconds` later (earlier when negative), in its own timezone:
/// whole seconds as PHP's `modify()` moves it, a fraction through the
/// timestamp.
pub(crate) fn later(moment: &DateTime, seconds: f64) -> DateTime {
    if seconds == 0.0 {
        return moment.clone();
    }
    if seconds.fract() == 0.0 && seconds.abs() < i64::MAX as f64 {
        return by_seconds(moment, seconds as i64);
    }
    let Some(mut moved) = from_seconds(self::seconds(moment) + seconds) else {
        return moment.clone();
    };
    if let Some(zone) = moment.timezone() {
        moved.set_timezone(&zone);
    }
    moved
}

/// A span of seconds to wait, nothing when it is not positive (or not a number).
pub(crate) fn span(seconds: f64) -> Duration {
    Duration::try_from_secs_f64(seconds).unwrap_or(Duration::ZERO)
}

/// The current wall-clock moment, in UTC.
pub(crate) fn now() -> DateTime {
    DateTime::new(b"now", None, &TzInfo::utc()).unwrap_or_else(|_| unreachable!("now always parses"))
}
