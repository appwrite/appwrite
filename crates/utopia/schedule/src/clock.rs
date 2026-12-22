//! Time sources for the scheduler: the wall clock, and a test clock that stands still until
//! advanced.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use time::OffsetDateTime;

/// The time source and sleeper of a [`Scheduler`](crate::Scheduler).
///
/// Schedules are about wall-clock time, which a runtime's paused timer does not control, so the
/// clock is injected. That is what makes timing defects testable: a scheduler driven by a
/// [`TestClock`] can reproduce a tick phase sitting milliseconds before a minute boundary, the
/// kind of state a wall clock only reaches in production.
pub trait Clock: Send + Sync {
    /// The current moment.
    fn now(&self) -> OffsetDateTime;

    /// Waits `duration`.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send;
}

impl<T: Clock + ?Sized> Clock for Arc<T> {
    /// The shared clock's moment.
    fn now(&self) -> OffsetDateTime {
        (**self).now()
    }

    /// Sleeps on the shared clock.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        (**self).sleep(duration)
    }
}

/// The wall clock. Sleeping is tokio's timer.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    /// Now, in UTC.
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    /// Sleeps `duration` on tokio's timer.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        tokio::time::sleep(duration)
    }
}

/// A deterministic clock for tests: time stands still until advanced, and sleeping advances it
/// instead of waiting. Sub-second phases (a tick starting 59 milliseconds before a minute
/// boundary, a 60 second sleep that resumes 1.5 milliseconds late) become exact, repeatable
/// fixtures.
///
/// Share it with the scheduler through an `Arc` to advance it from the test.
///
/// ```
/// use std::time::Duration;
///
/// use time::macros::datetime;
/// use utopia_schedule::{Clock, TestClock};
///
/// let clock = TestClock::new(datetime!(2026-08-17 15:59:59.941 UTC));
///
/// clock.advance(Duration::from_millis(59));
/// assert_eq!(clock.now(), datetime!(2026-08-17 16:00:00 UTC));
/// ```
#[derive(Debug)]
pub struct TestClock {
    now: Mutex<OffsetDateTime>,
}

impl TestClock {
    /// A clock standing at `start`.
    pub fn new(start: OffsetDateTime) -> Self {
        Self { now: Mutex::new(start) }
    }

    /// Moves the clock forward.
    pub fn advance(&self, by: Duration) {
        *self.now.lock().unwrap_or_else(|e| e.into_inner()) += by;
    }

    /// Moves the clock backward, as a wall clock stepped by NTP does.
    pub fn rewind(&self, by: Duration) {
        *self.now.lock().unwrap_or_else(|e| e.into_inner()) -= by;
    }
}

impl Clock for TestClock {
    /// The moment the clock stands at.
    fn now(&self) -> OffsetDateTime {
        *self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Advances the clock by `duration` at once, when awaited, then lets other work run: a loop
    /// that only sleeps would otherwise never yield.
    async fn sleep(&self, duration: Duration) {
        self.advance(duration);
        let mut yielded = false;
        std::future::poll_fn(|cx| {
            if std::mem::replace(&mut yielded, true) {
                return Poll::Ready(());
            }
            cx.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
    }
}
