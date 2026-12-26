A scheduler runs work at the moments its schedules name, and must never silently skip one. This library describes those moments with triggers (a cron expression, a fixed interval, a one-shot moment) and runs a loop that reads the schedules from your source of truth, selects what is due over windows that tile without gaps, and records how far it got so a restart or a standby replica carries on where it stopped. The scheduler is async and runs on tokio; moments are `time::OffsetDateTime`s. Tests drive it with a clock that stands still until advanced.

## List the occurrences of a cron expression

A trigger answers which moments fall inside a half-open window `[start, end)`. Cron expressions take the five classic fields, names, steps, macros and the Quartz day extensions (`L`, `W`, `#`).

```
use time::macros::datetime;
use utopia_schedule::{Cron, Trigger};

let third_friday: Cron = "0 9 ? * FRI#3".parse()?;

let due = third_friday.occurrences_between(datetime!(2026-01-01 00:00 UTC), datetime!(2026-04-01 00:00 UTC));
assert_eq!(due, [datetime!(2026-01-16 09:00 UTC), datetime!(2026-02-20 09:00 UTC), datetime!(2026-03-20 09:00 UTC)]);
# Ok::<(), utopia_schedule::Error>(())
```

## Reject an expression that can never run

Invalid and impossible expressions fail when they are built, instead of quietly never firing.

```
use utopia_schedule::{Cron, Error};

let error = Cron::new("0 0 31 2 *").unwrap_err();
assert!(matches!(error, Error::Cron(_)));
assert_eq!(error.to_string(), "Cron expression \"0 0 31 2 *\" never matches a date");
```

## Run schedules from a source

A `Source` lists rows (usually database rows, with a version that changes on every edit) and builds each into an `Entry`: a trigger and a payload. `load` reads what a batch of new or changed rows needs, such as the documents they point to, in one go; `make` then builds each row from it. Here a row is all there is, so `load` reads nothing. `reconcile` syncs memory with the source, `tick` selects what is due since the last commit, and `commit` records the window once you have handled it; skip the commit and the same occurrences come back on the next tick.

```
use std::sync::Arc;
use std::time::Duration;

use time::macros::datetime;
use utopia_schedule::{BoxError, Entry, Interval, Made, MemoryStore, Options, Row, Scheduler, Source, TestClock};

/// Functions to run every minute, by id.
struct Functions;

impl Source for Functions {
    type Data = ();
    type Loaded = ();
    type Payload = String;

    async fn snapshot(&self) -> Result<Vec<Row<()>>, BoxError> {
        Ok(vec![Row::new("cleanup", "v1", ())])
    }

    async fn load(&self, _: &[&Row<()>]) -> Result<(), BoxError> {
        Ok(())
    }

    fn make(&self, row: &Row<()>, _: &()) -> Result<Made<String>, BoxError> {
        Ok(Entry::new(Interval::new(Duration::from_secs(60))?, format!("run {}", row.id)).into())
    }
}

# tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
let clock = Arc::new(TestClock::new(datetime!(2026-08-18 03:00:30 UTC)));
let mut scheduler = Scheduler::new(Functions, MemoryStore::new(), clock.clone(), Options::default())?;

scheduler.reconcile(false).await?;
scheduler.tick().await?;
scheduler.commit().await?;

clock.advance(Duration::from_secs(60));
let due = scheduler.tick().await?;
assert_eq!(due.len(), 1);
assert_eq!(due[0].payload, "run cleanup");
assert_eq!(due[0].key(), "cleanup@1787022060.000000");
scheduler.commit().await?;
# Ok::<(), utopia_schedule::Error>(())
# })?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Run the loop

`run` does all of that on a cadence: it reads the source, ticks, hands each due moment to the handler and commits, until the future it was given as its stop signal completes. An error from the handler leaves the window uncommitted, so it is handed over again.

```
# use std::time::Duration;
# use utopia_schedule::{BoxError, Entry, Interval, Made, MemoryStore, Options, Row, Scheduler, Source, SystemClock};
# struct Functions;
# impl Source for Functions {
#     type Data = ();
#     type Loaded = ();
#     type Payload = String;
#     async fn snapshot(&self) -> Result<Vec<Row<()>>, BoxError> {
#         Ok(vec![Row::new("cleanup", "v1", ())])
#     }
#     async fn load(&self, _: &[&Row<()>]) -> Result<(), BoxError> {
#         Ok(())
#     }
#
#     fn make(&self, row: &Row<()>, _: &()) -> Result<Made<String>, BoxError> {
#         Ok(Entry::new(Interval::new(Duration::from_secs(60))?, format!("run {}", row.id)).into())
#     }
# }
# async fn enqueue(_: String, _: String) -> Result<(), BoxError> { Ok(()) }
# tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
let mut scheduler = Scheduler::new(Functions, MemoryStore::new(), SystemClock, Options::default())?;

# let shutdown = std::future::ready(());
scheduler
    .run(
        async |due| {
            for occurrence in due {
                // The key makes a second delivery of the same run a duplicate downstream.
                enqueue(occurrence.key(), occurrence.payload).await?;
            }
            Ok(())
        },
        shutdown, // a shutdown signal, a cancellation token, a `Notify`, ...
    )
    .await?;
# Ok::<(), utopia_schedule::Error>(())
# })?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Share the claim between replicas

Give every replica the same `Store` and only one of them dispatches: the claim carries a lease and the committed watermark, and a standby takes over, from that watermark, once the lease runs out. `MemoryStore` shares it within a process; `RedisStore` shares it across hosts.

```
use time::macros::datetime;
use utopia_schedule::{Claim, MemoryStore, Store};

# tokio::runtime::Builder::new_current_thread().enable_time().build()?.block_on(async {
let store = MemoryStore::new();
let watermark = datetime!(2026-08-18 03:01 UTC);
let claim = |token: &str, covered_until| Claim {
    covered_until: Some(covered_until),
    ..Claim::new(token, datetime!(2026-08-18 03:05 UTC))
};
assert!(store.swap(None, &claim("leader", watermark)).await?);

// A deposed leader's late write no longer matches the stored token.
assert!(store.swap(Some("leader"), &claim("standby", datetime!(2026-08-18 03:02 UTC))).await?);
assert!(!store.swap(Some("leader"), &claim("leader", watermark)).await?);
assert_eq!(store.load().await?.unwrap().covered_until, Some(datetime!(2026-08-18 03:02 UTC)));
# Ok::<(), utopia_schedule::Error>(())
# })?;
# Ok::<(), Box<dyn std::error::Error>>(())
```
