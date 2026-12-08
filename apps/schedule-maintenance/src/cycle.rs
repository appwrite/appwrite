//! How a cohort's period is cut into slots.

use std::time::Duration;

/// How a period is split into slices: every project of the cohort is maintained once per period,
/// one slice per interval.
///
/// A period under two intervals gives a single slot, so each run reaches every project of the
/// cohort. `Appwrite\Maintenance\Cycle`, whose slots the maintenance worker reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cycle {
    /// Seconds between two slots.
    pub interval: i64,
    /// How many slots the period holds.
    pub slots: i64,
}

impl Cycle {
    /// The longest a slot waits for the next one, in seconds.
    const INTERVAL: i64 = 300;

    /// The cycle of a `period` of at least one second.
    pub fn new(period: i64) -> Self {
        let interval = period.clamp(1, Self::INTERVAL);
        Self { interval, slots: (period / interval).max(1) }
    }

    /// Seconds until the slots come round again.
    pub fn seconds(&self) -> i64 {
        self.slots * self.interval
    }

    /// The time between two slots.
    pub fn every(&self) -> Duration {
        Duration::from_secs(self.interval.unsigned_abs())
    }

    /// The whole cycle.
    pub fn length(&self) -> Duration {
        Duration::from_secs(self.seconds().unsigned_abs())
    }

    /// The slot a due moment (Unix seconds) owns. Slots follow the epoch grid, so every replica
    /// agrees on it.
    pub fn slot(&self, due: i64) -> i64 {
        due.div_euclid(self.interval).rem_euclid(self.slots)
    }
}

#[cfg(test)]
mod tests {
    use super::Cycle;

    #[test]
    fn a_week_is_cut_into_five_minute_slots() {
        let cycle = Cycle::new(604_800);
        assert_eq!((cycle.interval, cycle.slots, cycle.seconds()), (300, 2016, 604_800));
    }

    #[test]
    fn a_period_that_is_not_whole_intervals_drops_the_remainder() {
        let cycle = Cycle::new(1000);
        assert_eq!((cycle.interval, cycle.slots, cycle.seconds()), (300, 3, 900));
    }

    #[test]
    fn a_period_under_two_intervals_is_one_slot() {
        for period in [1, 60, 300, 599] {
            let cycle = Cycle::new(period);
            assert_eq!((cycle.interval, cycle.slots), (period.min(300), 1), "{period}");
            assert_eq!(cycle.slot(1_787_022_060), 0);
        }
    }

    #[test]
    fn consecutive_moments_own_consecutive_slots_and_wrap() {
        let cycle = Cycle::new(900);
        assert_eq!([0, 300, 600, 900, 1200].map(|due| cycle.slot(due)), [0, 1, 2, 0, 1]);
        assert_eq!(cycle.slot(1_787_022_000), (1_787_022_000 / 300) % 3);
    }
}
