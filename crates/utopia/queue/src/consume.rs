//! [`Worker::consume`]: a queue consumed by a handler, one message per call.

use std::time::Duration;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;

use crate::{Delivery, Result, Worker};

/// How long a receive waits for a message: a stop is noticed at most this long after it comes.
const WAIT: Duration = Duration::from_secs(5);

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
    /// Each call gets one message: `Ok` commits it, and a [`Failure`] rejects it. Up to
    /// `concurrency` calls run at once, and the worker holds no more messages than they take.
    /// A message is extended while its call runs, so a call may take longer than the queue's
    /// ack wait. [`batched`](crate::batched) turns a [`Batch`](crate::Batch) into a handler.
    ///
    /// Once `stop` completes, the worker receives nothing more, lets the calls running finish,
    /// settles their messages and returns. A receive that fails ends consuming the same way,
    /// returning the error once the running calls are settled.
    ///
    /// PHP: `Utopia\Queue\Server::job($queue, coroutines: $concurrency)`.
    pub async fn consume(
        &self,
        concurrency: usize,
        stop: impl Future,
        handler: impl AsyncFn(&Delivery) -> std::result::Result<(), Failure>,
    ) -> Result<()> {
        let concurrency = concurrency.max(1);
        let mut running = FuturesUnordered::new();
        // A receive is never dropped part way, which would leave the messages it pulled to come
        // back only after the ack wait: it runs on until it returns, stop or no stop.
        let mut receiving = None;
        let mut failed = None;
        tokio::pin!(stop);
        let mut stopping = false;
        loop {
            if receiving.is_none() && !stopping && failed.is_none() && running.len() < concurrency {
                receiving = Some(Box::pin(self.receive(concurrency - running.len(), WAIT)));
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
                        Ok(deliveries) => running.extend(deliveries.into_iter().map(|delivery| self.call(&handler, delivery))),
                        Err(error) => failed = Some(error),
                    }
                }
            }
        }
    }

    /// One call of the handler, holding its message while it runs, then settling it. A
    /// settlement that fails leaves the message to come back after the ack wait.
    async fn call(&self, handler: &impl AsyncFn(&Delivery) -> std::result::Result<(), Failure>, delivery: Delivery) {
        let result = self.hold(&[&delivery], handler(&delivery)).await;
        let _ = match result {
            Ok(()) => self.commit(delivery).await,
            Err(failure) => self.reject(delivery, failure == Failure::Permanent).await,
        };
    }
}
