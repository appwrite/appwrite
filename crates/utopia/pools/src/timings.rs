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
use std::time::Duration;

utopia_async::task_local! {
    static CURRENT: Arc<Timings>;
}

/// Connections taken, time waited for them and time held, in all and for each pool.
#[derive(Debug, Default)]
pub struct Timings {
    pops: AtomicU64,
    wait: AtomicU64,
    held: AtomicU64,
    pools: Mutex<Vec<PoolTimings>>,
}

/// The share of one pool in a [`Timings`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolTimings {
    name: Arc<str>,
    pops: u64,
    wait: Duration,
    held: Duration,
}

impl PoolTimings {
    /// A share: `pops` connections taken from the pool named `name`, held for `held`, of
    /// which `wait` was spent waiting for them.
    pub fn new(name: &str, pops: u64, wait: Duration, held: Duration) -> Self {
        Self { name: name.into(), pops, wait, held }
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

    pub(crate) fn popped(pool: &Arc<str>, waited: Duration, took: bool) {
        let _ = CURRENT.try_with(|t| {
            if took {
                t.pops.fetch_add(1, Ordering::Relaxed);
            }
            t.wait.fetch_add(nanos(waited), Ordering::Relaxed);
            t.pool(pool, |p| {
                p.pops += u64::from(took);
                p.wait += waited;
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
            pools.push(PoolTimings { name: name.clone(), pops: 0, wait: Duration::ZERO, held: Duration::ZERO });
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
