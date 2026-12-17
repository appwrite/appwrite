use std::time::Duration;

use time::OffsetDateTime;

use super::Trigger;

/// Another trigger, every occurrence moved by a fixed span of time.
///
/// A fleet of schedules sharing an expression shares its due second, so `* * * * *` across
/// three thousand rows is three thousand dispatches at `:00` and nothing for the rest of the
/// minute. Give each row an offset derived from its id and the burst spreads across the minute
/// while every row keeps its slot across deploys.
///
/// The shift belongs to the schedule rather than to delivery, so an occurrence's `due` *is* the
/// moment it runs: the window that covers it covers the shifted time and the watermark commits
/// the shifted time. The window is shifted back and the results forward, so occurrences still
/// land in exactly one window.
///
/// ```
/// use std::time::Duration;
///
/// use time::macros::datetime;
/// use utopia_schedule::{Cron, Shifted, Trigger};
///
/// let spread = Shifted::later(Cron::new("*/15 * * * *")?, Duration::from_secs(40));
///
/// let due = spread.occurrences_between(datetime!(2026-08-18 03:00:00 UTC), datetime!(2026-08-18 03:16:00 UTC));
/// assert_eq!(due, [datetime!(2026-08-18 03:00:40 UTC), datetime!(2026-08-18 03:15:40 UTC)]);
/// # Ok::<(), utopia_schedule::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct Shifted<T> {
    trigger: T,
    by: time::Duration,
}

impl<T: Trigger> Shifted<T> {
    /// `trigger`, every occurrence `by` later.
    pub fn later(trigger: T, by: Duration) -> Self {
        Self { trigger, by: time::Duration::try_from(by).unwrap_or(time::Duration::MAX) }
    }

    /// `trigger`, every occurrence `by` earlier.
    pub fn earlier(trigger: T, by: Duration) -> Self {
        Self { trigger, by: -time::Duration::try_from(by).unwrap_or(time::Duration::MAX) }
    }

    /// The wrapped trigger.
    pub fn inner(&self) -> &T {
        &self.trigger
    }
}

impl<T: Trigger> Trigger for Shifted<T> {
    /// The wrapped trigger's occurrences in the window shifted back, each moved forward.
    fn occurrences_between(&self, start: OffsetDateTime, end: OffsetDateTime) -> Vec<OffsetDateTime> {
        let (Some(start), Some(end)) = (start.checked_sub(self.by), end.checked_sub(self.by)) else {
            return Vec::new();
        };
        let occurrences = self.trigger.occurrences_between(start, end);
        occurrences.into_iter().filter_map(|due| due.checked_add(self.by)).collect()
    }

    /// Whether the wrapped trigger recurs.
    fn recurring(&self) -> bool {
        self.trigger.recurring()
    }
}
