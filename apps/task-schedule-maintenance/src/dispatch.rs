//! What the scheduler runs and what it publishes: one schedule on the cycle's grid, each due
//! moment a message on the maintenance queue.

use std::time::Duration;

use serde_json::{Value, json};
use utopia_schedule::{BoxError, Entry, Interval, Made, Occurrence, Row, Source};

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

/// One schedule firing every interval of the cycle on the epoch grid, so every replica agrees on
/// which slot a moment is.
pub struct Slots(pub Cycle);

impl Slots {
    const ID: &str = "maintenance.inactive";
}

impl Source for Slots {
    type Data = ();
    type Loaded = ();
    type Payload = ();

    async fn snapshot(&self) -> Result<Vec<Row<()>>, BoxError> {
        Ok(vec![Row::new(Self::ID, self.0.interval.to_string(), ())])
    }

    async fn load(&self, _: &[&Row<()>]) -> Result<(), BoxError> {
        Ok(())
    }

    fn make(&self, _: &Row<()>, _: &()) -> Result<Made<()>, BoxError> {
        Ok(Entry::new(Interval::new(self.0.every())?, ()).into())
    }
}

/// Hands each due moment to the maintenance queue, so a tick never waits on the database or the
/// deletes queue.
pub struct Dispatcher {
    cycle: Cycle,
    region: String,
    /// The latest due already published: a tick delivered again after a refused publish resends
    /// only what came after it.
    published: i64,
}

impl Dispatcher {
    pub fn new(cycle: Cycle, region: impl Into<String>) -> Self {
        Self { cycle, region: region.into(), published: 0 }
    }

    /// The message of the slot due at `due` (Unix seconds), as `Appwrite\Event\Message\Maintenance`
    /// reads it: a fresh sweep of the inactive cohort.
    pub fn message(&self, due: i64) -> Value {
        json!({
            "slot": self.cycle.slot(due),
            "slots": self.cycle.slots,
            "due": due,
            "period": self.cycle.seconds(),
            "region": self.region,
            "pass": 0,
            "cursor": "",
            "cohort": "inactive",
        })
    }

    /// Publishes every moment not published yet, oldest first. A moment `publish` refuses fails
    /// the hand-over, so the tick is not committed and is delivered again.
    pub async fn dispatch(
        &mut self,
        occurrences: Vec<Occurrence<()>>,
        publish: impl AsyncFn(Value) -> Result<(), BoxError>,
    ) -> Result<(), BoxError> {
        for occurrence in occurrences {
            let due = occurrence.due.unix_timestamp();
            if due <= self.published {
                continue;
            }
            publish(self.message(due)).await?;
            self.published = due;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::time::Duration;

    use serde_json::{Value, json};
    use time::macros::datetime;
    use utopia_schedule::{Error, MemoryStore, Options, Scheduler, TestClock};

    use super::{Cycle, Dispatcher, Slots};

    /// 2026-08-18 03:00:00 UTC, a slot boundary.
    const THREE: i64 = 1_787_022_000;

    #[test]
    fn a_period_is_cut_into_slots_of_at_most_five_minutes() {
        // period => (interval, slots, seconds): a remainder is dropped, under two intervals is one slot.
        for (period, expected) in
            [(604_800, (300, 2016, 604_800)), (1000, (300, 3, 900)), (599, (300, 1, 300)), (60, (60, 1, 60))]
        {
            let cycle = Cycle::new(period);
            assert_eq!((cycle.interval, cycle.slots, cycle.seconds()), expected, "{period}");
        }
    }

    #[test]
    fn consecutive_moments_own_consecutive_slots_and_wrap() {
        let cycle = Cycle::new(900);
        assert_eq!([0, 300, 600, 900, 1200].map(|due| cycle.slot(due)), [0, 1, 2, 0, 1]);
    }

    #[test]
    fn a_message_is_what_the_maintenance_worker_reads() {
        let dispatcher = Dispatcher::new(Cycle::new(604_800), "fra");

        assert_eq!(
            dispatcher.message(THREE),
            json!({
                "slot": (THREE / 300) % 2016,
                "slots": 2016,
                "due": THREE,
                "period": 604_800,
                "region": "fra",
                "pass": 0,
                "cursor": "",
                "cohort": "inactive",
            })
        );
    }

    /// A scheduler over a 15 minute cycle, a second before 03:00:00, with its watermark set.
    async fn scheduler(clock: &Arc<TestClock>) -> Scheduler<Slots, MemoryStore, Arc<TestClock>> {
        let cycle = Cycle::new(900);
        let options =
            Options { recover: Some(cycle.length()), lease: Some(Duration::from_secs(60)), ..Options::default() };
        let mut scheduler = Scheduler::new(Slots(cycle), MemoryStore::new(), clock.clone(), options).unwrap();
        scheduler.reconcile(true).await.unwrap();
        scheduler.tick().await.unwrap();
        scheduler.commit().await.unwrap();
        scheduler
    }

    #[tokio::test]
    async fn each_due_moment_is_published_once_with_its_slot() {
        let clock = Arc::new(TestClock::new(datetime!(2026-08-18 02:59:59 UTC)));
        let mut scheduler = scheduler(&clock).await;
        let mut dispatcher = Dispatcher::new(Cycle::new(900), "default");
        let published = RefCell::new(Vec::new());

        // Ten minutes pass in one-minute ticks: 03:00 and 03:05 fall due.
        for _ in 0..10 {
            clock.advance(Duration::from_secs(60));
            let due = scheduler.tick().await.unwrap();
            let publish = async |message: Value| {
                published.borrow_mut().push((message["due"].as_i64().unwrap(), message["slot"].as_i64().unwrap()));
                Ok(())
            };
            dispatcher.dispatch(due, publish).await.unwrap();
            scheduler.commit().await.unwrap();
        }

        let slot = (THREE / 300) % 3;
        assert_eq!(*published.borrow(), [(THREE, slot), (THREE + 300, (slot + 1) % 3)]);
    }

    #[tokio::test]
    async fn a_refused_publish_fails_the_tick_and_only_what_is_left_is_sent_again() {
        let clock = Arc::new(TestClock::new(datetime!(2026-08-18 02:59:59 UTC)));
        let mut scheduler = scheduler(&clock).await;
        let mut dispatcher = Dispatcher::new(Cycle::new(900), "default");
        let published = RefCell::new(Vec::new());

        // Down for eleven minutes: 03:00, 03:05 and 03:10 are owed at once, and the queue takes
        // only the first.
        clock.advance(Duration::from_secs(661));
        let refusing = async |message: Value| {
            if !published.borrow().is_empty() {
                return Err("queue unavailable".into());
            }
            published.borrow_mut().push(message["due"].as_i64().unwrap());
            Ok(())
        };
        let failed = scheduler.run(async |due| dispatcher.dispatch(due, &refusing).await, std::future::pending()).await;
        assert!(matches!(&failed, Err(Error::Handler(error)) if error.to_string() == "queue unavailable"));

        // The window was not committed: the next tick holds all three, and the first is skipped.
        let due = scheduler.tick().await.unwrap();
        assert_eq!(due.len(), 3);
        let accepting = async |message: Value| {
            published.borrow_mut().push(message["due"].as_i64().unwrap());
            Ok(())
        };
        dispatcher.dispatch(due, accepting).await.unwrap();

        assert_eq!(*published.borrow(), [THREE, THREE + 300, THREE + 600]);
    }
}
