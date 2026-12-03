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
//! # Ok::<(), utopia_pools::Error>(())
//! # })?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

utopia_async::task_local! {
    static CURRENT: Arc<Timings>;
}

/// Connections taken, time waited for them and time held.
#[derive(Debug, Default)]
pub struct Timings {
    pops: AtomicU64,
    wait: AtomicU64,
    held: AtomicU64,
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

    pub(crate) fn popped(waited: Duration, took: bool) {
        let _ = CURRENT.try_with(|t| {
            if took {
                t.pops.fetch_add(1, Ordering::Relaxed);
            }
            t.wait.fetch_add(nanos(waited), Ordering::Relaxed);
        });
    }

    pub(crate) fn released(held: Duration) {
        let _ = CURRENT.try_with(|t| {
            t.held.fetch_add(nanos(held), Ordering::Relaxed);
        });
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
}
