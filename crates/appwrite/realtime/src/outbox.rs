//! The frames a connection has still to write.
//!
//! Whoever has a frame for a client puts it here and goes on: nobody waits for a client. The
//! connection writes them in order. A client that does not read lets them pile up to the bound
//! and is then closed.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

/// The most bytes of unwritten frames one connection may hold (Swoole's `socket_buffer_size`
/// in `app/realtime.php`).
const BOUND: usize = 8 * 1024 * 1024;
/// The most unwritten frames one connection may hold. Receivers of an event share its payload,
/// so many small frames cost a connection more than their bytes say.
const MOST: usize = 4096;

/// Which bound a connection's unwritten frames passed.
#[derive(Clone, Copy)]
pub(crate) enum Overflow {
    Bytes,
    Frames,
}

impl Overflow {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Bytes => "bytes",
            Self::Frames => "frames",
        }
    }
}

/// One text frame: what only this connection gets, then what every receiver of an event shares.
#[derive(Clone)]
pub(crate) struct Frame {
    readers: Option<Arc<Vec<String>>>,
    head: String,
    tail: Option<Arc<str>>,
}

impl Frame {
    pub(crate) fn whole(text: String) -> Self {
        Self { head: text, tail: None, readers: None }
    }

    pub(crate) fn shared(head: String, tail: Arc<str>, readers: Arc<Vec<String>>) -> Self {
        Self { head, tail: Some(tail), readers: Some(readers) }
    }

    pub(crate) fn readable(&self, roles: &[String]) -> bool {
        self.readers.as_ref().is_none_or(|readers| readers.iter().any(|r| r == "any" || roles.contains(r)))
    }

    fn size(&self) -> usize {
        self.head.len()
            + self.tail.as_ref().map_or(0, |tail| tail.len())
            + self.readers.as_ref().map_or(0, |roles| roles.iter().map(String::len).sum::<usize>())
    }

    pub(crate) fn text(self) -> String {
        match self.tail {
            Some(tail) => self.head + &tail,
            None => self.head,
        }
    }
}

#[derive(Default)]
struct Waiting {
    frames: VecDeque<Frame>,
    bytes: usize,
    overflowed: Option<Overflow>,
}

#[derive(Default)]
pub(crate) struct Outbox {
    waiting: Mutex<Waiting>,
    added: Notify,
}

impl Outbox {
    /// Pending events and account responses belong to the previous identity.
    /// Keep an overflow terminal even when the owner changes.
    pub(crate) fn discard_pending(&self) {
        let mut waiting = self.lock();
        waiting.frames.clear();
        waiting.bytes = 0;
    }

    /// Adds a frame. One that does not fit beside the waiting ones, by their bytes or their
    /// number, marks the outbox as overflowed, for good; any frame fits into an empty outbox.
    /// False when the frame was not added.
    pub(crate) fn push(&self, frame: Frame) -> bool {
        let mut waiting = self.lock();
        if waiting.overflowed.is_some() {
            return false;
        }
        let size = frame.size();
        let passed = match waiting.frames.len() {
            0 => None,
            MOST.. => Some(Overflow::Frames),
            _ => (waiting.bytes + size > BOUND).then_some(Overflow::Bytes),
        };
        if passed.is_some() {
            waiting.overflowed = passed;
            waiting.frames.clear();
            waiting.bytes = 0;
        } else {
            waiting.bytes += size;
            waiting.frames.push_back(frame);
        }
        drop(waiting);
        self.added.notify_one();
        passed.is_none()
    }

    /// The next frame to write, once there is one and the connection is `free` to take it.
    /// An error when the outbox overflowed, which a connection that is still writing hears too.
    pub(crate) async fn next(&self, free: bool) -> Result<Frame, Overflow> {
        loop {
            {
                let mut waiting = self.lock();
                if let Some(overflow) = waiting.overflowed {
                    return Err(overflow);
                }
                if free && let Some(frame) = waiting.frames.pop_front() {
                    waiting.bytes -= frame.size();
                    return Ok(frame);
                }
            }
            self.added.notified().await;
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
