//! What the scheduler tests share: a source the test rewrites between syncs, and a scheduler
//! over it on a clock that stands still until advanced.

#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};
use tokio::sync::Notify;
use utopia_schedule::{
    BoxError, Cron, Entry, Interval, Made, MemoryStore, Occurrence, Options, Row, Scheduler, Source, TestClock, Trigger,
};

/// What a row carries: the trigger to run on, or nothing for a row that cannot be made.
pub type Spec = Option<Arc<dyn Trigger>>;

/// A scheduler over the test source, store and clock.
pub type Loop = Scheduler<Arc<Table>, Arc<MemoryStore>, Arc<TestClock>>;

/// The moment `YYYY-MM-DD HH:MM:SS[.fraction]` names, in UTC.
pub fn at(moment: &str) -> OffsetDateTime {
    let (date, time) = moment.split_once(' ').unwrap();
    let (time, fraction) = time.split_once('.').unwrap_or((time, ""));
    let date: Vec<i32> = date.split('-').map(|part| part.parse().unwrap()).collect();
    let time: Vec<u8> = time.split(':').map(|part| part.parse().unwrap()).collect();
    let nanos: u32 = format!("{fraction:0<9}").parse().unwrap();

    let date = Date::from_calendar_date(date[0], Month::try_from(date[1] as u8).unwrap(), date[2] as u8).unwrap();
    let time = Time::from_hms_nano(time[0], time[1], time[2], nanos).unwrap();
    PrimitiveDateTime::new(date, time).assume_utc()
}

/// A clock standing at `moment`.
pub fn clock(moment: &str) -> Arc<TestClock> {
    Arc::new(TestClock::new(at(moment)))
}

/// What stops a running loop: `notify_one()` it, and hand the loop its `notified()`.
pub fn stopper() -> Arc<Notify> {
    Arc::new(Notify::new())
}

