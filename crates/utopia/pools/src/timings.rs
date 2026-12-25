//! [`Timings`]: the pool time of one unit of work, across every pool it pops from.
//!
//! ```
//! use std::sync::Arc;
//! use utopia_pools::{Channel, Pool, Timings};
//!
//! # utopia_async::run(async {
//! let pool = Pool::new(Channel::new(), "db", 1, || async { Ok::<_, std::io::Error>(()) }, 1.0)?;
//! let timings = Arc::new(Timings::default());
//! timings.clone().scope(async { pool.with(async |_: &()| Ok::<_, utopia_pools::Error>(())).await }).await?;
//! assert_eq!(timings.pops(), 1);
//! assert_eq!(timings.pools()[0].name(), "db");
//! # Ok::<(), utopia_pools::Error>(())
//! # })?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

utopia_async::task_local! {
    static CURRENT: Arc<Timings>;
}

/// Connections taken, time waited for them and time held, in all and for each pool, and the
/// time each kind of call took on them.
#[derive(Debug, Default)]
pub struct Timings {
    pops: AtomicU64,
    wait: AtomicU64,
    held: AtomicU64,
    pools: Mutex<Vec<PoolTimings>>,
    calls: Mutex<Vec<CallTimings>>,
    phases: Mutex<Vec<PhaseTimings>>,
    seconds: Mutex<Vec<HeldSecond>>,
}

/// What a connection was held for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// A read, outside a transaction.
    Read,
    /// A write, outside a transaction.
    Write,
    /// A transaction, from its start to its end, with the time between its statements.
    Transaction,
}

/// How long connections of one pool were held within one second of the clock: twice the second
/// for two of them held throughout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldSecond {
    pool: Arc<str>,
    hold: Hold,
    second: u64,
    held: Duration,
}

impl HeldSecond {
    /// The pool's name.
    pub fn pool(&self) -> &str {
        &self.pool
    }

    /// What the connections were held for.
    pub fn hold(&self) -> Hold {
        self.hold
    }

    /// The second, since the Unix epoch.
    pub fn second(&self) -> u64 {
        self.second
    }

    /// The time held, without the wait for a connection.
    pub fn held(&self) -> Duration {
        self.held
    }
}

/// The stretches of one kind (`phase`, such as `bind` or `decode`) a unit of work ran: how many,
/// their total time and the longest. A phase names a step of a call, never what it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseTimings {
    phase: &'static str,
    count: u64,
    took: Duration,
    longest: Duration,
}

impl PhaseTimings {
    /// `count` stretches of `phase`, `took` in all, the longest `longest`.
    pub fn new(phase: &'static str, count: u64, took: Duration, longest: Duration) -> Self {
        Self { phase, count, took, longest }
    }

    /// The phase.
    pub fn phase(&self) -> &'static str {
        self.phase
    }

    /// How many stretches.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Their total time.
    pub fn took(&self) -> Duration {
        self.took
    }

    /// The longest stretch's time.
    pub fn longest(&self) -> Duration {
        self.longest
    }
}

/// The calls of one kind (`event`, such as `find`) made on the connections of one pool: how
/// many, their total time and the longest. A call's time is its own, without the wait for its
/// connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallTimings {
    pool: Arc<str>,
    event: &'static str,
    calls: u64,
    took: Duration,
    longest: Duration,
}

impl CallTimings {
    /// `calls` calls named `event` on the pool named `pool`, `took` in all, the longest `longest`.
    pub fn new(pool: &str, event: &'static str, calls: u64, took: Duration, longest: Duration) -> Self {
        Self { pool: pool.into(), event, calls, took, longest }
    }

    /// The pool's name.
    pub fn pool(&self) -> &str {
        &self.pool
    }

    /// The kind of call.
    pub fn event(&self) -> &'static str {
        self.event
    }

    /// How many calls.
    pub fn calls(&self) -> u64 {
        self.calls
    }

    /// Their total time.
    pub fn took(&self) -> Duration {
        self.took
    }

    /// The longest call's time.
    pub fn longest(&self) -> Duration {
        self.longest
    }
}

/// The share of one pool in a [`Timings`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolTimings {
    name: Arc<str>,
    pops: u64,
    wait: Duration,
    held: Duration,
    /// The part of `wait` spent by pops that took no connection, which `held` leaves out.
    failed_wait: Duration,
}

