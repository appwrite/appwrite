//! Pools of resources that are costly to create and safe to reuse, such as
//! database or cache connections.
//!
//! A [`Pool`] creates resources on demand up to a fixed size, lends them as
//! [`Connection`]s, and takes them back for reuse or discards them. Callers
//! that find every resource lent wait up to the pool's timeout. Idle
//! connections live in an [`Adapter`]: a [`Stack`] that never waits, or a
//! [`Channel`] whose callers wait for a connection to come back. A
//! [`Group`] keeps pools by name. Pools report wait and use times and their
//! connection counts to a telemetry backend, and per unit of work through [`Timings`].
//!
//! What a pool does with a resource after failed work, and the upkeep of
//! idle resources, is up to the resource: implement [`Resource`].
//!
//! ```
//! use utopia_pools::{Channel, Pool};
//!
//! # utopia_async::run(async {
//! let pool = Pool::new(Channel::new(), "db", 4, || async { Ok::<_, std::io::Error>("connection".to_owned()) }, 1.0)?;
//!
//! let length = pool.with(async |connection: &String| Ok::<_, utopia_pools::Error>(connection.len())).await?;
//! assert_eq!(length, 10);
//! assert!(pool.is_full());
//! # Ok::<(), utopia_pools::Error>(())
//! # })?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! ```php
//! use Utopia\Pools\Adapter\Swoole;
//! use Utopia\Pools\Pool;
//!
//! use function Swoole\Coroutine\run;
//!
//! run(function () {
//!     $pool = new Pool(new Swoole(), 'db', 4, fn () => 'connection', timeout: 1.0);
//!
//!     echo $pool->use(fn (string $connection) => strlen($connection)), "\n"; // 10
//!     var_dump($pool->isFull()); // bool(true)
//! });
//! ```
//!
//! # PHP
//!
//! This crate replaces `utopia-php/pools`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `Utopia\Pools\Pool` | [`Pool`] |
//! | `Pool::use()`, `pop()`, `push()`, `release()`, `maintain()` | [`Pool::with`], [`Pool::pop`], [`Pool::push`], [`Pool::release`], [`Pool::maintain`] |
//! | `Pool::reclaim($c)` / `reclaim()`, `destroy($c)` / `destroy()` | [`Pool::reclaim`] / [`Pool::reclaim_all`], [`Pool::destroy`] / [`Pool::destroy_all`] |
//! | `Pool::count()`, `isEmpty()`, `isFull()`, `$name`, `$size`, `$timeout` | [`Pool::count`], [`Pool::is_empty`], [`Pool::is_full`], [`Pool::name`], [`Pool::size`], [`Pool::timeout`] |
//! | `Utopia\Pools\Connection` | [`Connection`] |
//! | `Utopia\Pools\Group` | [`Group`] (`use()` is [`Group::with`]) |
//! | `Utopia\Pools\Adapter` | [`Adapter`] |
//! | `Adapter\Stack` | [`Stack`] |
//! | `Adapter\Swoole` (coroutine channels) | [`Channel`] (tasks on an async runtime) |
//! | a resource's `reset()`, `reconnect()` and `tick()` methods | [`Resource::recover`], [`Resource::tick`] |
//! | `\InvalidArgumentException`, `\Exception` | [`Error::InvalidArgument`], [`Error::Exhausted`], [`Error::NotFound`], [`Error::Empty`]; `init`'s own error is [`Error::Init`] |

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod adapter;
mod group;
mod pool;
mod timings;

use std::future::Future;

pub use adapter::{Adapter, Channel, Stack};
pub use group::Group;
pub use pool::{Connection, Extra, Liveness, Pool, deadline, until};
pub use timings::{CallTimings, HeldSecond, Hold, PhaseTimings, PoolTimings, Timings};

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

/// Any error, as `init` and [`Resource::tick`] return them.
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Why a pool operation failed.
///
/// PHP: one variant per PHP exception (see [`Error::php_class`]).
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A size below 1 or a negative timeout.
    ///
    /// PHP: `\InvalidArgumentException`.
    #[error("{0}")]
    InvalidArgument(String),
    /// No connection became available within the timeout, or none was to take while the pool
    /// is stuck and fails fast ([`Pool::fail_fast`]).
    ///
    /// PHP: `\Exception` (`Pool '...' could not provide a connection ...`).
    #[error("{0}")]
    Exhausted(String),
    /// No connection became available before the deadline of [`until`], which came before the
    /// pool's timeout.
    ///
    /// Not in PHP: each `pop()` waits up to the timeout.
    #[error("{0}")]
    CutShort(String),
    /// A group has no pool of that name.
    ///
    /// PHP: `\Exception` (`Pool '...' not found`).
    #[error("{0}")]
    NotFound(String),
    /// A group was asked for no pools.
    ///
    /// PHP: `\Exception` (`Cannot use with empty names`).
    #[error("{0}")]
    Empty(String),
    /// Creating a resource failed: `init`'s error, untouched.
    ///
    /// PHP: whatever `init` threw, propagated as is.
    #[error("{0}")]
    Init(BoxError),
}

