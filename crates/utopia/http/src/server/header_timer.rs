use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use utopia_async::time::{Sleep, sleep_until};

/// Hyper drops the header deadline after each successful parse. Keep one
/// registered wakeup per connection for the next read on the same socket.
#[derive(Default)]
pub(super) struct HeaderTimer {
    spare: Arc<Mutex<Option<Pin<Box<Sleep>>>>>,
}

impl hyper::rt::Timer for HeaderTimer {
    fn sleep(&self, duration: Duration) -> Pin<Box<dyn hyper::rt::Sleep>> {
        Box::pin(utopia_async::sleep(duration))
    }

    fn sleep_until(&self, deadline: Instant) -> Pin<Box<dyn hyper::rt::Sleep>> {
        Box::pin(HeaderDeadline { deadline, spare: self.spare.clone(), wakeup: None })
    }
}

struct HeaderDeadline {
    deadline: Instant,
    spare: Arc<Mutex<Option<Pin<Box<Sleep>>>>>,
    wakeup: Option<Pin<Box<Sleep>>>,
}

impl hyper::rt::Sleep for HeaderDeadline {}

impl Future for HeaderDeadline {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let Self { deadline, spare, wakeup } = self.get_mut();
        let timer = wakeup
            .get_or_insert_with(|| spare.lock().unwrap().take().unwrap_or_else(|| Box::pin(sleep_until(*deadline))));
        // An earlier wakeup is fine, but only the current deadline can
        // time out this read. Move a later wakeup forward immediately.
        if timer.deadline() < *deadline && timer.as_mut().poll(cx).is_pending() {
            return Poll::Pending;
        }
        if timer.deadline() != *deadline {
            timer.as_mut().reset(*deadline);
        }
        timer.as_mut().poll(cx)
    }
}

impl Drop for HeaderDeadline {
    fn drop(&mut self) {
        if let Some(timer) = self.wakeup.take() {
            *self.spare.lock().unwrap() = Some(timer);
        }
    }
}
