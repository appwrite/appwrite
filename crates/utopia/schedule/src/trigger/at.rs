use std::time::Duration;

use time::OffsetDateTime;

use super::Trigger;
use crate::moment;

/// A one-shot trigger: a single occurrence at a fixed moment.
///
/// The moment is absolute from construction onward, so "in 30 seconds" captured through
/// [`At::after`] means 30 seconds from when it was scheduled, not from whenever the scheduler
/// happens to evaluate it. The scheduler retires it once the occurrence is delivered.
///
/// ```
/// use std::time::Duration;
///
/// use time::macros::datetime;
/// use utopia_schedule::{At, Trigger};
///
/// let delayed = At::new(datetime!(2026-08-17 16:00:00 UTC) + Duration::from_secs(30));
///
/// let due = delayed.occurrences_between(datetime!(2026-08-17 16:00:29 UTC), datetime!(2026-08-17 16:00:31 UTC));
/// assert_eq!(due, [datetime!(2026-08-17 16:00:30 UTC)]);
/// assert!(!delayed.recurring());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct At {
    time: OffsetDateTime,
    catch_up: bool,
}

impl At {
    /// A single occurrence at `time`.
    pub fn new(time: OffsetDateTime) -> Self {
        Self { time, catch_up: false }
    }

    /// A single occurrence `delay` from now, by the wall clock.
    pub fn after(delay: Duration) -> Self {
        Self::new(moment::later(OffsetDateTime::now_utc(), delay))
    }

    /// The trigger, catching up on a missed moment: an occurrence the window already passed is
    /// due at the start of the next one instead of never.
    pub fn catch_up(mut self) -> Self {
        self.catch_up = true;
        self
    }

    /// The moment of the occurrence.
    pub fn time(&self) -> OffsetDateTime {
        self.time
    }
}

impl Trigger for At {
    /// The moment, when it falls inside `[start, end)`; with catch-up, a moment before `start`
    /// is due at `start`.
    fn occurrences_between(&self, start: OffsetDateTime, end: OffsetDateTime) -> Vec<OffsetDateTime> {
        let due = if self.catch_up { self.time.max(start) } else { self.time };
        if (start..end).contains(&due) { vec![due] } else { Vec::new() }
    }

    /// Never: an `At` fires once.
    fn recurring(&self) -> bool {
        false
    }
}
