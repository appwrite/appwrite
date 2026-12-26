//! Admits work that needs much memory while the process has room for it.

use std::sync::{Arc, Mutex};

use appwrite_core::{Error, Result};
use utopia_async::sync::{Mutex as Turn, Notify};
use utopia_system::{MEMORY_FREEZE_RATIO, MemoryUse};

/// Holds work back while the memory in use, with what the work running was admitted for, leaves
/// no room for it below [`MEMORY_FREEZE_RATIO`] of the limit.
#[derive(Clone)]
pub(crate) struct Admission(Arc<Shared>);

struct Shared {
    /// The memory in use and its limit; `None` where it cannot be read, which admits everything.
    read: fn() -> Option<MemoryUse>,
    /// Work is admitted in the order asked: whoever holds the turn is next.
    turn: Turn<()>,
    running: Mutex<Running>,
    ended: Notify,
}

#[derive(Default)]
struct Running {
    count: usize,
    /// What the work running was admitted for, in bytes.
    reserved: u64,
}

/// The share of work that was admitted, given back when it ends.
struct Share {
    shared: Arc<Shared>,
    need: u64,
}

impl Drop for Share {
    fn drop(&mut self) {
        let mut running = self.shared.running.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        running.count -= 1;
        running.reserved -= self.need;
        drop(running);
        self.shared.ended.notify_one();
    }
}

impl Admission {
    pub(crate) fn new(read: fn() -> Option<MemoryUse>) -> Self {
        Self(Arc::new(Shared { read, turn: Turn::new(()), running: Mutex::default(), ended: Notify::new() }))
    }

    /// Runs `work`, which needs `need` bytes, on the blocking pool once there is room for it.
    /// Work that finds nothing running starts at once, so work larger than the room runs alone.
    pub(crate) async fn run<T: Send + 'static>(
        &self,
        need: u64,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T> {
        let share = self.admit(need).await;
        // The work holds the share, not the caller: work that started runs to its end even when
        // the caller is gone.
        utopia_async::spawn_blocking(move || {
            let _share = share;
            let output = work();
            release();
            output
        })
        .await
        .map_err(|error| Error::internal(error.to_string()))
    }

    async fn admit(&self, need: u64) -> Share {
        let _turn = self.0.turn.lock().await;
        loop {
            let ended = self.0.ended.notified();
            if self.0.reserve(need) {
                return Share { shared: self.0.clone(), need };
            }
            ended.await;
        }
    }
}

/// Returns what the system allocator keeps of the memory work has freed, so the next reading
/// shows it as free: libraries in C allocate there, and it keeps freed memory for each thread.
/// Only glibc has the call; elsewhere nothing happens.
fn release() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: `malloc_trim` only returns free memory to the system, from any thread.
    unsafe {
        libc::malloc_trim(0);
    }
}

impl Shared {
    fn reserve(&self, need: u64) -> bool {
        // Read and reserved under one lock, and read anew each time: no two pieces of work are
        // admitted on the same reading.
        let mut running = self.running.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(memory) = (self.read)() {
            // Work admitted a moment ago has not taken its memory yet, so what it was admitted
            // for counts beside the reading. Memory it has taken is then counted twice, which
            // holds work back longer than needed rather than admit too much: the reading alone
            // cannot tell the work's memory from what else the process holds.
            let used = memory.used.saturating_add(running.reserved);
            let room = (memory.limit as f64 * MEMORY_FREEZE_RATIO) as u64;
            if running.count > 0 && used.saturating_add(need) > room {
                return false;
            }
        }
        running.count += 1;
        running.reserved += need;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    const NEED: u64 = 300;

    /// Room for two pieces of work of [`NEED`] beside what is in use: 0.75 of 1,000 is 750.
    fn small() -> Option<MemoryUse> {
        Some(MemoryUse { used: 100, limit: 1_000 })
    }

    #[test]
    fn work_beyond_the_free_memory_waits() {
        let runtime = utopia_async::Builder::multi_thread().threads(2).blocking_threads(8).build().unwrap();
        let admission = Admission::new(small);
        let (running, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let tasks: Vec<_> = (0..6)
            .map(|_| {
                let (admission, running, most) = (admission.clone(), running.clone(), most.clone());
                runtime.spawn(async move {
                    let work = move || {
                        most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(50));
                        running.fetch_sub(1, Ordering::SeqCst);
                    };
                    admission.run(NEED, work).await
                })
            })
            .collect();
        for task in tasks {
            runtime.block_on(task).unwrap().unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 2);
        assert_eq!(admission.0.running.lock().unwrap().reserved, 0);
    }

    /// A caller that waits longer than its request lasts is dropped by the server: it leaves the
    /// line without a share, and the next caller takes its turn.
    #[test]
    fn a_caller_that_gives_up_waiting_leaves_nothing_behind() {
        let runtime = utopia_async::Builder::multi_thread().threads(2).blocking_threads(8).build().unwrap();
        let admission = Admission::new(small);
        runtime.block_on(async {
            let (first, second) = (admission.admit(NEED).await, admission.admit(NEED).await);
            let waiting = utopia_async::timeout(Duration::from_millis(50), admission.run(NEED, || ())).await;
            assert!(waiting.is_err());
            assert_eq!(admission.0.running.lock().unwrap().reserved, 2 * NEED);
            drop(first);
            utopia_async::timeout(Duration::from_secs(5), admission.run(NEED, || ())).await.unwrap().unwrap();
            drop(second);
        });
        assert_eq!(admission.0.running.lock().unwrap().reserved, 0);
    }

    #[test]
    fn work_larger_than_the_room_runs_alone() {
        let runtime = utopia_async::Builder::multi_thread().threads(2).blocking_threads(8).build().unwrap();
        let admission = Admission::new(small);
        let (running, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let tasks: Vec<_> = (0..3)
            .map(|_| {
                let (admission, running, most) = (admission.clone(), running.clone(), most.clone());
                runtime.spawn(async move {
                    let work = move || {
                        most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(20));
                        running.fetch_sub(1, Ordering::SeqCst);
                    };
                    admission.run(5_000, work).await
                })
            })
            .collect();
        for task in tasks {
            runtime.block_on(task).unwrap().unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 1);
    }
}
