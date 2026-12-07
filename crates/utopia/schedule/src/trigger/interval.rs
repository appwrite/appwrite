use std::time::Duration;

use time::OffsetDateTime;

use super::Trigger;
use crate::Error;

/// A recurring trigger that fires every fixed span of time.
///
/// Occurrences sit on a deterministic grid, `anchor + k × every`, so the cadence survives
/// restarts instead of re-phasing to whenever the process happened to boot. The anchor is the
/// Unix epoch unless [`Interval::anchored_at`] phases the grid (for example to a resource's
/// creation time).
///
/// ```
/// use std::time::Duration;
///
/// use time::macros::datetime;
/// use utopia_schedule::{Interval, Trigger};
///
/// let quarterly = Interval::new(Duration::from_secs(900))?;
///
/// let due = quarterly.occurrences_between(datetime!(2026-08-17 16:07:00 UTC), datetime!(2026-08-17 16:35:00 UTC));
/// assert_eq!(due, [datetime!(2026-08-17 16:15:00 UTC), datetime!(2026-08-17 16:30:00 UTC)]);
/// # Ok::<(), utopia_schedule::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interval {
    every: Duration,
    anchor: OffsetDateTime,
}

impl Interval {
    /// Every `every`, on a grid through the Unix epoch. Fails with [`Error::Interval`] when
    /// `every` is under a second.
    pub fn new(every: Duration) -> Result<Self, Error> {
        if every < Duration::from_secs(1) {
            return Err(Error::Interval);
        }
        Ok(Self { every, anchor: OffsetDateTime::UNIX_EPOCH })
    }

    /// The interval, on a grid through `anchor` instead of the epoch.
    pub fn anchored_at(mut self, anchor: OffsetDateTime) -> Self {
        self.anchor = anchor;
        self
    }
}

impl Trigger for Interval {
    /// The grid points inside `[start, end)`.
    fn occurrences_between(&self, start: OffsetDateTime, end: OffsetDateTime) -> Vec<OffsetDateTime> {
        // The first grid point at or after `start`, in whole steps from the anchor.
        let step = self.every.as_nanos() as i128;
        let behind = (self.anchor - start).whole_nanoseconds().rem_euclid(step);
        let Some(first) = start.checked_add(time::Duration::nanoseconds_i128(behind)) else {
            return Vec::new();
        };
        std::iter::successors(Some(first), |due| due.checked_add(time::Duration::nanoseconds_i128(step)))
            .take_while(|due| *due < end)
            .collect()
    }

    /// Always: an interval keeps firing.
    fn recurring(&self) -> bool {
        true
    }
}
