//! Time sources for the scheduler: the wall clock, and a test clock that
//! stands still until advanced.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use php_std::datetime::DateTime;

use crate::moment;

/// The time source and sleeper of a [`Scheduler`](crate::Scheduler).
///
/// Isolating the clock is what makes timing defects testable: a scheduler
/// driven by a [`TestClock`] can reproduce a tick phase sitting milliseconds
/// before a minute boundary, the kind of state a wall clock only reaches in
/// production.
///
/// PHP: `Utopia\Schedule\Clock`.
pub trait Clock: Send + Sync {
    /// The current moment.
    ///
    /// PHP: `now()`.
    fn now(&self) -> DateTime;

    /// Waits `duration`.
    ///
    /// PHP: `sleep()`.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send;
}

impl<T: Clock + ?Sized> Clock for Arc<T> {
    /// The shared clock's moment.
    fn now(&self) -> DateTime {
        (**self).now()
    }

    /// Sleeps on the shared clock.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        (**self).sleep(duration)
    }
}

/// The wall clock, in UTC. Sleeping yields to the runtime.
///
/// PHP: `Utopia\Schedule\Clock\System` (with Appwrite's default timezone,
/// UTC).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    /// Now, in UTC.
    fn now(&self) -> DateTime {
        moment::now()
    }

    /// Sleeps `duration` on the runtime's timer.
    async fn sleep(&self, duration: Duration) {
        if !duration.is_zero() {
            utopia_async::sleep(duration).await;
        }
    }
}

/// A deterministic clock for tests: time stands still until advanced, and
/// sleeping advances it instead of blocking. Sub-second phases (a tick
/// starting 59 milliseconds before a minute boundary, a 60 second sleep that
/// resumes 1.5 milliseconds late) become exact, repeatable fixtures.
///
/// Share it with the scheduler through an `Arc` to advance it from the
/// test.
///
/// ```
/// use std::time::Duration;
///
/// use php_std::datetime::{DateTime, Timestamp, TzInfo};
/// use utopia_schedule::{Clock, TestClock};
///
/// let start = DateTime::parse(b"2026-08-17 15:59:59.941", None, &TzInfo::utc(), Timestamp { sec: 0, usec: 0 }).unwrap();
/// let clock = TestClock::new(&start);
///
/// clock.advance(Duration::from_millis(59));
/// assert_eq!(clock.now().format(b"H:i:s.u"), b"16:00:00.000000");
/// ```
///
/// ```php
/// use Utopia\Schedule\Clock\Test;
///
/// $clock = new Test(new DateTimeImmutable('2026-08-17 15:59:59.941'));
///
/// $clock->advance(0.059);
/// echo $clock->now()->format('H:i:s.u'), "\n"; // 16:00:00.000000
/// ```
///
/// PHP: `Utopia\Schedule\Clock\Test`.
#[derive(Debug)]
pub struct TestClock {
    timestamp: Mutex<f64>,
}

impl TestClock {
    /// A clock standing at `start`.
    ///
    /// PHP: `new Test($start)`.
    pub fn new(start: &DateTime) -> Self {
        Self { timestamp: Mutex::new(moment::seconds(start)) }
    }

    /// Moves the clock forward.
    ///
    /// PHP: `advance()`.
    pub fn advance(&self, by: Duration) {
        *self.timestamp.lock().unwrap_or_else(|e| e.into_inner()) += by.as_secs_f64();
    }

    /// Moves the clock backward, as a wall clock stepped by NTP does.
    ///
    /// PHP: `advance()` with a negative number of seconds.
    pub fn rewind(&self, by: Duration) {
        *self.timestamp.lock().unwrap_or_else(|e| e.into_inner()) -= by.as_secs_f64();
    }

    fn seconds(&self) -> f64 {
        *self.timestamp.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Clock for TestClock {
    /// The moment the clock stands at, in UTC (`+00:00`).
    ///
    /// # Panics
    ///
    /// When the clock was advanced beyond any date (PHP throws a
    /// `\RuntimeException`).
    fn now(&self) -> DateTime {
        moment::from_seconds(self.seconds())
            .unwrap_or_else(|| panic!("The test clock holds an unrepresentable timestamp"))
    }

    /// Advances the clock by `duration` at once.
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.advance(duration);
        std::future::ready(())
    }
}
