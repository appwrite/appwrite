use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use utopia_async::io::{AsyncRead, AsyncWrite, ReadBuf};
use utopia_async::time::{Sleep, sleep_until};

/// Hyper starts its header deadline as soon as a connection waits for its
/// next request, and drops it after each successful parse. This timer keeps
/// one registered wakeup per connection, and tells the wait for a request
/// from the reading of one: an idle connection has `idle`, a request whose
/// first bytes have arrived has `header` from then on.
pub(super) struct HeaderTimer {
    spare: Arc<Mutex<Option<Pin<Box<Sleep>>>>>,
    started: Arc<AtomicBool>,
    header: Duration,
    idle: Duration,
}

impl HeaderTimer {
    /// The timer of one connection, and the mark its transport sets when
    /// bytes arrive.
    pub(super) fn new(header: Duration, idle: Duration) -> (Self, Arc<AtomicBool>) {
        let started = Arc::new(AtomicBool::new(false));
        (Self { spare: Arc::default(), started: started.clone(), header, idle }, started)
    }
}

impl hyper::rt::Timer for HeaderTimer {
    fn sleep(&self, duration: Duration) -> Pin<Box<dyn hyper::rt::Sleep>> {
        Box::pin(utopia_async::sleep(duration))
    }

    fn sleep_until(&self, deadline: Instant) -> Pin<Box<dyn hyper::rt::Sleep>> {
        self.started.store(false, Ordering::Relaxed);
        Box::pin(HeaderDeadline {
            deadline: deadline + self.idle.saturating_sub(self.header),
            header: self.header,
            reading: false,
            started: self.started.clone(),
            spare: self.spare.clone(),
            wakeup: None,
        })
    }
}

struct HeaderDeadline {
    deadline: Instant,
    header: Duration,
    reading: bool,
    started: Arc<AtomicBool>,
    spare: Arc<Mutex<Option<Pin<Box<Sleep>>>>>,
    wakeup: Option<Pin<Box<Sleep>>>,
}

impl hyper::rt::Sleep for HeaderDeadline {}

impl Future for HeaderDeadline {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let Self { deadline, header, reading, started, spare, wakeup } = self.get_mut();
        if !*reading && started.load(Ordering::Relaxed) {
            *reading = true;
            *deadline = Instant::now() + *header;
        }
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

/// A transport that marks the arrival of bytes for its connection's
/// [`HeaderTimer`].
pub(super) struct Marked<T>(pub T, pub Arc<AtomicBool>);

impl<T: AsyncRead + Unpin> AsyncRead for Marked<T> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let before = buf.filled().len();
        let result = Pin::new(&mut this.0).poll_read(cx, buf);
        if buf.filled().len() > before {
            this.1.store(true, Ordering::Relaxed);
        }
        result
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Marked<T> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().0).poll_write(cx, buf)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().0).poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_shutdown(cx)
    }
}
