//! [`batched`]: messages collected into batches, each written once for all of them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use futures_util::FutureExt;
use futures_util::future::Shared;
use tokio::sync::{Notify, oneshot};

use crate::{Delivery, Failure};

/// What writing a batch did: `Err` fails every message in it, and `Ok` fails the ones it lists,
/// by the position [`Batch::add`] took them in (Lambda's `batchItemFailures`).
pub type Flushed = Result<Vec<(usize, Failure)>, Failure>;

/// Messages written together, such as rows that go in one insert.
pub trait Batch {
    /// Takes a message in: converts it, folds it, counts its bytes. An `Err` fails this message
    /// alone, now, and leaves the batch as it was.
    fn add(&mut self, delivery: &Delivery) -> Result<(), Failure>;

    /// Whether to write the batch now rather than when its linger ends: rows, bytes, or
    /// anything else that should not wait.
    fn full(&self) -> bool {
        false
    }

    /// Writes the batch.
    fn flush(self) -> impl Future<Output = Flushed>;
}

/// A [`Worker::consume`](crate::Worker::consume) handler that collects messages into batches from
/// `new`, each written at most `linger` after its first message, or once it is
/// [`full`](Batch::full).
///
/// Each message's call waits for its batch to be written, so the message is held while it
/// waits, and is settled by its own result. A batch holds at most `concurrency` messages, the
/// calls `consume` runs at once, and while one is written the next one fills.
///
/// PHP has no batch handler: a job is one message.
pub fn batched<B: Batch>(linger: Duration, new: impl Fn() -> B) -> impl AsyncFn(&Delivery) -> Result<(), Failure> {
    let open: RefCell<Option<Rc<Slot<B>>>> = RefCell::new(None);
    async move |delivery: &Delivery| {
        let slot = open.borrow_mut().get_or_insert_with(|| Rc::new(Slot::new(new()))).clone();
        let index = slot.added.get();
        slot.batch.borrow_mut().as_mut().expect("an open batch").add(delivery)?;
        slot.added.set(index + 1);
        if slot.batch.borrow().as_ref().expect("an open batch").full() {
            slot.close(&open);
        }

        // The batch's first message writes it, and the rest wait for what it wrote.
        let flushed = if index == 0 {
            tokio::select! {
                _ = tokio::time::sleep(linger) => {}
                _ = slot.closing.notified() => {}
            }
            slot.close(&open);
            let batch = slot.batch.borrow_mut().take().expect("written once");
            let flushed = batch.flush().await;
            let _ = slot.written.take().expect("written once").send(flushed.clone());
            flushed
        } else {
            slot.done.clone().await.unwrap_or(Err(Failure::Retry))
        };

        match flushed {
            Ok(failed) => {
                failed.iter().find(|(failed, _)| *failed == index).map_or(Ok(()), |(_, failure)| Err(*failure))
            }
            Err(failure) => Err(failure),
        }
    }
}

/// One batch, from its first message until it is written.
struct Slot<B> {
    batch: RefCell<Option<B>>,
    added: Cell<usize>,
    /// Wakes the first message's call to write the batch before its linger ends.
    closing: Notify,
    written: Cell<Option<oneshot::Sender<Flushed>>>,
    done: Shared<oneshot::Receiver<Flushed>>,
}

impl<B> Slot<B> {
    fn new(batch: B) -> Self {
        let (written, done) = oneshot::channel();
        Self {
            batch: RefCell::new(Some(batch)),
            added: Cell::new(0),
            closing: Notify::new(),
            written: Cell::new(Some(written)),
            done: done.shared(),
        }
    }

    /// Takes no more messages: the next one opens a new batch.
    fn close(self: &Rc<Self>, open: &RefCell<Option<Rc<Self>>>) {
        let mut open = open.borrow_mut();
        if open.as_ref().is_some_and(|slot| Rc::ptr_eq(slot, self)) {
            *open = None;
        }
        self.closing.notify_one();
    }
}
