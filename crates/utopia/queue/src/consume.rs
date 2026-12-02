//! [`Worker::consume`]: a queue consumed by a handler, one message per call.

use std::time::{Duration, Instant};

use futures_util::stream::FuturesUnordered;
use futures_util::{FutureExt, StreamExt};
use tokio::sync::Semaphore;

use crate::{Delivery, Error, RETRY_WAIT, Result, Worker};

/// How long a pull stays open, delivering messages as they arrive (on NATS a pull request held
/// on the server, on Redis a blocking pop): a stop is noticed at most this long after it comes.
pub(crate) const WAIT: Duration = Duration::from_secs(5);

/// How much of a queue a worker takes on. There is no default: say what a queue needs.
#[derive(Debug, Clone, Copy)]
pub struct Consume {
    /// Handler calls running at once (`Utopia\Queue\Server::job()`'s `coroutines`).
    pub concurrency: usize,
    /// Messages held ahead of the running calls, so one that ends finds the next waiting rather
    /// than asking the server for it (`Server::job()`'s `prefetch`). It saves a round trip per
    /// call, so it pays only when a call is about as quick as one: about `concurrency` for quick
    /// handlers, 0 for slow ones. Held messages count against the consumer's maxAckPending, which every worker on the queue shares, and
    /// a stop runs them before it returns.
    pub prefetch: usize,
}

/// Why a handler failed a message, and so what becomes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// It comes back on the queue's backoff, and is dead-lettered after its last attempt
    /// (PHP: any exception from the job).
    Retry,
    /// It is dead-lettered now: no retry can fix it (PHP: `Utopia\Queue\PermanentFailure`).
    Permanent,
}

impl Worker {
    /// Consumes the queue with `handler` until `stop` completes, reporting each broker pull error
    /// to `on_error` and retrying after a short backoff (exiting immediately if `stop` arrives
    /// during the backoff or while draining a failed run).
    ///
    /// Wraps [`consume`](Worker::consume) for long-lived worker processes; use `consume` directly
    /// when a pull error should return to the caller.
    pub async fn run(
        &self,
        consume: Consume,
        stop: impl Future,
        on_error: impl FnMut(Error),
        handler: impl AsyncFn(&Delivery) -> std::result::Result<(), Failure>,
    ) {
        crate::retry_until(stop, RETRY_WAIT, on_error, async |stop| self.consume(consume, stop, &handler).await).await;
    }

    /// Consumes the queue with `handler` until `stop` completes.
    ///
    /// Each call gets one message: `Ok` commits it, and a [`Failure`] rejects it. Up to
    /// `concurrency` calls run at once, and up to `prefetch` more messages wait for one to end.
    /// Every message is extended from the moment it arrives until it is settled, so neither a
    /// wait nor a call may outlast the queue's ack wait. To write messages together, see
    /// [`consume_batch`](Worker::consume_batch).
    ///
    /// Messages come from one pull request at a time, held open on the server for the room the
    /// worker has and handed over as they arrive, as NATS's Go `Consume` pulls. A new one is
    /// asked for once half the prefetch is free, or a slot is when there is none.
    ///
    /// Once `stop` completes, the worker asks for nothing more, lets the open request end,
    /// runs and settles every message it holds, and returns. A pull that fails ends consuming
    /// the same way, returning the error once the held messages are settled.
    pub async fn consume(
        &self,
        consume: Consume,
        stop: impl Future,
        handler: impl AsyncFn(&Delivery) -> std::result::Result<(), Failure>,
    ) -> Result<()> {
        let concurrency = consume.concurrency.max(1);
        // `Server::job()`'s maxInFlight: running, waiting and settling together.
        let most = concurrency + consume.prefetch;
        // As Go's PullThresholdMessages: half the buffer.
        let threshold = (consume.prefetch / 2).max(1);
        let slots = Semaphore::new(concurrency);
        let mut held = FuturesUnordered::new();
        // A request is never dropped part way, which would leave the messages the server sent it
        // to come back only after the ack wait: it is read until it ends, stop or no stop.
        let mut pull = None;
        let mut failed = None;
        tokio::pin!(stop);
        let mut stopping = false;
        loop {
            // A stop that has come is seen before another request goes out.
            stopping = stopping || stop.as_mut().now_or_never().is_some();
            let room = most - held.len();
            if pull.is_none() && !stopping && failed.is_none() && room >= threshold {
                match self.pull(room).await {
                    Ok(batch) => pull = Some(batch),
                    Err(error) => failed = Some(error),
                }
            }
            if pull.is_none() && held.is_empty() {
                return failed.map_or(Ok(()), Err);
            }
            tokio::select! {
                _ = &mut stop, if !stopping => stopping = true,
                Some(()) = held.next() => {}
                delivery = async { pull.as_mut().expect("guarded").next().await }, if pull.is_some() => match delivery {
                    Some(Ok(delivery)) => held.push(self.call(&slots, &handler, delivery)),
                    Some(Err(error)) => {
                        failed = Some(error);
                        pull = None;
                    }
                    None => pull = None,
                }
            }
        }
    }

    /// One message: waits for a slot, runs the handler and settles the message, holding it
    /// throughout. A settlement that fails leaves the message to come back after the ack wait.
    async fn call(
        &self,
        slots: &Semaphore,
        handler: &impl AsyncFn(&Delivery) -> std::result::Result<(), Failure>,
        mut delivery: Delivery,
    ) {
        let slot = self.hold(&[&delivery], slots.acquire()).await.expect("the slots are never closed");
        // The work starts when the handler does, as PHP's starts when its job callback runs.
        delivery.received = Instant::now();
        self.metrics.received(delivery.envelope.timestamp, delivery.size);
        let result = self.hold(&[&delivery], handler(&delivery)).await;
        drop(slot);
        let _ = match result {
            Ok(()) => self.commit(delivery).await,
            Err(failure) => self.reject(delivery, failure == Failure::Permanent).await,
        };
    }
}
