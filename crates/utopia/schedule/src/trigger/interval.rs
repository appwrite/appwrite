use std::time::Duration;

use php_std::datetime::DateTime;

use super::Trigger;
use crate::Error;
use crate::moment;

/// A recurring trigger that fires every fixed number of seconds.
///
/// Occurrences sit on a deterministic grid, `anchor + k × every`, so the
/// cadence survives restarts instead of re-phasing to whenever the process
/// happened to boot. The anchor is the Unix epoch unless
/// [`Interval::anchored_at`] phases the grid (for example to a resource's
/// creation time).
///
/// ```
/// use std::time::Duration;
///
/// use php_std::datetime::{DateTime, Timestamp, TzInfo};
/// use utopia_schedule::{Interval, Trigger};
///
/// let at = |s: &str| DateTime::parse(s.as_bytes(), None, &TzInfo::utc(), Timestamp { sec: 0, usec: 0 }).unwrap();
/// let quarterly = Interval::new(Duration::from_secs(900))?;
///
/// let due = quarterly.occurrences_between(&at("2026-08-17 16:07:00"), &at("2026-08-17 16:35:00"));
/// let due: Vec<_> = due.iter().map(|d| String::from_utf8(d.format(b"H:i:s")).unwrap()).collect();
/// assert_eq!(due, ["16:15:00", "16:30:00"]);
/// # Ok::<(), utopia_schedule::Error>(())
/// ```
///
/// ```php
/// use Utopia\Schedule\Trigger\Interval;
///
/// $quarterly = new Interval(900);
///
/// $due = $quarterly->occurrencesBetween(new DateTimeImmutable('2026-08-17 16:07:00'), new DateTimeImmutable('2026-08-17 16:35:00'));
/// echo implode(', ', array_map(fn ($d) => $d->format('H:i:s'), $due)), "\n"; // 16:15:00, 16:30:00
/// ```
///
/// PHP: `Utopia\Schedule\Trigger\Interval`.
#[derive(Debug, Clone)]
pub struct Interval {
    /// The step and the anchor, in seconds: the grid is computed in the
    /// floating point PHP computes it in.
    every: f64,
    anchor: f64,
}

impl Interval {
    /// Every `every`, on a grid through the Unix epoch. Fails with
    /// [`Error::InvalidArgument`] when `every` is under a second.
    ///
    /// PHP: `new Interval($seconds)`.
    pub fn new(every: Duration) -> Result<Self, Error> {
        if every < Duration::from_secs(1) {
            return Err(Error::InvalidArgument("Interval must be at least 1 second".into()));
        }
        Ok(Self { every: every.as_secs_f64(), anchor: 0.0 })
    }

    /// The interval, on a grid through `anchor` instead of the epoch.
    ///
    /// PHP: the `anchor` argument.
    pub fn anchored_at(mut self, anchor: &DateTime) -> Self {
        self.anchor = moment::seconds(anchor);
        self
    }
}

impl Trigger for Interval {
    /// The grid points inside `[start, end)`, in `start`'s timezone.
    fn occurrences_between(&self, start: &DateTime, end: &DateTime) -> Vec<DateTime> {
        let from = moment::seconds(start);
        let until = moment::seconds(end);
        let step = self.every;
        let zone = start.timezone();

        let mut occurrences = Vec::new();
        let mut timestamp = self.anchor + step * ((from - self.anchor) / step).ceil();
        while timestamp < until {
            let Some(mut due) = moment::from_seconds(timestamp) else {
                break;
            };
            if let Some(zone) = &zone {
                due.set_timezone(zone);
            }
            occurrences.push(due);
            timestamp += step;
        }
        occurrences
    }

    /// Always: an interval keeps firing.
    fn recurring(&self) -> bool {
        true
    }
}