impl PoolTimings {
    /// A share: `pops` connections taken from the pool named `name`, held for `held`, of
    /// which `wait` was spent waiting for them.
    pub fn new(name: &str, pops: u64, wait: Duration, held: Duration) -> Self {
        Self { name: name.into(), pops, wait, held, failed_wait: Duration::ZERO }
    }

    /// Time waited by pops that took no connection: part of [`PoolTimings::wait`], not of
    /// [`PoolTimings::held`].
    pub fn failed_wait(&self) -> Duration {
        self.failed_wait
    }

    /// The pool's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Connections taken from the pool.
    pub fn pops(&self) -> u64 {
        self.pops
    }

    /// Time waited for the pool's connections.
    pub fn wait(&self) -> Duration {
        self.wait
    }

    /// Time the pool's connections were held, including [`PoolTimings::wait`].
    pub fn held(&self) -> Duration {
        self.held
    }
}

impl Timings {
    /// Runs `future` with these timings current. Tasks it spawns are not counted.
    pub async fn scope<F: Future>(self: Arc<Self>, future: F) -> F::Output {
        CURRENT.scope(self, future).await
    }

    /// Connections taken; a failed pop counts its wait only.
    pub fn pops(&self) -> u64 {
        self.pops.load(Ordering::Relaxed)
    }

    /// Total wait.
    pub fn wait(&self) -> Duration {
        Duration::from_nanos(self.wait.load(Ordering::Relaxed))
    }

    /// Total time held, measured from the pop's start, so it includes [`Timings::wait`].
    pub fn held(&self) -> Duration {
        Duration::from_nanos(self.held.load(Ordering::Relaxed))
    }

