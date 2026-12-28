//! Yielding inside long reads, for callers that await the library.
//!
//! Turning tens of thousands of rows into documents runs for a few hundred
//! milliseconds without awaiting anything that waits. On a server, every
//! other task on that thread waits as long. Inside [`cooperative`], those
//! loops let the runtime run other tasks every few milliseconds.
//!
//! Outside it they never yield: some callers drive the library with
//! `now_or_never()` (PHP's synchronous callbacks in the compat extension),
//! and a read that returns `Pending` once reads as no document to them.

use std::future::Future;
use std::time::{Duration, Instant};

utopia_async::task_local! {
    static COOPERATIVE: ();
}

/// How long a loop runs before it yields.
const SLICE: Duration = Duration::from_millis(5);

/// How many items a loop handles between looks at the clock.
const CHECK_EVERY: u32 = 64;

/// Runs `future` with the library's long loops yielding to the runtime. Only
/// for a future that is awaited, never one polled once (`now_or_never()`).
pub async fn cooperative<F: Future>(future: F) -> F::Output {
    COOPERATIVE.scope((), future).await
}

/// Paces a loop: [`Pace::step`] after each item yields once the loop ran
/// for [`SLICE`], inside [`cooperative`].
pub(crate) struct Pace {
    started: Option<Instant>,
    items: u32,
}

impl Pace {
    pub(crate) fn new() -> Self {
        let started = COOPERATIVE.try_with(|_| Instant::now()).ok();
        Self { started, items: 0 }
    }

    pub(crate) async fn step(&mut self) {
        let Some(started) = self.started else { return };
        self.items += 1;
        if self.items < CHECK_EVERY {
            return;
        }
        self.items = 0;
        if started.elapsed() >= SLICE {
            utopia_async::yield_now().await;
            self.started = Some(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;

    use super::*;

    async fn spin(items: u32) {
        let mut pace = Pace::new();
        for _ in 0..items {
            std::thread::sleep(Duration::from_micros(100));
            pace.step().await;
        }
    }

    #[utopia_async::test]
    async fn a_loop_yields_only_inside_cooperative() {
        // 200 items of 100 µs: past a slice, so a cooperative loop yields.
        assert!(spin(200).now_or_never().is_some(), "a loop outside cooperative() yielded");
        assert!(cooperative(spin(200)).now_or_never().is_none(), "a cooperative loop held the thread");
        cooperative(spin(200)).await;
    }
}
