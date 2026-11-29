//! [`Worker::consume_batch`]: a queue consumed in batches, each written once for all of them.

use std::collections::VecDeque;
use std::time::Duration;

use futures_util::future::join_all;
use futures_util::{FutureExt, StreamExt};
use utopia_async::time::Instant;

use super::consume::WAIT;
use super::{Delivery, Failure, Result, Worker, nats};

/// What writing a batch did: `Err` fails every message in it, and `Ok` fails the ones it lists,
/// by the position [`Batch::add`] took them in (Lambda's `batchItemFailures`).
pub type Flushed = std::result::Result<Vec<(usize, Failure)>, Failure>;

/// Messages written together, such as rows that go in one insert.
pub trait Batch {
    /// Takes a message in: converts it, folds it, counts its bytes. An `Err` fails this message
    /// alone, now, and leaves the batch as it was.
    fn add(&mut self, delivery: &Delivery) -> std::result::Result<(), Failure>;

    /// Whether to write the batch now rather than when its linger ends: bytes, or anything else
    /// that should not wait.
    fn full(&self) -> bool {
        false
    }

    /// Writes the batch.
    fn flush(self) -> impl Future<Output = Flushed>;
}

/// When a batch is written. There is no default: say what a queue needs.
#[derive(Debug, Clone, Copy)]
pub struct Batches {
    /// The longest a batch waits after its first message.
    pub linger: Duration,
    /// The most messages in one batch.
    pub size: usize,
}

/// The batch taking messages in.
struct Open<B> {
    batch: B,
    deliveries: Vec<Delivery>,
    deadline: Instant,
}

impl Worker {
    /// Consumes the queue in batches from `new` until `stop` completes.
    ///
    /// Each message goes into the open batch as it arrives. The batch is written once it holds
    /// `size` messages, once it is [`full`](Batch::full), or `linger` after its first message.
    /// One batch is written at a time, and the next one fills meanwhile. Each message is settled
    /// by its own result: an `Err` from `add` fails it at once, an `Err` from `flush` fails the
    /// batch, and `flush` can fail some messages by their position.
    ///
    /// The worker holds at most two batches' worth, so a write that outlasts the next batch
    /// filling stops the worker taking more. Every message is extended from the moment it
    /// arrives until it is settled, so neither the wait nor the write may outlast the queue's ack
    /// wait.
    ///
    /// Once `stop` completes, the worker asks for nothing more, lets the open request end,
    /// writes what it holds and returns. A pull that fails ends consuming the same way.
    ///
    /// PHP has no batch handler: a job is one message.
    pub async fn consume_batch<B: Batch>(
        &self,
        batches: Batches,
        stop: impl Future,
        new: impl Fn() -> B,
    ) -> Result<()> {
        let size = batches.size.max(1);
        let most = 2 * size;
        let threshold = (size / 2).max(1);
        let mut open: Option<Open<B>> = None;
        // Arrived while the open batch was full.
        let mut waiting = VecDeque::new();
        let mut writing = None;
        let mut written = 0;
        // As in `consume`, a request is read until it ends.
        let mut pull = None;
        let mut failed = None;
        let mut beat = utopia_async::time::interval(self.ack_wait / 3);
        beat.tick().await;
        utopia_async::pin!(stop);
        let mut stopping = false;
        loop {
            while !open.as_ref().is_some_and(|open: &Open<B>| open.deliveries.len() >= size || open.batch.full())
                && let Some(mut delivery) = waiting.pop_front()
            {
                let open = open.get_or_insert_with(|| Open {
                    batch: new(),
                    deliveries: Vec::new(),
                    deadline: Instant::now() + batches.linger,
                });
                match open.batch.add(&delivery) {
                    Ok(()) => {
                        delivery.received = std::time::Instant::now();
                        self.metrics.received(delivery.envelope.timestamp, delivery.message.payload.len());
                        open.deliveries.push(delivery);
                    }
                    Err(failure) => {
                        let _ = self.reject(delivery, failure == Failure::Permanent).await;
                    }
                }
            }

            // A stop that has come is seen before another request goes out.
            stopping = stopping || stop.as_mut().now_or_never().is_some();
            let ending = stopping || failed.is_some();
            if writing.is_none()
                && let Some(due) = open.take_if(|open| {
                    ending || open.deliveries.len() >= size || open.batch.full() || Instant::now() >= open.deadline
                })
            {
                // A batch every message of which `add` refused has nothing to write.
                if !due.deliveries.is_empty() {
                    written = due.deliveries.len();
                    writing = Some(Box::pin(self.write(due.batch, due.deliveries)));
                }
                continue;
            }

            let held = waiting.len() + open.as_ref().map_or(0, |open| open.deliveries.len()) + written;
            if pull.is_none() && !ending && most - held >= threshold {
                match self.consumer.batch().max_messages(most - held).expires(WAIT).messages().await {
                    Ok(batch) => pull = Some(batch),
                    Err(error) => failed = Some(nats(error)),
                }
            }
            if pull.is_none() && writing.is_none() && open.is_none() && waiting.is_empty() {
                return failed.map_or(Ok(()), Err);
            }

            let deadline = open.as_ref().map(|open| open.deadline);
            utopia_async::select! {
                _ = &mut stop, if !stopping => stopping = true,
                () = async { writing.as_mut().expect("guarded").await }, if writing.is_some() => {
                    writing = None;
                    written = 0;
                }
                _ = utopia_async::time::sleep_until(deadline.unwrap_or_else(Instant::now)), if writing.is_none() && deadline.is_some() => {}
                _ = beat.tick() => {
                    for delivery in open.iter().flat_map(|open| &open.deliveries).chain(&waiting) {
                        // A missed beat costs a redelivery, never the work in hand.
                        let _ = self.extend(delivery).await;
                    }
                }
                message = async { pull.as_mut().expect("guarded").next().await }, if pull.is_some() => match message {
                    Some(Ok(message)) => match self.accept(message).await {
                        Ok(delivery) => waiting.extend(delivery),
                        Err(error) => failed = Some(error),
                    },
                    Some(Err(error)) => {
                        failed = Some(nats(error));
                        pull = None;
                    }
                    None => pull = None,
                }
            }
        }
    }

    /// Writes one batch, holding its messages throughout, and settles each by its result. A
    /// settlement that fails leaves the message to come back after the ack wait.
    async fn write<B: Batch>(&self, batch: B, deliveries: Vec<Delivery>) {
        let flushed = self.hold(&deliveries.iter().collect::<Vec<_>>(), batch.flush()).await;
        join_all(deliveries.into_iter().enumerate().map(|(index, delivery)| {
            let failure = match &flushed {
                Ok(failed) => failed.iter().find(|(failed, _)| *failed == index).map(|(_, failure)| *failure),
                Err(failure) => Some(*failure),
            };
            async move {
                let _ = match failure {
                    None => self.commit(delivery).await,
                    Some(failure) => self.reject(delivery, failure == Failure::Permanent).await,
                };
            }
        }))
        .await;
    }
}
