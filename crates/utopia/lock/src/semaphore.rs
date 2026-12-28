//! In-process locks: a [`Semaphore`] for a bounded number of holders and a
//! [`Mutex`] for one.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::{Error, Lock, Wait};

/// At most `permits` holders at a time, within one process.
pub struct Semaphore {
    permits: usize,
    inner: utopia_async::sync::Semaphore,
    /// Permits handed out and not yet released; makes [`Lock::release`] idempotent.
    held: AtomicUsize,
}

impl Semaphore {
    /// A semaphore with `permits` holders at most.
    ///
    /// Fails with [`Error::InvalidArgument`] when `permits` is below 1.
    ///
    /// PHP: fails like PHP for fewer than one permit.
    pub fn new(permits: i64) -> Result<Self, Error> {
        if permits < 1 {
            return Err(Error::InvalidArgument("Permits must be at least 1".into()));
        }
        let permits = permits as usize;
        Ok(Self { permits, inner: utopia_async::sync::Semaphore::new(permits), held: AtomicUsize::new(0) })
    }

    /// The number of holders allowed at a time.
    pub fn permits(&self) -> usize {
        self.permits
    }

    fn take(&self, permit: utopia_async::sync::SemaphorePermit<'_>) -> bool {
        permit.forget();
        self.held.fetch_add(1, Ordering::AcqRel);
        true
    }

    async fn acquire_inner(&self, wait: Wait) -> bool {
        match wait {
            Wait::None => self.inner.try_acquire().map(|p| self.take(p)).unwrap_or(false),
            Wait::For(d) => match utopia_async::timeout(d, self.inner.acquire()).await {
                Ok(Ok(p)) => self.take(p),
                _ => false,
            },
            Wait::Forever => self.inner.acquire().await.map(|p| self.take(p)).unwrap_or(false),
        }
    }

    fn release_inner(&self) {
        if self.held.try_update(Ordering::AcqRel, Ordering::Acquire, |h| h.checked_sub(1)).is_ok() {
            self.inner.add_permits(1);
        }
    }
}

impl Lock for Semaphore {
    /// Takes a permit, waiting for one to be released as long as `wait`
    /// allows.
    async fn acquire(&self, wait: Wait) -> Result<bool, Error> {
        Ok(self.acquire_inner(wait).await)
    }

    /// Takes a permit if one is free.
    async fn try_acquire(&self) -> Result<bool, Error> {
        Ok(self.acquire_inner(Wait::None).await)
    }

    /// Returns a permit. Releasing more often than acquiring adds none.
    async fn release(&self) -> Result<(), Error> {
        self.release_inner();
        Ok(())
    }

    /// [`Error::Contention`]: no permit was free in time.
    fn contention(&self) -> Error {
        Error::Contention("Failed to acquire semaphore within timeout".into())
    }

    fn abandon(&self) {
        self.release_inner();
    }
}

/// One holder at a time, within one process.
pub struct Mutex(Semaphore);

impl Default for Mutex {
    /// An unlocked mutex; the same as [`Mutex::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl Mutex {
    /// An unlocked mutex.
    pub fn new() -> Self {
        Self(Semaphore { permits: 1, inner: utopia_async::sync::Semaphore::new(1), held: AtomicUsize::new(0) })
    }
}

impl Lock for Mutex {
    /// Locks the mutex, waiting for the holder to release it as long as
    /// `wait` allows.
    async fn acquire(&self, wait: Wait) -> Result<bool, Error> {
        Ok(self.0.acquire_inner(wait).await)
    }

    /// Locks the mutex if no one holds it.
    async fn try_acquire(&self) -> Result<bool, Error> {
        Ok(self.0.acquire_inner(Wait::None).await)
    }

    /// Unlocks the mutex. Releasing an unlocked mutex does nothing.
    async fn release(&self) -> Result<(), Error> {
        self.0.release_inner();
        Ok(())
    }

    /// [`Error::Contention`]: the mutex stayed held for the whole wait.
    fn contention(&self) -> Error {
        Error::Contention("Failed to acquire mutex within timeout".into())
    }

    fn abandon(&self) {
        self.0.release_inner();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;

    #[utopia_async::test]
    async fn a_cancelled_section_releases_the_mutex() {
        let m = Mutex::new();
        let pending = m.with_lock(Wait::None, std::future::pending::<()>());
        assert!(utopia_async::timeout(Duration::from_millis(20), pending).await.is_err());
        assert!(m.try_acquire().await.unwrap(), "the cancelled section must release its permit");
        assert!(!m.try_acquire().await.unwrap());
    }

    #[utopia_async::test]
    async fn mutex_excludes_and_release_is_idempotent() {
        let m = Mutex::new();
        assert!(m.try_acquire().await.unwrap());
        assert!(!m.try_acquire().await.unwrap());
        m.release().await.unwrap();
        m.release().await.unwrap();
        assert!(m.try_acquire().await.unwrap());
        assert!(!m.try_acquire().await.unwrap(), "a double release must not add a permit");
    }

    #[utopia_async::test]
    async fn semaphore_caps_concurrency() {
        let s = Arc::new(Semaphore::new(3).unwrap());
        let live = Arc::new(AtomicUsize::new(0));
        let max = Arc::new(AtomicUsize::new(0));
        let tasks: Vec<_> = (0..10)
            .map(|_| {
                let (s, live, max) = (s.clone(), live.clone(), max.clone());
                utopia_async::spawn(async move {
                    s.with_lock(Wait::Forever, async {
                        let now = live.fetch_add(1, Ordering::SeqCst) + 1;
                        max.fetch_max(now, Ordering::SeqCst);
                        utopia_async::sleep(Duration::from_millis(5)).await;
                        live.fetch_sub(1, Ordering::SeqCst);
                    })
                    .await
                    .unwrap();
                })
            })
            .collect();
        for t in tasks {
            t.await.unwrap();
        }
        assert_eq!(max.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn rejects_invalid_permits() {
        assert_eq!(Semaphore::new(0).err().map(|e| e.to_string()).as_deref(), Some("Permits must be at least 1"));
    }
}
