//! [`Worker::work`]: a queue worked by a handler, one message or a batch of them per call.

use std::time::Duration;

use futures_util::StreamExt;
use futures_util::future::join_all;
use futures_util::stream::FuturesUnordered;

use crate::{Delivery, Result, Worker};

/// How long a receive waits for a message: a stop is noticed at most this long after it comes.
const WAIT: Duration = Duration::from_secs(5);

/// How much of a queue a worker takes on at once.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Handler calls running at once (`Utopia\Queue\Server::job()`'s `coroutines`).
    pub concurrency: usize,
    /// Most messages in one call. 1 is a task queue, one message per call. A call is never kept
    /// waiting for a batch to fill: it takes what has arrived, up to this many.
    pub batch: usize,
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
    /// Works the queue with `handler` until `stop` completes.
    ///
    /// Each call gets up to `limits.batch` messages and returns one result per message, in order:
    /// `Ok` commits it, and a [`Failure`] rejects it. A message the results leave out is retried.
    /// Up to `limits.concurrency` calls run at once, and the worker holds no more messages than
    /// they take. Every message is extended while its call runs, so a call may take longer than
    /// the queue's ack wait.
    ///
    /// Once `stop` completes, the worker receives nothing more, lets the calls running finish,
    /// settles their messages and returns. A receive that fails ends the work the same way,
    /// returning the error once the running calls are settled.
    ///
    /// PHP: `Utopia\Queue\Server::job($queue, coroutines: $limits->concurrency)`, where a call
    /// is one message.
    pub async fn work<R>(
        &self,
        limits: Limits,
        stop: impl Future,
        handler: impl AsyncFn(&[Delivery]) -> R,
    ) -> Result<()>
    where
        R: IntoIterator<Item = std::result::Result<(), Failure>>,
    {
        let (concurrency, batch) = (limits.concurrency.max(1), limits.batch.max(1));
        let mut running = FuturesUnordered::new();
        // A receive is never dropped part way, which would leave the messages it pulled to come
        // back only after the ack wait: it runs on until it returns, stop or no stop.
        let mut receiving = None;
        let mut failed = None;
        tokio::pin!(stop);
        let mut stopping = false;
        loop {
            if receiving.is_none() && !stopping && failed.is_none() && running.len() < concurrency {
                receiving = Some(Box::pin(self.receive((concurrency - running.len()) * batch, WAIT)));
            }
            if receiving.is_none() && running.is_empty() {
                return failed.map_or(Ok(()), Err);
            }
            tokio::select! {
                _ = &mut stop, if !stopping => stopping = true,
                Some(()) = running.next() => {}
                received = async { receiving.as_mut().expect("guarded").await }, if receiving.is_some() => {
                    receiving = None;
                    match received {
                        Ok(mut deliveries) => {
                            while !deliveries.is_empty() {
                                let rest = deliveries.split_off(batch.min(deliveries.len()));
                                running.push(self.call(&handler, deliveries));
                                deliveries = rest;
                            }
                        }
                        Err(error) => failed = Some(error),
                    }
                }
            }
        }
    }

    /// One call of the handler, holding its messages while it runs, then settling each.
    async fn call<R>(&self, handler: &impl AsyncFn(&[Delivery]) -> R, deliveries: Vec<Delivery>)
    where
        R: IntoIterator<Item = std::result::Result<(), Failure>>,
    {
        let held: Vec<&Delivery> = deliveries.iter().collect();
        let results: Vec<_> = self.hold(&held, async { handler(&deliveries).await.into_iter().collect() }).await;
        let mut results = results.into_iter();
        // Settled together, so a batch is not one confirmed round trip after another. A
        // settlement that fails leaves its message to come back after the ack wait.
        join_all(deliveries.into_iter().map(|delivery| {
            let result = results.next().unwrap_or(Err(Failure::Retry));
            async move {
                match result {
                    Ok(()) => self.commit(delivery).await,
                    Err(failure) => self.reject(delivery, failure == Failure::Permanent).await,
                }
            }
        }))
        .await;
    }
}