pub const fn secs(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

pub fn cron(expression: &str) -> Spec {
    Some(Arc::new(Cron::new(expression).unwrap()))
}

pub fn every(seconds: u64) -> Spec {
    Some(Arc::new(Interval::new(secs(seconds)).unwrap()))
}

pub fn on(trigger: impl Trigger + 'static) -> Spec {
    Some(Arc::new(trigger))
}

/// An active row on `spec`.
pub fn row(id: &str, version: &str, spec: Spec) -> Row<Spec> {
    Row::new(id, version, spec)
}

/// Rows `id => spec`, all at version `1`.
pub fn rows<const N: usize>(specs: [(&str, Spec); N]) -> Vec<Row<Spec>> {
    specs.into_iter().map(|(id, spec)| row(id, "1", spec)).collect()
}

type Hook = Box<dyn Fn(&Table) + Send + Sync>;

/// A source of truth the test edits: the rows a snapshot lists and, when set, what the change
/// feed reports. Every entry's payload is its row's id.
#[derive(Default)]
pub struct Table {
    rows: Mutex<Vec<Row<Spec>>>,
    changes: Mutex<Option<Vec<Row<Spec>>>>,
    hook: Mutex<Option<Hook>>,
    /// While set, listing fails.
    pub broken: AtomicBool,
    /// While set, loading never finishes.
    pub stuck: AtomicBool,
    /// While set, any batch holding this row fails to load.
    pub unreadable: Mutex<Option<String>>,
    /// The rows that turn out to be gone.
    pub gone: Mutex<Vec<String>>,
    /// While set, discarding fails.
    pub undeletable: AtomicBool,
    /// The rows of each load, in order.
    pub loads: Mutex<Vec<Vec<String>>>,
    /// Every row passed to discard, in order.
    pub discarded: Mutex<Vec<String>>,
    /// How many rows were made.
    pub made: AtomicUsize,
}

impl Table {
    pub fn new(rows: Vec<Row<Spec>>) -> Arc<Self> {
        let table = Arc::new(Self::default());
        table.set(rows);
        table
    }

    /// Replaces what a snapshot lists.
    pub fn set(&self, rows: Vec<Row<Spec>>) {
        *self.rows.lock().unwrap() = rows;
    }

    /// Gives the source a change feed that reports `rows`, those with an activation moment only
    /// when it is not before the moment asked for.
    pub fn feed(&self, rows: Vec<Row<Spec>>) {
        *self.changes.lock().unwrap() = Some(rows);
    }

    /// Runs `hook` before every snapshot: what happens to the source of truth while the
    /// scheduler is looking elsewhere.
    pub fn before_snapshot(&self, hook: impl Fn(&Table) + Send + Sync + 'static) {
        *self.hook.lock().unwrap() = Some(Box::new(hook));
    }

    pub fn made(&self) -> usize {
        self.made.load(Ordering::Relaxed)
    }
}

impl Source for Table {
    type Data = Spec;
    type Loaded = ();
    type Payload = String;

    async fn snapshot(&self) -> Result<Vec<Row<Spec>>, BoxError> {
        if let Some(hook) = &*self.hook.lock().unwrap() {
            hook(self);
        }
        if self.broken.load(Ordering::Relaxed) {
            return Err("connection lost".into());
        }
        Ok(self.rows.lock().unwrap().clone())
    }

    async fn load(&self, rows: &[&Row<Spec>]) -> Result<(), BoxError> {
        self.loads.lock().unwrap().push(rows.iter().map(|row| row.id.clone()).collect());
        if self.stuck.load(Ordering::Relaxed) {
            std::future::pending::<()>().await;
        }
        let unreadable = self.unreadable.lock().unwrap();
        if unreadable.as_ref().is_some_and(|id| rows.iter().any(|row| row.id == *id)) {
            return Err("load failed".into());
        }
        Ok(())
    }

    fn make(&self, row: &Row<Spec>, (): &()) -> Result<Made<String>, BoxError> {
        self.made.fetch_add(1, Ordering::Relaxed);
        if self.gone.lock().unwrap().contains(&row.id) {
            return Ok(Made::Gone);
        }
        let trigger = row.data.clone().ok_or("poison row")?;
        Ok(Entry::shared(trigger, row.id.clone()).into())
    }

    async fn discard(&self, rows: &[&Row<Spec>]) -> Result<(), BoxError> {
        self.discarded.lock().unwrap().extend(rows.iter().map(|row| row.id.clone()));
        if self.undeletable.load(Ordering::Relaxed) {
            return Err("delete failed".into());
        }
        Ok(())
    }

    async fn since(&self, moment: OffsetDateTime) -> Result<Option<Vec<Row<Spec>>>, BoxError> {
        let changes = self.changes.lock().unwrap().clone();
        Ok(changes
            .map(|rows| rows.into_iter().filter(|row| row.active_from.is_none_or(|from| from >= moment)).collect()))
    }
}

/// The cadences most tests run on: a lease that comfortably outlives delivery.
pub fn options(tick: u64, lead: u64) -> Options {
    Options { tick: secs(tick), lead: secs(lead), lease: Some(secs(((tick + lead) * 4).max(60))), ..Options::default() }
}

/// A scheduler named `token` over `table`.
pub fn build(
    table: &Arc<Table>,
    store: &Arc<MemoryStore>,
    clock: &Arc<TestClock>,
    token: &str,
    options: Options,
) -> Loop {
    let options = Options { token: Some(token.into()), ..options };
    Scheduler::new(table.clone(), store.clone(), clock.clone(), options).unwrap()
}

/// A scheduler with its own store, already reconciled.
pub async fn started(table: &Arc<Table>, clock: &Arc<TestClock>, options: Options) -> Loop {
    let mut scheduler = build(table, &Arc::new(MemoryStore::new()), clock, "leader", options);
    scheduler.reconcile(false).await.unwrap();
    scheduler
}

/// As [`started`], with a handler that takes every failure.
pub async fn quiet(table: &Arc<Table>, clock: &Arc<TestClock>, options: Options) -> Loop {
    let mut scheduler = build(table, &Arc::new(MemoryStore::new()), clock, "leader", options).on_error(|_, _| ());
    scheduler.reconcile(false).await.unwrap();
    scheduler
}

/// A tick, committed.
pub async fn step(scheduler: &mut Loop) -> Vec<Occurrence<String>> {
    let due = scheduler.tick().await.unwrap();
    scheduler.commit().await.unwrap();
    due
}

/// `HH:MM:SS` of a moment, in its own offset.
pub fn time(moment: OffsetDateTime) -> String {
    format!("{:02}:{:02}:{:02}", moment.hour(), moment.minute(), moment.second())
}

/// `YYYY-MM-DD` of a moment, in its own offset.
pub fn date(moment: OffsetDateTime) -> String {
    format!("{}-{:02}-{:02}", moment.year(), u8::from(moment.month()), moment.day())
}

/// When each occurrence is due.
pub fn dues(occurrences: &[Occurrence<String>]) -> Vec<String> {
    occurrences.iter().map(|occurrence| time(occurrence.due)).collect()
}

/// `id@H:i:s` of each occurrence.
pub fn runs(occurrences: &[Occurrence<String>]) -> Vec<String> {
    occurrences.iter().map(|occurrence| format!("{}@{}", occurrence.id, time(occurrence.due))).collect()
}

pub fn ids(occurrences: &[Occurrence<String>]) -> Vec<&str> {
    occurrences.iter().map(|occurrence| occurrence.id.as_str()).collect()
}