impl Error {
    /// The name of the exception class this error matches; for
    /// [`Error::Init`], `Exception` (the class of `init`'s error is its own).
    ///
    /// PHP: the class `utopia-php/pools` throws in the same case.
    pub fn php_class(&self) -> &'static str {
        match self {
            Error::InvalidArgument(_) => "InvalidArgumentException",
            Error::Exhausted(_) | Error::CutShort(_) | Error::NotFound(_) | Error::Empty(_) | Error::Init(_) => {
                "Exception"
            }
        }
    }
}

/// What a pooled resource does when the pool needs it to: recover after
/// failed work, and keep itself alive while idle. Both default to nothing:
/// a resource that cannot recover is discarded after a failure.
///
/// PHP: the duck-typed `reset()`, `reconnect()` and `tick()` methods the
/// pool probes for; a resource without `reset()` or `reconnect()` cannot
/// recover, except scalars, which are always reusable.
pub trait Resource: Send + Sync + 'static {
    /// Makes the resource reusable after failed work (resets its state,
    /// reconnects); returns whether it is. `false` discards it.
    ///
    /// PHP: `reset()` then `reconnect()`; either returning `false` or
    /// throwing means not recovered.
    fn recover(&self) -> impl Future<Output = bool> + Send {
        async { false }
    }

    /// Runs the resource's upkeep while idle (a ping a server expects); an
    /// error discards it.
    ///
    /// PHP: `tick()`.
    fn tick(&self) -> impl Future<Output = Result<(), BoxError>> + Send {
        async { Ok(()) }
    }
}

macro_rules! plain {
    ($($t:ty),*) => {$(
        /// A plain value: always reusable, no upkeep.
        impl Resource for $t {
            async fn recover(&self) -> bool {
                true
            }
        }
    )*};
}

