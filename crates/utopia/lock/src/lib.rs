//! Locks that keep concurrent tasks, processes or servers out of the same
//! section: an in-process [`Mutex`] and [`Semaphore`], a [`File`] lock shared
//! between processes on one machine, and a [`Distributed`] lock held in
//! Redis.
//!
//! Every lock implements [`Lock`]: acquire it with a [`Wait`], release it,
//! or run a section under it with [`Lock::with_lock`]. [`Mutex`] and
//! [`Semaphore`] are async: a held lock is waited on for as long as the
//! [`Wait`] allows.
//!
//! # PHP
//!
//! This crate replaces `utopia-php/lock`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `Utopia\Lock\Lock` (interface) | [`Lock`] |
//! | `Lock::acquire(float $timeout)` | [`Lock::acquire`] with a [`Wait`] (`Wait::from_secs_f64` keeps PHP's float convention) |
//! | `Lock::tryAcquire()`, `release()`, `withLock()` | [`Lock::try_acquire`], [`Lock::release`], [`Lock::with_lock`] |
//! | `Utopia\Lock\Distributed` | [`Distributed`] (Redis `SET NX EX` lease with a token) |
//! | `Utopia\Lock\Mutex` | [`Mutex`] |
//! | `Utopia\Lock\Semaphore` | [`Semaphore`] |
//! | `Utopia\Lock\File` | [`File`] (`flock(2)`) |
//! | `Utopia\Lock\Exception`, `Exception\Contention` | [`Error::Lock`], [`Error::Contention`] |
//!
//! PHP's `Mutex` and `Semaphore` fall back to plain counters outside a Swoole
//! coroutine; in Rust they are always the coroutine (async) version.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod distributed;
mod error;
mod file;
mod semaphore;

use std::future::Future;
use std::time::Duration;

pub use distributed::Distributed;
pub use error::Error;
pub use file::{File, Mode};
pub use semaphore::{Mutex, Semaphore};

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

/// How long [`Lock::acquire`] waits for a lock someone else holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wait {
    /// Try once.
    None,
    /// Retry until this much time has passed.
    For(Duration),
    /// Wait until acquired.
    ///
    /// PHP: a negative timeout.
    Forever,
}

impl Wait {
    /// A wait from a timeout in seconds: `0.0` (or NaN) tries once, a
    /// negative value waits forever, and anything else waits that long.
    ///
    /// PHP: the convention of the `float $timeout` argument of
    /// `acquire()`.
    pub fn from_secs_f64(timeout: f64) -> Self {
        if timeout < 0.0 {
            Wait::Forever
        } else if timeout == 0.0 || timeout.is_nan() {
            Wait::None
        } else {
            Wait::For(Duration::from_secs_f64(timeout.min(1e9)))
        }
    }

    /// The wait as a timeout in seconds: `0.0` for [`Wait::None`] and `-1.0`
    /// for [`Wait::Forever`]; the inverse of [`Wait::from_secs_f64`].
    ///
    /// PHP: the timeout as PHP would have passed it.
    pub fn as_secs_f64(self) -> f64 {
        match self {
            Wait::None => 0.0,
            Wait::For(d) => d.as_secs_f64(),
            Wait::Forever => -1.0,
        }
    }
}

/// A lock that can be acquired, released, and held around a section.
pub trait Lock: Sync {
    /// Acquires the lock, waiting as long as `wait` allows. Returns whether it was acquired.
    fn acquire(&self, wait: Wait) -> impl Future<Output = Result<bool, Error>> + Send;

    /// Tries once to acquire the lock.
    fn try_acquire(&self) -> impl Future<Output = Result<bool, Error>> + Send;

    /// Releases the lock. Safe to call when it is not held.
    fn release(&self) -> impl Future<Output = Result<(), Error>> + Send;

    /// The error [`Lock::with_lock`] returns when the lock cannot be acquired.
    fn contention(&self) -> Error;

    /// Releases the lock without waiting, for a [`Lock::with_lock`] whose
    /// future is dropped before its section finishes. Locks whose release
    /// needs I/O leave the lock to expire.
    fn abandon(&self) {}

    /// Acquires the lock, runs `section`, then releases the lock, also when
    /// `section` returns an error. Fails with [`Error::Contention`] when the
    /// lock cannot be acquired in time.
    fn with_lock<T: Send, F: Future<Output = T> + Send>(
        &self,
        wait: Wait,
        section: F,
    ) -> impl Future<Output = Result<T, Error>> + Send {
        async move {
            if !self.acquire(wait).await? {
                return Err(self.contention());
            }
            let guard = Abandon(Some(self));
            let result = section.await;
            std::mem::forget(guard);
            self.release().await?;
            Ok(result)
        }
    }
}

/// Abandons the lock it holds when dropped: [`Lock::with_lock`] forgets it
/// once the section finishes, so it only runs when the future is cancelled.
struct Abandon<'a, L: Lock + ?Sized>(Option<&'a L>);

impl<L: Lock + ?Sized> Drop for Abandon<'_, L> {
    fn drop(&mut self) {
        if let Some(lock) = self.0.take() {
            lock.abandon();
        }
    }
}
