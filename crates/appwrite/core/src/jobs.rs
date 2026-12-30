//! The work a process does after its answers ([`Jobs`]).

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Counts the work done after an answer, so that a stopping process can finish it
/// ([`crate::process::serve`]).
#[derive(Clone, Default)]
pub struct Jobs(Arc<AtomicUsize>);

/// One counted job, until it is dropped.
struct Running(Jobs);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Jobs {
    /// Runs `work` in a task of its own. It counts from this call until it ends or panics.
    /// Dropping the handle leaves the job running.
    pub fn spawn(&self, work: impl Future<Output = ()> + Send + 'static) -> utopia_async::JoinHandle<()> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let running = Running(self.clone());
        utopia_async::spawn(async move {
            let _running = running;
            work.await;
        })
    }

    /// Waits until every job has ended, at most until `deadline`. Returns how many have not.
    pub async fn finish(&self, deadline: Instant) -> usize {
        loop {
            let left = self.0.load(Ordering::SeqCst);
            if left == 0 || Instant::now() >= deadline {
                return left;
            }
            utopia_async::sleep(Duration::from_millis(20)).await;
        }
    }
}
