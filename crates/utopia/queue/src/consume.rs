//! [`Worker::consume`]: a queue consumed by a handler, one message per call.

use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use futures_util::stream::FuturesUnordered;
use futures_util::{FutureExt, StreamExt};
use tokio::time::{Instant, MissedTickBehavior};

use crate::adaptive::{Concurrency, Controller, HINT_INTERVAL, LAG_TICK, MEMORY_TICK, Prefetch, cgroup_memory_ratio};
use crate::{Delivery, Error, Pull, RETRY_WAIT, Result, Worker};

/// How long a pull stays open, delivering messages as they arrive (on NATS a pull request held
/// on the server, on Redis a blocking pop): a stop is noticed at most this long after it comes.
pub(crate) const WAIT: Duration = Duration::from_secs(5);

/// How much of a queue a worker takes on. There is no default: say what a queue needs.
#[derive(Debug, Clone, Copy)]
pub struct Consume {
    /// Handler calls running at once (`Utopia\Queue\Server::job()`'s `coroutines`), either a
    /// fixed ceiling or an adaptive range.
    pub concurrency: Concurrency,
    /// Messages held ahead of the running calls, so one that ends finds the next waiting rather
    /// than asking the server for it (`Server::job()`'s `prefetch`). With [`Prefetch::Adaptive`],
    /// the buffer scales automatically from active concurrency, handler duration, and observed
    /// broker fetch RTT, dropping to 0 on slow handlers or quiet queues. Held messages count
    /// against the consumer's maxAckPending, which every worker on the queue shares, and a stop
    /// runs them before it returns.
    pub prefetch: Prefetch,
    /// Whether an adaptive worker reads and refreshes ephemeral warm-start hints via the broker
    /// (JetStream KV bucket `utopia_queue_adaptive_r{replicas}` or Redis key
    /// `utopia-queue.adaptive.<queue>`). Ignored when `concurrency` is [`Concurrency::Fixed`].
    pub broker_hints: bool,
    /// Whether to return once the queue has nothing left to hand over, rather than wait for more,
    /// as `Utopia\Queue\Adapter\KubernetesJob` does: for a process started when there is work and
    /// expected to exit, such as a Kubernetes Job.
    pub until_empty: bool,
}

impl Consume {
    /// Fixed concurrency ceiling with a fixed prefetch buffer.
    pub const fn fixed(concurrency: usize, prefetch: usize) -> Self {
        Self {
            concurrency: Concurrency::Fixed(concurrency),
            prefetch: Prefetch::Fixed(prefetch),
            broker_hints: false,
            until_empty: false,
        }
    }

    /// Adaptive concurrency in `[min, max]` with adaptive prefetching and broker warm-start hints.
    ///
    /// Best for queues hitting shared downstream bottlenecks (databases, caches, internal APIs).
    pub const fn adaptive(min: usize, max: usize) -> Self {
        Self {
            concurrency: Concurrency::Adaptive { min, max },
            prefetch: Prefetch::Adaptive,
            broker_hints: true,
            until_empty: false,
        }
    }

    /// Resource-bounded adaptive concurrency in `[min, max]` (scales on Tokio CPU lag, Linux
    /// cgroup memory pressure, and `Failure::Retry` without latency-gradient backoff) with
    /// adaptive prefetching and broker warm-start hints.
    ///
    /// Best for fan-out or heterogeneous queues (e.g. multi-tenant webhooks, bimodal cache-hit/miss
    /// jobs, or variable-size deletes).
    pub const fn resource_bounded(min: usize, max: usize) -> Self {
        Self {
            concurrency: Concurrency::ResourceBounded { min, max },
            prefetch: Prefetch::Adaptive,
            broker_hints: true,
            until_empty: false,
        }
    }

    /// Override the prefetch policy (e.g. `Consume::fixed(16, 0).with_prefetch(Prefetch::Adaptive)`
    /// or `Consume::adaptive(1, 64).with_prefetch(Prefetch::Fixed(0))`).
    pub const fn with_prefetch(mut self, prefetch: Prefetch) -> Self {
        self.prefetch = prefetch;
        self
    }

    /// Enable or disable broker warm-start hints for adaptive concurrency.
    pub const fn with_broker_hints(mut self, enabled: bool) -> Self {
        self.broker_hints = enabled;
        self
    }

    /// Return once a pull ends without a message, and the running calls with it.
    pub const fn until_empty(mut self) -> Self {
        self.until_empty = true;
        self
    }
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

/// Dynamically resizable, strict-FIFO, cancellation-safe concurrency gate with O(1) targeted
/// wakeups.
///
/// Uses an uncontended `std::sync::Mutex` (never held across an `.await` or `Waker::wake`) so
/// [`Worker::consume`] remains `Send` for callers that spawn it on multi-threaded Tokio runtimes.
/// Releasing a [`GatePermit`] frees the slot immediately before broker settlement
/// (`commit`/`reject`), matching baseline semaphore behavior.
struct Waiter {
    id: u64,
    waker: Option<Waker>,
    granted: bool,
}

struct GateInner {
    running: usize,
    limit: usize,
    epoch: u64,
    next_id: u64,
    waiters: VecDeque<Waiter>,
}

impl GateInner {
    fn grant_one(&mut self) -> Option<Waker> {
        if self.running >= self.limit {
            return None;
        }
        let waiter = self.waiters.iter_mut().find(|w| !w.granted)?;
        waiter.granted = true;
        self.running += 1;
        waiter.waker.take()
    }