    /// Each pool's share, in the order the pools were first popped from.
    pub fn pools(&self) -> Vec<PoolTimings> {
        self.pools.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Each kind of call on each pool, in the order they were first made.
    pub fn calls(&self) -> Vec<CallTimings> {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Counts a call named `event` that took `took` on a connection of the pool named `pool`,
    /// when timings are current. The event names the kind of call, never what it was given.
    pub fn called(pool: &str, event: &'static str, took: Duration) {
        let _ = CURRENT.try_with(|t| {
            let mut calls = t.calls.lock().unwrap_or_else(|e| e.into_inner());
            match calls.iter_mut().find(|c| c.event == event && &*c.pool == pool) {
                Some(call) => {
                    call.calls += 1;
                    call.took += took;
                    call.longest = call.longest.max(took);
                }
                None => calls.push(CallTimings::new(pool, event, 1, took, took)),
            }
        });
    }

    /// The time connections were held in each second ([`Timings::held_for`]).
    pub fn seconds(&self) -> Vec<HeldSecond> {
        self.seconds.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Counts a connection of the pool named `pool`, held for `hold` until now for `held`, in the
    /// seconds it was held in, when timings are current.
    pub fn held_for(pool: &str, hold: Hold, held: Duration) {
        let _ = CURRENT.try_with(|t| {
            let end = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
            t.spread(pool, hold, end.saturating_sub(held), end);
        });
    }

    fn spread(&self, pool: &str, hold: Hold, start: Duration, end: Duration) {
        let mut seconds = self.seconds.lock().unwrap_or_else(|e| e.into_inner());
        for second in start.as_secs()..=end.as_secs() {
            let from = start.max(Duration::from_secs(second));
            let held = end.min(Duration::from_secs(second + 1)).saturating_sub(from);
            // A unit of work goes forward in time: the second is among the last.
            match seconds.iter_mut().rev().find(|s| s.second == second && s.hold == hold && &*s.pool == pool) {
                Some(entry) => entry.held += held,
                None if held.is_zero() => {}
                None => seconds.push(HeldSecond { pool: pool.into(), hold, second, held }),
            }
        }
    }

    /// Each phase, in the order first run.
    pub fn phases(&self) -> Vec<PhaseTimings> {
        self.phases.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Counts a stretch of `phase` that took `took`, when timings are current.
    pub fn phased(phase: &'static str, took: Duration) {
        let _ = CURRENT.try_with(|t| {
            let mut phases = t.phases.lock().unwrap_or_else(|e| e.into_inner());
            match phases.iter_mut().find(|p| p.phase == phase) {
                Some(p) => {
                    p.count += 1;
                    p.took += took;
                    p.longest = p.longest.max(took);
                }
                None => phases.push(PhaseTimings::new(phase, 1, took, took)),
            }
        });
    }

    pub(crate) fn popped(pool: &Arc<str>, waited: Duration, took: bool) {
        let _ = CURRENT.try_with(|t| {
            if took {
                t.pops.fetch_add(1, Ordering::Relaxed);
            }
            t.wait.fetch_add(nanos(waited), Ordering::Relaxed);
            t.pool(pool, |p| {
                p.pops += u64::from(took);
                p.wait += waited;
                if !took {
                    p.failed_wait += waited;
                }
            });
        });
    }

    pub(crate) fn released(pool: &Arc<str>, held: Duration) {
        let _ = CURRENT.try_with(|t| {
            t.held.fetch_add(nanos(held), Ordering::Relaxed);
            t.pool(pool, |p| p.held += held);
        });
    }

    /// Updates the share of the pool named `name`, which starts empty.
    fn pool(&self, name: &Arc<str>, update: impl FnOnce(&mut PoolTimings)) {
        let mut pools = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        let at = pools.iter().position(|p| p.name == *name).unwrap_or_else(|| {
            pools.push(PoolTimings {
                name: name.clone(),
                pops: 0,
                wait: Duration::ZERO,
                held: Duration::ZERO,
                failed_wait: Duration::ZERO,
            });
            pools.len() - 1
        });
        update(&mut pools[at]);
    }
}

fn nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Channel, Pool};

    #[utopia_async::test]
    async fn a_scope_counts_its_own_pops_and_nothing_outside_it() {
        let pool = Pool::new(Channel::new(), "db", 1, || async { Ok::<_, std::io::Error>(()) }, 1.0).unwrap();
        let timings = Arc::new(Timings::default());
        timings
            .clone()
            .scope(async {
                for _ in 0..2 {
                    pool.with(async |_: &()| {
                        utopia_async::sleep(Duration::from_millis(20)).await;
                        Ok::<_, crate::Error>(())
                    })
                    .await
                    .unwrap();
                }
            })
            .await;
        pool.with(async |_: &()| Ok::<_, crate::Error>(())).await.unwrap();
        assert_eq!(timings.pops(), 2);
        assert!(timings.held() >= Duration::from_millis(40), "{:?}", timings.held());
    }

    #[utopia_async::test]
    async fn phases_are_counted_by_kind_within_their_scope_only() {
        let ms = Duration::from_millis;
        let timings = Arc::new(Timings::default());
        timings
            .clone()
            .scope(async {
                Timings::phased("bind", ms(30));
                Timings::phased("decode", ms(5));
                Timings::phased("bind", ms(10));
            })
            .await;
        Timings::phased("bind", ms(1000));
        assert_eq!(
            timings.phases(),
            [PhaseTimings::new("bind", 2, ms(40), ms(30)), PhaseTimings::new("decode", 1, ms(5), ms(5))]
        );
    }

    #[utopia_async::test]
    async fn calls_are_counted_by_pool_and_kind_within_their_scope_only() {
        let ms = Duration::from_millis;
        let timings = Arc::new(Timings::default());
        timings
            .clone()
            .scope(async {
                Timings::called("project", "find", ms(30));
                Timings::called("console", "getDocument", ms(2));
                Timings::called("project", "find", ms(50));
                Timings::called("project", "count", ms(7));
            })
            .await;
        Timings::called("project", "find", ms(900));
        assert_eq!(
            timings.calls(),
            [
                CallTimings::new("project", "find", 2, ms(80), ms(50)),
                CallTimings::new("console", "getDocument", 1, ms(2), ms(2)),
                CallTimings::new("project", "count", 1, ms(7), ms(7)),
            ]
        );
    }

    #[utopia_async::test]
    async fn a_held_connection_counts_in_each_second_it_was_held_in() {
        let ms = Duration::from_millis;
        let timings = Timings::default();
        timings.spread("project", Hold::Read, ms(10_400), ms(12_300));
        timings.spread("project", Hold::Read, ms(11_000), ms(12_000));
        timings.spread("project", Hold::Write, ms(12_100), ms(12_200));
        timings.spread("console", Hold::Read, ms(12_000), ms(12_000));
        let seconds: Vec<_> =
            timings.seconds().iter().map(|s| (s.pool().to_owned(), s.hold(), s.second(), s.held())).collect();
        let project = || "project".to_owned();
        assert_eq!(
            seconds,
            [
                (project(), Hold::Read, 10, ms(600)),
                (project(), Hold::Read, 11, ms(2000)),
                (project(), Hold::Read, 12, ms(300)),
                (project(), Hold::Write, 12, ms(100)),
            ]
        );
    }

    /// Work that runs on in a task of its own is not the scope's, however long it holds a connection.
    #[utopia_async::test]
    async fn a_connection_held_beyond_the_scope_by_a_task_is_not_counted() {
        let timings = Arc::new(Timings::default());
        let mut task = None;
        let scoped = timings.clone().scope(async {
            let held = async { Timings::held_for("project", Hold::Write, Duration::from_millis(5)) };
            task = Some(utopia_async::spawn(held));
        });
        scoped.await;
        task.unwrap().await.unwrap();
        assert_eq!(timings.seconds(), []);
    }

    /// A call still running when its unit of work is dropped is counted by whatever ends it on drop.
    #[utopia_async::test]
    async fn a_call_dropped_with_its_scope_is_still_counted() {
        struct Running;
        impl Drop for Running {
            fn drop(&mut self) {
                Timings::called("project", "find", Duration::from_millis(5));
            }
        }
        let timings = Arc::new(Timings::default());
        let scoped = timings.clone().scope(async {
            let _running = Running;
            std::future::pending::<()>().await;
        });
        let _ = utopia_async::timeout(Duration::from_millis(10), scoped).await;
        assert_eq!(
            timings.calls(),
            [CallTimings::new("project", "find", 1, Duration::from_millis(5), Duration::from_millis(5))]
        );
    }

    #[utopia_async::test]
    async fn a_pop_the_pool_cannot_serve_counts_its_wait_and_no_connection() {
        let pool = Pool::new(Channel::new(), "db", 1, || async { Ok::<_, std::io::Error>(()) }, 0.05).unwrap();
        let held = pool.pop().await.unwrap();
        let timings = Arc::new(Timings::default());
        assert!(timings.clone().scope(pool.pop()).await.is_err());
        held.reclaim();
        assert_eq!(timings.pops(), 0);
        assert!(timings.wait() >= Duration::from_millis(40), "{:?}", timings.wait());
    }

    #[utopia_async::test]
    async fn a_pop_that_waits_for_a_held_connection_counts_the_wait() {
        let pool = Pool::new(Channel::new(), "db", 1, || async { Ok::<_, std::io::Error>(()) }, 5.0).unwrap();
        let held = pool.pop().await.unwrap();
        let releaser = utopia_async::spawn(async move {
            utopia_async::sleep(Duration::from_millis(50)).await;
            held.reclaim();
        });
        let timings = Arc::new(Timings::default());
        let connection = timings.clone().scope(pool.pop()).await.unwrap();
        connection.reclaim();
        releaser.await.unwrap();
        assert_eq!(timings.pops(), 1);
        assert!(timings.wait() >= Duration::from_millis(40), "{:?}", timings.wait());
    }

    #[utopia_async::test]
    async fn each_pool_has_its_own_share_of_the_pops_and_the_time() {
        let pool =
            |name, timeout| Pool::new(Channel::new(), name, 1, || async { Ok::<_, std::io::Error>(()) }, timeout);
        let (console, project, busy) =
            (pool("console", 1.0).unwrap(), pool("project", 1.0).unwrap(), pool("busy", 0.05).unwrap());
        let taken = busy.pop().await.unwrap();
        let timings = Arc::new(Timings::default());
        timings
            .clone()
            .scope(async {
                console.with(async |_: &()| Ok::<_, crate::Error>(())).await.unwrap();
                for _ in 0..2 {
                    project
                        .with(async |_: &()| {
                            utopia_async::sleep(Duration::from_millis(20)).await;
                            Ok::<_, crate::Error>(())
                        })
                        .await
                        .unwrap();
                }
                assert!(busy.pop().await.is_err());
            })
            .await;
        taken.reclaim();
        console.with(async |_: &()| Ok::<_, crate::Error>(())).await.unwrap();

        let pools = timings.pools();
        assert_eq!(
            pools.iter().map(|p| (p.name(), p.pops())).collect::<Vec<_>>(),
            [("console", 1), ("project", 2), ("busy", 0)]
        );
        assert!(pools[1].held() >= Duration::from_millis(40), "{:?}", pools[1]);
        assert!(pools[0].held() < pools[1].held(), "{pools:?}");
        assert!(pools[2].wait() >= Duration::from_millis(40), "{:?}", pools[2]);
        assert_eq!(pools[2].held(), Duration::ZERO);
        assert_eq!(pools.iter().map(PoolTimings::pops).sum::<u64>(), timings.pops());
        assert_eq!(pools.iter().map(PoolTimings::wait).sum::<Duration>(), timings.wait());
        assert_eq!(pools.iter().map(PoolTimings::held).sum::<Duration>(), timings.held());
    }
}
