//! Advisory locks on files, shared between processes on one machine.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rustix::fs::{Access, FlockOperation};

use crate::{Error, Lock, Wait};

/// Whether a [`File`] lock excludes every other holder or only exclusive
/// ones.
///
/// PHP: the `flock(2)` mode, `LOCK_EX` or `LOCK_SH`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// One holder at a time.
    Exclusive,
    /// Any number of shared holders, while no one holds it exclusively.
    Shared,
}

/// An advisory lock on a file, held through an open handle. Two handles on
/// the same path conflict, also within one process.
pub struct File {
    path: String,
    mode: Mode,
    handle: std::sync::Mutex<Option<std::fs::File>>,
    /// Whether this instance holds the lock. `flock` grants a lock again
    /// through the same open file, so this keeps a second acquisition
    /// through one instance from succeeding while the first holds it.
    held: AtomicBool,
}

impl File {
    /// A lock on the file at `path`, taken in `mode`.
    ///
    /// Nothing is opened until the first acquisition, which creates the file
    /// if needed. It fails with [`Error::Lock`] when the directory is missing
    /// or not writable, and with [`Error::Runtime`] when the file cannot be
    /// opened.
    pub fn new(path: impl Into<String>, mode: Mode) -> Self {
        Self { path: path.into(), mode, handle: std::sync::Mutex::new(None), held: AtomicBool::new(false) }
    }

    /// The path of the lock file.
    pub fn path(&self) -> &str {
        &self.path
    }

    fn open(&self) -> Result<(), Error> {
        let mut handle = self.handle.lock().unwrap_or_else(|e| e.into_inner());
        if handle.is_some() {
            return Ok(());
        }
        let directory = php_std::path::dirname(&self.path);
        if !Path::new(&directory).is_dir() {
            return Err(Error::Lock(format!("Lock file directory does not exist: {directory}")));
        }
        if rustix::fs::access(directory.as_str(), Access::WRITE_OK).is_err() && !Path::new(&self.path).exists() {
            return Err(Error::Lock(format!("Lock file directory is not writable: {directory}")));
        }
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.path)
            .map_err(|_| Error::Runtime(format!("Failed to open lock file: {}", self.path)))?;
        *handle = Some(file);
        Ok(())
    }
}

impl File {
    /// Unlocks and closes the file.
    fn unlock(&self) {
        let mut handle = self.handle.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(file) = handle.take() {
            let _ = rustix::fs::flock(&file, FlockOperation::Unlock);
        }
        self.held.store(false, Ordering::Release);
    }
}

impl Lock for File {
    /// Retries with a growing delay (10 ms doubling up to 250 ms) until the
    /// lock is taken or the wait runs out; [`Wait::Forever`] until it is
    /// released.
    async fn acquire(&self, wait: Wait) -> Result<bool, Error> {
        self.open()?;
        let deadline = match wait {
            Wait::None => return self.try_acquire().await,
            Wait::For(timeout) => Some(Instant::now() + timeout),
            Wait::Forever => None,
        };
        let mut delay = 0.01_f64;
        loop {
            if self.try_acquire().await? {
                return Ok(true);
            }
            let remaining =
                deadline.map_or(f64::INFINITY, |d| d.saturating_duration_since(Instant::now()).as_secs_f64());
            if remaining <= 0.0 {
                return Ok(false);
            }
            utopia_async::sleep(Duration::from_micros((delay.min(remaining) * 1_000_000.0) as u64)).await;
            delay = (delay * 2.0).min(0.25);
        }
    }

    /// Opens the file if needed and tries once to lock it, without blocking.
    async fn try_acquire(&self) -> Result<bool, Error> {
        self.open()?;
        let handle = self.handle.lock().unwrap_or_else(|e| e.into_inner());
        let Some(file) = handle.as_ref() else { return Ok(false) };
        if self.held.load(Ordering::Acquire) {
            return Ok(false);
        }
        let operation = match self.mode {
            Mode::Exclusive => FlockOperation::NonBlockingLockExclusive,
            Mode::Shared => FlockOperation::NonBlockingLockShared,
        };
        // EWOULDBLOCK is another holder; anything else (an unsupported
        // filesystem, no kernel lock left) is a failure, not contention.
        match rustix::fs::flock(file, operation) {
            Ok(()) => {
                self.held.store(true, Ordering::Release);
                Ok(true)
            }
            Err(rustix::io::Errno::WOULDBLOCK) => Ok(false),
            Err(e) => Err(Error::Lock(format!("Failed to lock {}: {e}", self.path))),
        }
    }

    /// Unlocks and closes the file; the next acquisition reopens it.
    async fn release(&self) -> Result<(), Error> {
        self.unlock();
        Ok(())
    }

    fn abandon(&self) {
        self.unlock();
    }

    /// [`Error::Contention`] naming the lock file.
    fn contention(&self) -> Error {
        Error::Contention(format!("Failed to acquire file lock on {} within timeout", self.path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[utopia_async::test]
    async fn two_handles_conflict() {
        let path = std::env::temp_dir().join(format!("utopia-lock-test-{}", std::process::id()));
        let path = path.to_string_lossy().into_owned();
        let a = File::new(&path, Mode::Exclusive);
        let b = File::new(&path, Mode::Exclusive);
        assert!(a.try_acquire().await.unwrap());
        assert!(!b.try_acquire().await.unwrap());
        assert!(!b.acquire(Wait::For(Duration::from_millis(30))).await.unwrap());
        a.release().await.unwrap();
        assert!(b.try_acquire().await.unwrap());
        b.release().await.unwrap();
        let _ = std::fs::remove_file(&path);
    }

    #[utopia_async::test]
    async fn one_instance_is_held_once() {
        let path = std::env::temp_dir().join(format!("utopia-lock-once-{}", std::process::id()));
        let path = path.to_string_lossy().into_owned();
        let lock = File::new(&path, Mode::Exclusive);
        assert!(lock.try_acquire().await.unwrap());
        assert!(!lock.try_acquire().await.unwrap(), "the same instance must not enter twice");
        lock.release().await.unwrap();
        assert!(lock.try_acquire().await.unwrap());
        lock.release().await.unwrap();
        let _ = std::fs::remove_file(&path);
    }

    #[utopia_async::test]
    async fn a_cancelled_section_releases_the_lock() {
        let path = std::env::temp_dir().join(format!("utopia-lock-cancel-{}", std::process::id()));
        let path = path.to_string_lossy().into_owned();
        let lock = File::new(&path, Mode::Exclusive);
        let pending = lock.with_lock(Wait::None, std::future::pending::<()>());
        assert!(utopia_async::timeout(Duration::from_millis(20), pending).await.is_err());
        let other = File::new(&path, Mode::Exclusive);
        assert!(other.try_acquire().await.unwrap());
        other.release().await.unwrap();
        let _ = std::fs::remove_file(&path);
    }

    #[utopia_async::test]
    async fn missing_directory() {
        let f = File::new("/nonexistent-dir-xyz/a.lock", Mode::Exclusive);
        let e = f.try_acquire().await.unwrap_err();
        assert_eq!(e.to_string(), "Lock file directory does not exist: /nonexistent-dir-xyz");
        assert_eq!(e.php_class(), "Utopia\\Lock\\Exception");
    }
}