plain!(String, &'static str, i64, u64, i32, u32, bool, ());

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    fn pool(size: usize, timeout: f64) -> Pool<String, Channel<String>> {
        Pool::new(Channel::new(), "test", size, || async { Ok::<_, std::io::Error>("x".to_owned()) }, timeout).unwrap()
    }

    #[utopia_async::test]
    async fn pops_until_exhausted_then_reports_counts() {
        let pool = pool(2, 0.0);
        let a = pool.pop().await.unwrap();
        let _b = pool.pop().await.unwrap();
        let error = pool.pop().await.unwrap_err();
        assert_eq!(
            error.to_string(),
            "Pool 'test' could not provide a connection within 0s (size 2, active 2, idle 0)"
        );
        pool.reclaim(&a);
        assert_eq!(pool.count(), 1);
    }

    #[utopia_async::test(threads = 4)]
    async fn waiters_share_the_pool_without_exceeding_it() {
        let created = Arc::new(AtomicUsize::new(0));
        let c = created.clone();
        let pool = Pool::new(
            Channel::new(),
            "stress",
            3,
            move || {
                c.fetch_add(1, Ordering::SeqCst);
                async { Ok::<_, std::io::Error>("x".to_owned()) }
            },
            5.0,
        )
        .unwrap();
        let tasks: Vec<_> = (0..20)
            .map(|_| {
                let pool = pool.clone();
                utopia_async::spawn(async move {
                    pool.with(async |_: &String| {
                        utopia_async::sleep(Duration::from_millis(5)).await;
                        Ok::<_, Error>(())
                    })
                    .await
                })
            })
            .collect();
        for t in tasks {
            t.await.unwrap().unwrap();
        }
        assert_eq!(created.load(Ordering::SeqCst), 3);
        assert!(pool.is_full());
    }

    #[utopia_async::test]
    async fn a_pop_dropped_while_creating_frees_its_slot() {
        let pool = Pool::new(
            Channel::new(),
            "slow",
            1,
            || async {
                utopia_async::sleep(Duration::from_millis(20)).await;
                Ok::<_, std::io::Error>("x".to_owned())
            },
            1.0,
        )
        .unwrap();
        // Dropped mid-creation (a cancelled request).
        assert!(utopia_async::timeout(Duration::from_millis(1), pool.pop()).await.is_err());
        assert_eq!(pool.count(), 1);
        let connection = pool.pop().await.unwrap();
        assert_eq!(connection.resource(), "x");
    }

    #[test]
    fn extras_are_bounded_across_clones_until_dropped() {
        let pool = pool(4, 0.0);
        let clone = pool.clone();
        let first = pool.extra(2).unwrap();
        let second = clone.extra(2).unwrap();
        assert!(pool.extra(2).is_none());
        assert!(pool.extra(0).is_none());
        drop(first);
        let third = clone.extra(2).unwrap();
        assert!(pool.extra(2).is_none());
        drop((second, third));
        assert!(pool.extra(1).is_some());
        assert_eq!(pool.count(), 4);
    }

    #[test]
    fn clones_share_an_identity_no_other_pool_has() {
        let (one, other) = (pool(1, 0.0), pool(1, 0.0));
        assert_eq!(one.identity(), one.clone().identity());
        assert_ne!(one.identity(), other.identity());
    }

    #[utopia_async::test(threads = 2)]
    async fn waiters_are_counted_until_served_or_dropped() {
        let pool = pool(1, 5.0);
        let held = pool.pop().await.unwrap();
        assert_eq!(pool.waiting(), 0);
        let served = utopia_async::spawn({
            let pool = pool.clone();
            async move { pool.pop().await.map(|connection| pool.reclaim(&connection).count()) }
        });
        let dropped = utopia_async::spawn({
            let pool = pool.clone();
            async move { utopia_async::timeout(Duration::from_millis(100), pool.pop()).await.is_err() }
        });
        while pool.waiting() < 2 {
            utopia_async::sleep(Duration::from_millis(1)).await;
        }
        assert!(dropped.await.unwrap());
        assert_eq!(pool.waiting(), 1);
        assert!(pool.longest_wait() >= Duration::from_millis(100));
        pool.reclaim(&held);
        assert_eq!(served.await.unwrap().unwrap(), 1);
        assert_eq!(pool.waiting(), 0);
        assert_eq!(pool.longest_wait(), Duration::ZERO);
    }

    /// A pool that fails fast refuses a new pop at once while a pop timed out lately and a
    /// quarter of the pool waits, the longest for half the timeout; a pop already waiting
    /// still gets the next connection handed back, and the pool is no longer stuck.
    #[utopia_async::test(threads = 4)]
    async fn a_stuck_pool_that_fails_fast_refuses_new_pops_at_once() {
        let pool = pool(1, 0.2);
        pool.fail_fast();
        let held = pool.pop().await.unwrap();
        assert!(!pool.is_stuck(), "no pop has timed out");
        assert!(pool.pop().await.is_err(), "waits its whole timeout");
        let waiter = utopia_async::spawn({
            let pool = pool.clone();
            async move { pool.pop().await.map(|connection| pool.reclaim(&connection).count()) }
        });
        while pool.longest_wait() < Duration::from_millis(100) {
            utopia_async::sleep(Duration::from_millis(1)).await;
        }
        assert!(pool.is_stuck());
        let start = std::time::Instant::now();
        let error = pool.pop().await.unwrap_err();
        assert!(start.elapsed() < Duration::from_millis(50), "refused at once");
        assert!(matches!(error, Error::Exhausted(_)));
        assert_eq!(
            error.to_string(),
            "Pool 'test' could not provide a connection: its pops time out (size 1, active 1, idle 0)"
        );
        assert_eq!(pool.waiting(), 1, "the refused pop never waited");
        pool.reclaim(&held);
        assert_eq!(waiter.await.unwrap().unwrap(), 1);
        assert!(!pool.is_stuck());
    }

    /// Without [`Pool::fail_fast`] a stuck pool's pops wait their whole timeout, as PHP's do.
    #[utopia_async::test(threads = 4)]
    async fn a_stuck_pool_waits_unless_it_fails_fast() {
        let pool = pool(1, 0.2);
        let _held = pool.pop().await.unwrap();
        assert!(pool.pop().await.is_err());
        let waiter = utopia_async::spawn({
            let pool = pool.clone();
            async move { pool.pop().await.is_err() }
        });
        while pool.longest_wait() < Duration::from_millis(100) {
            utopia_async::sleep(Duration::from_millis(1)).await;
        }
        assert!(pool.is_stuck());
        let start = std::time::Instant::now();
        assert!(pool.pop().await.is_err());
        assert!(start.elapsed() >= Duration::from_millis(150), "waited the timeout");
        assert!(waiter.await.unwrap());
    }

    #[test]
    fn rejects_invalid_sizes() {
        let error = Pool::new(Stack::<String>::new(), "p", 0, || async { Ok::<_, std::io::Error>(String::new()) }, 0.0)
            .unwrap_err();
        assert_eq!(error.to_string(), "Pool 'p' size must be at least 1, got 0.");
    }
}