    fn grant_all(&mut self) -> Vec<Waker> {
        let mut wakers = Vec::new();
        for waiter in &mut self.waiters {
            if self.running >= self.limit {
                break;
            }
            if !waiter.granted {
                waiter.granted = true;
                self.running += 1;
                if let Some(waker) = waiter.waker.take() {
                    wakers.push(waker);
                }
            }
        }
        wakers
    }
}

struct Gate {
    inner: Mutex<GateInner>,
}

struct GatePermit<'a> {
    gate: &'a Gate,
}

struct Acquire<'a> {
    gate: &'a Gate,
    id: Option<u64>,
    completed: bool,
}

impl Gate {
    fn new(limit: usize, epoch: u64) -> Self {
        Self {
            inner: Mutex::new(GateInner {
                running: 0,
                limit: limit.max(1),
                epoch,
                next_id: 0,
                waiters: VecDeque::new(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, GateInner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn running(&self) -> usize {
        self.lock().running
    }

    fn epoch(&self) -> u64 {
        self.lock().epoch
    }

    fn set_limit(&self, new_limit: usize, epoch: u64) {
        let wakers = {
            let mut inner = self.lock();
            inner.limit = new_limit.max(1);
            inner.epoch = epoch;
            inner.grant_all()
        };
        for waker in wakers {
            waker.wake();
        }
    }

    fn acquire(&self) -> Acquire<'_> {
        Acquire { gate: self, id: None, completed: false }
    }
}

impl<'a> Future for Acquire<'a> {
    type Output = GatePermit<'a>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut inner = self.gate.lock();
        if let Some(id) = self.id {
            if let Some(pos) = inner.waiters.iter().position(|w| w.id == id) {
                if inner.waiters[pos].granted {
                    inner.waiters.remove(pos);
                    self.completed = true;
                    return Poll::Ready(GatePermit { gate: self.gate });
                }
                inner.waiters[pos].waker = Some(cx.waker().clone());
                return Poll::Pending;
            }
            unreachable!("registered waiter disappeared before poll completion");
        }

        // Fast path: no waiters ahead and a slot is free right now.
        if inner.waiters.is_empty() && inner.running < inner.limit {
            inner.running += 1;
            self.completed = true;
            return Poll::Ready(GatePermit { gate: self.gate });
        }

        let id = inner.next_id;
        inner.next_id = id.wrapping_add(1);
        inner.waiters.push_back(Waiter { id, waker: Some(cx.waker().clone()), granted: false });
        self.id = Some(id);
        Poll::Pending
    }
}

impl Drop for Acquire<'_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        let Some(id) = self.id else {
            return;
        };
        let waker = {
            let mut inner = self.gate.lock();
            if let Some(pos) = inner.waiters.iter().position(|w| w.id == id)
                && let Some(waiter) = inner.waiters.remove(pos)
                && waiter.granted
            {
                // A slot had already been granted to this waiter before it was dropped: hand it
                // off to the next queued waiter so concurrency never leaks or deadlocks.
                inner.running -= 1;
                inner.grant_one()
            } else {
                None
            }
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl Drop for GatePermit<'_> {
    fn drop(&mut self) {
        let waker = {
            let mut inner = self.gate.lock();
            inner.running -= 1;
            inner.grant_one()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

/// An open broker pull request together with its delivery counters and round-trip timing.
struct OpenPull<'a> {
    stream: Pull<'a>,
    requested: usize,
    received: usize,
    started: Instant,
    first_delivery: Option<Duration>,
    was_saturated: bool,
}

/// Pull lifecycle driven concurrently inside `tokio::select!` so opening a broker pull never
/// blocks running handlers. `started` is captured when the pull future is first polled so
/// completion bursts do not inflate `first_delivery` RTT.
enum PullState<'a> {
    Idle,
    Opening { fut: Pin<Box<dyn Future<Output = (Instant, Result<Pull<'a>>)> + Send + 'a>>, requested: usize },
    Open(OpenPull<'a>),
}

#[expect(
    clippy::large_enum_variant,
    reason = "transient stack value per pull event; boxing Delivery would allocate once per message"
)]
enum PullEvent<'a> {
    Opened(Instant, Result<Pull<'a>>),
    Item(Option<Result<Option<Delivery>>>),
}

impl<'a> PullState<'a> {
    fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    async fn step(&mut self) -> PullEvent<'a> {
        match self {
            Self::Opening { fut, .. } => {
                let (started, opened) = fut.await;
                PullEvent::Opened(started, opened)
            }
            Self::Open(open) => PullEvent::Item(open.stream.next().await),
            Self::Idle => unreachable!("guarded"),
        }
    }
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
    /// Each call gets one message: `Ok` commits it, and a [`Failure`] rejects it. Up to the
    /// active concurrency limit runs at once, and up to the active prefetch limit waits for one to
    /// end. With [`Concurrency::Adaptive`], concurrency adjusts between `min` and `max` from
    /// handler latency, [`Failure::Retry`] outcomes, and local Tokio scheduling lag. With
    /// [`Prefetch::Adaptive`], prefetch scales automatically from handler duration and broker RTT.
    /// Every message is extended from the moment it arrives until it is settled, so neither a
    /// wait nor a call may outlast the queue's ack wait. To write messages together, see
    /// [`consume_batch`](Worker::consume_batch).
    ///
    /// Messages come from one pull request at a time, held open on the server for the room the
    /// worker has and handed over as they arrive, as NATS's Go `Consume` pulls. A new one is
    /// asked for once half the prefetch is free, or a slot is when there is none.
    ///
    /// Once `stop` completes, or a request ends without a message on a queue consumed
    /// [`until_empty`](Consume::until_empty), the worker asks for nothing more, lets the open request end,
    /// runs and settles every message it holds, and returns. A pull that fails ends consuming
    /// the same way, returning the error once the held messages are settled.
    pub async fn consume(
        &self,
        consume: Consume,
        stop: impl Future,
        handler: impl AsyncFn(&Delivery) -> std::result::Result<(), Failure>,
    ) -> Result<()> {
        let mut controller = Controller::new(consume.concurrency, consume.prefetch);
        let adaptive = controller.is_adaptive_concurrency();
        let use_hints = adaptive && consume.broker_hints;

        tokio::pin!(stop);
        let mut stopping = stop.as_mut().now_or_never().is_some();
        if use_hints && !stopping {
            tokio::select! {
                _ = &mut stop => stopping = true,
                hint = self.load_hint() => {
                    if let Some(hint) = hint {
                        controller.apply_hint(hint);
                    }
                }
            }
        }

        let gate = Gate::new(controller.limit(), controller.probe_epoch());
        let mut last_recorded = (controller.limit(), controller.prefetch());
        self.metrics.limits(last_recorded.0, last_recorded.1);
        let max_pull_room = self.max_pull_room();

        let mut held = FuturesUnordered::new();
        // A request is never dropped part way, which would leave the messages the server sent it
        // to come back only after the ack wait: it is read until it ends, stop or no stop.
        let mut pull = PullState::Idle;
        let mut failed = None;

        // Single resettable sleep for local Tokio scheduling lag: deadline and expected wakeup are
        // identical by construction (no interval phase drift) and nothing awaits outside `select!`.
        let mut lag_sleep = Box::pin(tokio::time::sleep(LAG_TICK));
        let mut lag_deadline: Option<Instant> = None;

        let mut hint_interval = tokio::time::interval(HINT_INTERVAL);
        hint_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        hint_interval.tick().await;
        let mut saving_hint: Option<Pin<Box<dyn Future<Output = ()> + Send + '_>>> = None;

        let check_memory = adaptive && cfg!(all(target_os = "linux", not(test)));
        let mut memory_interval = tokio::time::interval(MEMORY_TICK);
        memory_interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        memory_interval.tick().await;

        loop {
            let limit = controller.limit();
            let prefetch = controller.prefetch();
            gate.set_limit(limit, controller.probe_epoch());
            if (limit, prefetch) != last_recorded {
                last_recorded = (limit, prefetch);
                self.metrics.limits(limit, prefetch);
            }

            if adaptive {
                if held.is_empty() {
                    lag_deadline = None;
                } else if lag_deadline.is_none() {
                    let deadline = Instant::now() + LAG_TICK;
                    lag_sleep.as_mut().reset(deadline);
                    lag_deadline = Some(deadline);
                }
            }

            // A stop that has come is seen before another request goes out.
            stopping = stopping || stop.as_mut().now_or_never().is_some();
            // `Server::job()`'s maxInFlight: running, waiting and settling together.
            let threshold = (prefetch / 2).max(1);
            let most = limit + prefetch;
            let room = most.saturating_sub(held.len()).min(max_pull_room);
            if pull.is_idle() && !stopping && failed.is_none() && room >= threshold {
                pull = PullState::Opening {
                    fut: Box::pin(async move {
                        let started = Instant::now();
                        (started, self.pull(room).await)
                    }),
                    requested: room,
                };
            }
            if pull.is_idle() && held.is_empty() {
                if failed.is_some() {
                    // Broker just errored: return immediately rather than stalling on a hint write.
                    drop(saving_hint);
                } else if use_hints && let Some(newer) = controller.take_hint() {
                    // Drop any older in-flight save and write only the freshest hint once.
                    drop(saving_hint);
                    self.save_hint(newer).await;
                } else if let Some(saving) = saving_hint.take() {
                    saving.await;
                }
                return failed.map_or(Ok(()), Err);
            }

            tokio::select! {
                biased;
                _ = &mut stop, if !stopping => stopping = true,
                _ = &mut lag_sleep, if lag_deadline.is_some() => {
                    let now = Instant::now();
                    let deadline = lag_deadline.expect("guarded");
                    controller.on_runtime_lag(now.saturating_duration_since(deadline));
                    let next = now + LAG_TICK;
                    lag_sleep.as_mut().reset(next);
                    lag_deadline = Some(next);
                }
                _ = memory_interval.tick(), if check_memory && !held.is_empty() => {
                    if let Some(ratio) = cgroup_memory_ratio() {
                        controller.on_memory_pressure(ratio);
                    }
                }
                Some((elapsed, in_flight, started_epoch, result)) = held.next() => {
                    controller.on_complete(elapsed, in_flight, started_epoch, gate.running(), result);
                }
                _ = hint_interval.tick(), if use_hints && !stopping && saving_hint.is_none() => {
                    if let Some(hint) = controller.take_hint() {
                        saving_hint = Some(Box::pin(self.save_hint(hint)));
                    }
                }
                () = async { saving_hint.as_mut().expect("guarded").await }, if saving_hint.is_some() => {
                    saving_hint = None;
                }
                event = pull.step(), if !pull.is_idle() => match event {
                    PullEvent::Opened(started, opened) => {
                        let PullState::Opening { requested, .. } = std::mem::replace(&mut pull, PullState::Idle) else {
                            unreachable!("guarded");
                        };
                        match opened {
                            Ok(stream) => {
                                pull = PullState::Open(OpenPull {
                                    stream,
                                    requested,
                                    received: 0,
                                    started,
                                    first_delivery: None,
                                    was_saturated: false,
                                });
                            }
                            Err(error) => failed = Some(error),
                        }
                    }
                    PullEvent::Item(Some(Ok(Some(delivery)))) => {
                        if let PullState::Open(open) = &mut pull {
                            open.received += 1;
                            if open.first_delivery.is_none() {
                                open.first_delivery = Some(open.started.elapsed());
                            }
                            open.was_saturated |= gate.running() >= controller.limit();
                        }
                        held.push(self.call(&gate, &handler, delivery));
                    }
                    PullEvent::Item(Some(Ok(None))) => {
                        // Parked poison/spare delivery: still counts as delivered by the broker so
                        // it does not falsely signal a short/empty pull.
                        if let PullState::Open(open) = &mut pull {
                            open.received += 1;
                            if open.first_delivery.is_none() {
                                open.first_delivery = Some(open.started.elapsed());
                            }
                        }
                    }
                    PullEvent::Item(Some(Err(error))) => {
                        failed = Some(error);
                        pull = PullState::Idle;
                    }
                    PullEvent::Item(None) => {
                        let PullState::Open(open) = std::mem::replace(&mut pull, PullState::Idle) else {
                            unreachable!("guarded");
                        };
                        let total_elapsed = open.started.elapsed();
                        let saturated = open.was_saturated || gate.running() >= controller.limit();
                        controller.on_pull_complete(
                            open.requested,
                            open.received,
                            open.first_delivery,
                            total_elapsed,
                            saturated,
                        );
                        stopping = stopping || (consume.until_empty && open.received == 0);
                    }
                }
            }
        }
    }

    /// One message: waits for a concurrency slot (extending its lease while waiting), runs the
    /// handler, releases the slot immediately, and settles the message. A settlement that fails
    /// leaves the message to come back after the ack wait.
    async fn call(
        &self,
        gate: &Gate,
        handler: &impl AsyncFn(&Delivery) -> std::result::Result<(), Failure>,
        mut delivery: Delivery,
    ) -> (Duration, usize, u64, std::result::Result<(), Failure>) {
        let permit = self.hold(&[&delivery], gate.acquire()).await;
        let started_epoch = gate.epoch();
        let started_in_flight = gate.running();
        // The work starts when the handler does, as PHP's starts when its job callback runs.
        let started = Instant::now();
        delivery.received = std::time::Instant::now();
        self.metrics.received(delivery.envelope.timestamp, delivery.size);
        let result = self.hold(&[&delivery], handler(&delivery)).await;
        let elapsed = started.elapsed();
        let in_flight = started_in_flight.max(gate.running());
        drop(permit);
        let _ = match result {
            Ok(()) => self.commit(delivery).await,
            Err(failure) => self.reject(delivery, failure == Failure::Permanent).await,
        };
        (elapsed, in_flight, started_epoch, result)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use futures_util::FutureExt;
    use tokio::sync::{Notify, Semaphore};

    use super::{Consume, Failure, Gate};
    use crate::tests::MemoryBroker;
    use crate::{Delivery, Prefetch};

    /// Wait until `done` is notified.
    async fn stop_on(done: Arc<Notify>) {
        done.notified().await;
    }

    #[tokio::test]
    async fn gate_enforces_fifo_dynamic_resize_and_cancellation_safety() {
        let gate = Gate::new(1, 0);
        let p0 = gate.acquire().await;
        assert_eq!(gate.running(), 1);

        // Queue three waiters in FIFO order: w1, w2, w3.
        let mut w1 = Box::pin(gate.acquire());
        let mut w2 = Box::pin(gate.acquire());
        let mut w3 = Box::pin(gate.acquire());
        assert!(w1.as_mut().now_or_never().is_none());
        assert!(w2.as_mut().now_or_never().is_none());
        assert!(w3.as_mut().now_or_never().is_none());

        // Cancel w1 BEFORE it is granted: must not deadlock w2 or w3.
        drop(w1);

        // Release p0 -> grants w2 (not w3).
        drop(p0);
        assert!(w3.as_mut().now_or_never().is_none(), "w3 must not jump ahead of w2");

        // Cancel w2 AFTER it was already granted (before being polled!): must hand off slot to w3.
        drop(w2);
        let p3 = w3.as_mut().now_or_never().expect("cancelled granted w2 must hand off slot to w3");
        assert_eq!(gate.running(), 1);

        // Dynamic grow from 1 -> 3 wakes queued waiters immediately.
        let mut w4 = Box::pin(gate.acquire());
        let mut w5 = Box::pin(gate.acquire());
        assert!(w4.as_mut().now_or_never().is_none());
        assert!(w5.as_mut().now_or_never().is_none());
        gate.set_limit(3, 1);
        assert_eq!(gate.epoch(), 1);
        let p4 = w4.as_mut().now_or_never().expect("limit growth should grant w4");
        let p5 = w5.as_mut().now_or_never().expect("limit growth should grant w5");
        assert_eq!(gate.running(), 3);

        // Dynamic shrink from 3 -> 1 blocks new acquisitions until running < 1.
        gate.set_limit(1, 1);
        let mut w6 = Box::pin(gate.acquire());
        assert!(w6.as_mut().now_or_never().is_none());
        drop(p3);
        drop(p4);
        assert!(w6.as_mut().now_or_never().is_none(), "still 1 running after dropping 2 of 3");
        drop(p5);
        let p6 = w6.as_mut().now_or_never().expect("w6 granted once running dropped to 0");
        assert_eq!(gate.running(), 1);
        drop(p6);
        assert_eq!(gate.running(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn fixed_concurrency_enforces_exact_cap_and_drains_waiting_with_heartbeats() {
        let (worker, state, _) = MemoryBroker::worker(4, Duration::from_millis(30));
        let in_flight = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(Notify::new());

        let (in_flight_h, peak_h, completed_h, done_h) =
            (Arc::clone(&in_flight), Arc::clone(&peak), Arc::clone(&completed), Arc::clone(&done));
        worker
            .consume(Consume::fixed(1, 3), stop_on(done), async move |_: &Delivery| {
                let cur = in_flight_h.fetch_add(1, Ordering::SeqCst) + 1;
                peak_h.fetch_max(cur, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(80)).await;
                in_flight_h.fetch_sub(1, Ordering::SeqCst);
                if completed_h.fetch_add(1, Ordering::SeqCst) + 1 == 1 {
                    done_h.notify_one();
                }
                Ok(())
            })
            .await
            .unwrap();

        assert_eq!(peak.load(Ordering::SeqCst), 1, "fixed concurrency must not be exceeded");
        let guard = state.lock().unwrap();
        assert_eq!(guard.committed, [0, 1, 2, 3], "all 4 held messages ran in FIFO order and committed");
        assert!(!guard.extended.is_empty(), "waiting/running deliveries must receive heartbeat extensions");
    }

    #[tokio::test(start_paused = true)]
    async fn until_empty_returns_once_every_message_is_settled() {
        let (worker, state, _) = MemoryBroker::worker(3, Duration::from_secs(30));
        worker
            .consume(Consume::fixed(1, 0).until_empty(), std::future::pending::<()>(), async |_: &Delivery| {
                tokio::time::sleep(Duration::from_secs(60)).await;
                Ok(())
            })
            .await
            .unwrap();

        assert_eq!(state.lock().unwrap().committed, [0, 1, 2]);
    }

    #[tokio::test(start_paused = true)]
    async fn until_empty_lets_the_running_calls_finish() {
        let (worker, state, _) = MemoryBroker::worker(1, Duration::from_secs(30));
        // The second slot finds the queue empty long before the first call ends.
        worker
            .consume(Consume::fixed(2, 0).until_empty(), std::future::pending::<()>(), async |_: &Delivery| {
                tokio::time::sleep(Duration::from_secs(600)).await;
                Ok(())
            })
            .await
            .unwrap();

        assert_eq!(state.lock().unwrap().committed, [0]);
    }

    #[tokio::test(start_paused = true)]
    async fn adaptive_discovers_downstream_bottleneck_and_holds_across_probe_rtt_cycles() {
        // 1,600 messages across an 8-slot semaphore (15 ms/call) exercises multiple full ProbeRTT
        // drain-and-sample cycles under real concurrent overlap, verifying baseline does not drift.
        let (worker, state, _) = MemoryBroker::worker(1_700, Duration::from_secs(30));
        let downstream = Arc::new(Semaphore::new(8));
        let in_flight = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let late_samples = Arc::new(std::sync::Mutex::new(Vec::new()));
        let done = Arc::new(Notify::new());

        let (ds, cur_ref, comp_ref, samples_ref, done_ref) = (
            Arc::clone(&downstream),
            Arc::clone(&in_flight),
            Arc::clone(&completed),
            Arc::clone(&late_samples),
            Arc::clone(&done),
        );
        worker
            .consume(Consume::adaptive(1, 32), stop_on(done), async move |_: &Delivery| {
                let now = cur_ref.fetch_add(1, Ordering::SeqCst) + 1;
                let n = comp_ref.load(Ordering::SeqCst);
                if n >= 1_000 {
                    samples_ref.lock().unwrap().push(now);
                }
                let _permit = ds.acquire().await.unwrap();
                tokio::time::sleep(Duration::from_millis(15)).await;
                drop(_permit);
                cur_ref.fetch_sub(1, Ordering::SeqCst);
                if comp_ref.fetch_add(1, Ordering::SeqCst) + 1 >= 1_500 {
                    done_ref.notify_one();
                }
                Ok(())
            })
            .await
            .unwrap();

        let samples = late_samples.lock().unwrap();
        let avg: f64 = samples.iter().map(|&v| v as f64).sum::<f64>() / samples.len() as f64;
        let max_seen = *samples.iter().max().unwrap();
        let min_seen = *samples.iter().min().unwrap();
        assert!(
            (6.0..=13.0).contains(&avg),
            "expected adaptive concurrency to stay locked near 8-slot bottleneck over 1500 msgs, avg={avg:.2}, range=[{min_seen}..={max_seen}]"
        );
        assert!(max_seen <= 16, "must not drift toward max=32 over 1500 msgs, saw peak {max_seen}");
        assert!(min_seen <= 6, "ProbeRTT should genuinely drain concurrency to <= 0.5*limit, min_seen={min_seen}");
        assert!(state.lock().unwrap().committed.len() >= 1_500);
    }

    #[tokio::test(start_paused = true)]
    async fn adaptive_ramps_up_when_downstream_has_headroom() {
        let (worker, _, _) = MemoryBroker::worker(200, Duration::from_secs(30));
        let in_flight = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(Notify::new());

        let (cur_ref, peak_ref, comp_ref, done_ref) =
            (Arc::clone(&in_flight), Arc::clone(&peak), Arc::clone(&completed), Arc::clone(&done));
        worker
            .consume(Consume::adaptive(1, 20), stop_on(done), async move |_: &Delivery| {
                let now = cur_ref.fetch_add(1, Ordering::SeqCst) + 1;
                peak_ref.fetch_max(now, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(12)).await;
                cur_ref.fetch_sub(1, Ordering::SeqCst);
                if comp_ref.fetch_add(1, Ordering::SeqCst) + 1 >= 80 {
                    done_ref.notify_one();
                }
                Ok(())
            })
            .await
            .unwrap();

        let peak = peak.load(Ordering::SeqCst);
        assert!(peak >= 16, "slow start should ramp unconstrained handler near max=20 within 80 msgs, peak={peak}");
    }

    #[tokio::test(start_paused = true)]
    async fn adaptive_backs_off_on_retry_storm_and_ignores_permanent_failures() {
        let (worker, state, _) = MemoryBroker::worker(500, Duration::from_secs(30));
        let in_flight = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let pre_storm_peak = Arc::new(AtomicUsize::new(0));
        let post_storm_samples = Arc::new(std::sync::Mutex::new(Vec::new()));
        let done = Arc::new(Notify::new());

        let (cur_ref, comp_ref, pre_ref, post_ref, done_ref) = (
            Arc::clone(&in_flight),
            Arc::clone(&completed),
            Arc::clone(&pre_storm_peak),
            Arc::clone(&post_storm_samples),
            Arc::clone(&done),
        );
        worker
            .consume(Consume::adaptive(1, 20), stop_on(done), async move |_: &Delivery| {
                let now = cur_ref.fetch_add(1, Ordering::SeqCst) + 1;
                let n = comp_ref.fetch_add(1, Ordering::SeqCst);
                let result = if n < 120 {
                    pre_ref.fetch_max(now, Ordering::SeqCst);
                    if n % 10 == 0 {
                        Err(Failure::Permanent)
                    } else {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                        Ok(())
                    }
                } else {
                    if n >= 300 {
                        post_ref.lock().unwrap().push(now);
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                    Err(Failure::Retry)
                };
                cur_ref.fetch_sub(1, Ordering::SeqCst);
                if n + 1 >= 340 {
                    done_ref.notify_one();
                }
                result
            })
            .await
            .unwrap();

        let pre_peak = pre_storm_peak.load(Ordering::SeqCst);
        let post_samples = post_storm_samples.lock().unwrap();
        let post_avg: f64 = post_samples.iter().map(|&v| v as f64).sum::<f64>() / post_samples.len() as f64;
        assert!(pre_peak >= 12, "phase 1 should ramp despite Permanent failures, got peak={pre_peak}");
        assert!(post_avg <= 4.0, "phase 2 Retry storm should back off near min=1, got avg={post_avg:.2}");
        assert!(!state.lock().unwrap().rejected.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn adaptive_does_not_grow_during_quiet_traffic() {
        let (worker, state, available) = MemoryBroker::worker(0, Duration::from_secs(30));
        let completed = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(Notify::new());

        let (comp_ref, done_ref) = (Arc::clone(&completed), Arc::clone(&done));
        let producer = async {
            for _ in 0..12 {
                MemoryBroker::push(&state, &available, 1);
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
            MemoryBroker::push(&state, &available, 20);
        };

        let in_flight = Arc::new(AtomicUsize::new(0));
        let burst_first_wave_peak = Arc::new(AtomicUsize::new(0));
        let (cur_ref, burst_peak_ref) = (Arc::clone(&in_flight), Arc::clone(&burst_first_wave_peak));
        let consumer = worker.consume(Consume::adaptive(4, 24), stop_on(done), async move |_: &Delivery| {
            let now = cur_ref.fetch_add(1, Ordering::SeqCst) + 1;
            let n = comp_ref.fetch_add(1, Ordering::SeqCst);
            if (12..16).contains(&n) {
                burst_peak_ref.fetch_max(now, Ordering::SeqCst);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
            cur_ref.fetch_sub(1, Ordering::SeqCst);
            if n + 1 >= 16 {
                done_ref.notify_one();
            }
            Ok(())
        });

        let (res, ()) = tokio::join!(consumer, producer);
        res.unwrap();

        assert_eq!(burst_first_wave_peak.load(Ordering::SeqCst), 4, "quiet traffic must not inflate limit above min=4");
    }

    #[tokio::test(flavor = "current_thread")]
    async fn adaptive_brakes_on_local_runtime_cpu_lag() {
        let (worker, _, _) = MemoryBroker::worker(150, Duration::from_secs(30));
        let in_flight = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(Notify::new());

        let (cur_ref, peak_ref, comp_ref, done_ref) =
            (Arc::clone(&in_flight), Arc::clone(&peak), Arc::clone(&completed), Arc::clone(&done));
        worker
            .consume(Consume::adaptive(1, 20), stop_on(done), async move |_: &Delivery| {
                let now = cur_ref.fetch_add(1, Ordering::SeqCst) + 1;
                peak_ref.fetch_max(now, Ordering::SeqCst);
                // Block the single-threaded runtime for 60 ms (> LAG_TICK 25 ms + LAG_FREEZE 20 ms),
                // triggering the runtime-lag brake on the very first window.
                std::thread::sleep(Duration::from_millis(60));
                tokio::task::yield_now().await;
                cur_ref.fetch_sub(1, Ordering::SeqCst);
                if comp_ref.fetch_add(1, Ordering::SeqCst) + 1 >= 8 {
                    done_ref.notify_one();
                }
                Ok(())
            })
            .await
            .unwrap();

        let peak = peak.load(Ordering::SeqCst);
        assert_eq!(peak, 1, "CPU-blocking handler exceeding LAG_TICK + LAG_FREEZE must stay pinned at min=1");
    }

    #[tokio::test(start_paused = true)]
    async fn adaptive_prefetch_enables_on_fast_handler_and_stays_zero_on_slow_handler() {
        let (fast_worker, fast_state, _) =
            MemoryBroker::worker_with_pull_delay(120, Duration::from_secs(30), Duration::from_millis(15));
        let fast_done = Arc::new(Notify::new());
        let fast_count = Arc::new(AtomicUsize::new(0));
        let (fc, fd) = (Arc::clone(&fast_count), Arc::clone(&fast_done));
        fast_worker
            .consume(
                Consume::fixed(4, 0).with_prefetch(Prefetch::Adaptive),
                stop_on(fast_done),
                async move |_: &Delivery| {
                    tokio::time::sleep(Duration::from_millis(2)).await;
                    if fc.fetch_add(1, Ordering::SeqCst) + 1 >= 60 {
                        fd.notify_one();
                    }
                    Ok(())
                },
            )
            .await
            .unwrap();
        let fast_pulls = fast_state.lock().unwrap().pulls.clone();
        assert!(
            fast_pulls.iter().any(|&room| room > 4),
            "fast handler with 15 ms broker RTT should prefetch ahead of concurrency=4, pulls={fast_pulls:?}"
        );

        let (slow_worker, slow_state, _) =
            MemoryBroker::worker_with_pull_delay(40, Duration::from_secs(30), Duration::from_millis(1));
        let slow_done = Arc::new(Notify::new());
        let slow_count = Arc::new(AtomicUsize::new(0));
        let (sc, sd) = (Arc::clone(&slow_count), Arc::clone(&slow_done));
        slow_worker
            .consume(
                Consume::fixed(4, 0).with_prefetch(Prefetch::Adaptive),
                stop_on(slow_done),
                async move |_: &Delivery| {
                    tokio::time::sleep(Duration::from_millis(60)).await;
                    if sc.fetch_add(1, Ordering::SeqCst) + 1 >= 16 {
                        sd.notify_one();
                    }
                    Ok(())
                },
            )
            .await
            .unwrap();
        let slow_pulls = slow_state.lock().unwrap().pulls.clone();
        assert!(
            slow_pulls.iter().all(|&room| room <= 4),
            "slow handler with 1 ms broker RTT must not prefetch above concurrency=4, pulls={slow_pulls:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn adaptive_rollout_warm_starts_from_previous_worker_hint() {
        let (pod1, state, available) = MemoryBroker::worker(120, Duration::from_secs(30));
        let done1 = Arc::new(Notify::new());
        let count1 = Arc::new(AtomicUsize::new(0));
        let (c1, d1) = (Arc::clone(&count1), Arc::clone(&done1));
        pod1.consume(Consume::adaptive(1, 20), stop_on(done1), async move |_: &Delivery| {
            tokio::time::sleep(Duration::from_millis(10)).await;
            if c1.fetch_add(1, Ordering::SeqCst) + 1 >= 70 {
                d1.notify_one();
            }
            Ok(())
        })
        .await
        .unwrap();

        let saved_hint = state.lock().unwrap().hint.expect("pod 1 should publish hint on graceful stop");
        assert!(saved_hint.limit >= 16.0, "pod 1 should have ramped near max=20, got {saved_hint:?}");

        MemoryBroker::push(&state, &available, 30);
        let pod2 =
            MemoryBroker::attach(Arc::clone(&state), Arc::clone(&available), Duration::from_secs(30), Duration::ZERO);
        let in_flight2 = Arc::new(AtomicUsize::new(0));
        let first_wave_peak = Arc::new(AtomicUsize::new(0));
        let count2 = Arc::new(AtomicUsize::new(0));
        let done2 = Arc::new(Notify::new());
        let (cur2, peak2, c2, d2) =
            (Arc::clone(&in_flight2), Arc::clone(&first_wave_peak), Arc::clone(&count2), Arc::clone(&done2));
        pod2.consume(Consume::adaptive(1, 20), stop_on(done2), async move |_: &Delivery| {
            let now = cur2.fetch_add(1, Ordering::SeqCst) + 1;
            peak2.fetch_max(now, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(15)).await;
            cur2.fetch_sub(1, Ordering::SeqCst);
            if c2.fetch_add(1, Ordering::SeqCst) + 1 >= 12 {
                d2.notify_one();
            }
            Ok(())
        })
        .await
        .unwrap();

        let peak = first_wave_peak.load(Ordering::SeqCst);
        assert!(
            peak >= 8,
            "pod 2 should start warm at ~0.5 * hinted limit (~10) on its very first wave, got peak={peak}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn resource_bounded_ramps_despite_bimodal_fanout_webhook_latencies() {
        let (worker, _, _) = MemoryBroker::worker(200, Duration::from_secs(30));
        let in_flight = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let completed = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(Notify::new());

        let (cur_ref, peak_ref, comp_ref, done_ref) =
            (Arc::clone(&in_flight), Arc::clone(&peak), Arc::clone(&completed), Arc::clone(&done));
        worker
            .consume(Consume::resource_bounded(1, 20), stop_on(done), async move |delivery: &Delivery| {
                let now = cur_ref.fetch_add(1, Ordering::SeqCst) + 1;
                peak_ref.fetch_max(now, Ordering::SeqCst);
                let id = delivery.envelope.payload["n"].as_u64().unwrap_or(0);
                // Half fast peers (5 ms), half slow third-party URLs (150 ms).
                let delay = if id.is_multiple_of(2) { Duration::from_millis(5) } else { Duration::from_millis(150) };
                tokio::time::sleep(delay).await;
                cur_ref.fetch_sub(1, Ordering::SeqCst);
                if comp_ref.fetch_add(1, Ordering::SeqCst) + 1 >= 100 {
                    done_ref.notify_one();
                }
                Ok(())
            })
            .await
            .unwrap();

        let peak = peak.load(Ordering::SeqCst);
        assert!(peak >= 16, "ResourceBounded should ignore slow peer URLs and ramp near max=20, peak={peak}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn consume_future_is_send_for_tokio_spawn() {
        let (worker, _, _) = MemoryBroker::worker(4, Duration::from_secs(30));
        let done = Arc::new(Notify::new());
        let seen = Arc::new(AtomicUsize::new(0));
        let (done_h, seen_h) = (Arc::clone(&done), Arc::clone(&seen));

        let handle = tokio::spawn(async move {
            worker
                .consume(Consume::adaptive(1, 4), stop_on(done), async move |_: &Delivery| {
                    if seen_h.fetch_add(1, Ordering::SeqCst) + 1 >= 4 {
                        done_h.notify_one();
                    }
                    Ok(())
                })
                .await
        });
        handle.await.unwrap().unwrap();
        assert_eq!(seen.load(Ordering::SeqCst), 4);
    }
}
