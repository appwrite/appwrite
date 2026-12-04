//! [`Worker::consume_once`]: a queue consumed in batches, each message stored once however often
//! it is delivered.
//!
//! A queue delivers at least once. A worker killed after its write was stored, but before it
//! acknowledged the messages, has them delivered again, often in another batch, so an insert's
//! own deduplication no longer matches. Storing each message once takes four things, and only the
//! last depends on where the messages go:
//!
//! 1. **An id every copy shares.** The message's `pid`: a redelivery and a Redis requeue keep it,
//!    and a publisher that knows what the work is sets it ([`Publisher::publish_with_id`]).
//! 2. **One copy at a time.** Copies in one batch are stored as the first and settled as it is. A
//!    copy that another batch in this process is storing waits for that one's outcome. Across
//!    workers, each message is claimed in Redis ([`utopia_lock::Distributed`]) before it is
//!    looked up; one another worker holds goes back to the queue. A lock store that can't be
//!    reached is a failed attempt, never a claim.
//! 3. **Never resend.** A write that failed may have been stored. The messages are held, and after
//!    a wait the next attempt asks the store what it has before it writes again. A write that got
//!    no answer may still be running: the next attempt waits until it cannot be
//!    ([`Failed::running_until`]).
//! 4. **The proof in the same write as the data** ([`Store`]): ClickHouse a marker row in the
//!    same part, SQL a unique key in the same transaction, an external API the provider's
//!    idempotency key. A "done" list kept anywhere else can't be: written after the effect, a
//!    crash between the two stores twice; written before, it loses the message.
//!
//! [`Publisher::publish_with_id`]: crate::Publisher::publish_with_id

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use futures_util::future::join_all;
use redis::aio::ConnectionManager;
use tokio::sync::watch;
use tokio::time::Instant;
use utopia_lock::{Distributed, Lock};

use crate::{Batch, Batches, Delivery, Error, Failure, Flushed, RETRY_WAIT, Result, Worker};

/// Where messages are stored once: it says what it has, and stores the rest with their proof.
///
/// Messages are named by the position [`add`](Store::add) took them in, as [`Flushed`] names
/// them.
pub trait Store {
    /// One attempt's view of the store: what its lookup found, and whatever a write must carry
    /// from it, such as a session or a deadline on the store's clock.
    type Attempt;

    /// Takes a message in, as [`Batch::add`] does, and returns its id. Every copy of a message
    /// must have the same id: the envelope's `pid`, or an id in the payload that names the work.
    /// An `Err` fails this message alone, now.
    fn add(&mut self, delivery: &Delivery) -> std::result::Result<String, Failure>;

    /// Whether to write the batch now rather than when its linger ends.
    fn full(&self) -> bool {
        false
    }

    /// Runs once per batch, before its first attempt: work that doesn't need repeating, such as
    /// looking up what the rows are enriched with.
    fn prepare(&mut self) -> impl Future<Output = ()> {
        async {}
    }

    /// Opens an attempt for the messages at `positions`, which this worker has claimed, and
    /// reads what of them is stored already.
    fn begin(&self, positions: &[usize]) -> impl Future<Output = std::result::Result<Self::Attempt, Failed>>;

    /// Whether the message at `position` is stored in full, as `attempt` found it.
    fn stored(&self, attempt: &Self::Attempt, position: usize) -> bool;

    /// Stores what `attempt` did not find of the messages at `positions`, each together with the
    /// proof that it is stored, committed whole or not at all.
    ///
    /// Call [`Lease::check`] before each statement sent: the claims have to outlive it. A write
    /// that fails may have stored all, some or none of it. It is never sent again: the next
    /// attempt begins with a lookup.
    fn write(
        &self,
        attempt: &Self::Attempt,
        positions: &[usize],
        lease: &Lease,
    ) -> impl Future<Output = std::result::Result<(), Failed>>;

    /// Runs once the batch is settled, with the positions that go back to the queue: those
    /// another worker had claimed, and those a stop came before. Every other position was stored,
    /// by this worker or an earlier copy.
    fn settled(self, retried: &HashSet<usize>)
    where
        Self: Sized,
    {
        let _ = retried;
    }
}

/// Why an attempt failed. The next one waits, then looks again.
#[derive(Debug)]
pub struct Failed {
    /// A short name for what failed, such as `Lookup`, `Insert` or `Lock`.
    pub kind: &'static str,
    pub error: String,
    /// Until when a write that got no answer may still be stored.
    running: Option<Instant>,
}

impl Failed {
    pub fn new(kind: &'static str, error: impl Into<String>) -> Self {
        Self { kind, error: error.into(), running: None }
    }

    /// A write that got no answer, and may still be stored until `until`: the store's own limit
    /// on how long one runs. The next attempt looks no earlier, so it can't miss what that write
    /// stores after the lookup.
    pub fn running_until(mut self, until: Instant) -> Self {
        self.running = Some(until);
        self
    }

    /// How long to wait after attempt `attempt` (from 1) before the next.
    fn wait(&self, waits: &[Duration], attempt: usize) -> Duration {
        let wait = match waits {
            [] => Duration::ZERO,
            waits => waits[attempt.clamp(1, waits.len()) - 1],
        };
        wait.max(self.running.map_or(Duration::ZERO, |until| until.saturating_duration_since(Instant::now())))
    }
}

/// How long an attempt may go on sending writes, so that every write it sends ends before its
/// claims can lapse.
pub struct Lease {
    began: Instant,
    fresh: Duration,
}

impl Lease {
    /// `Err` once the attempt is too old to send another write. Return it from
    /// [`Store::write`]: the next attempt claims again and looks first.
    pub fn check(&self) -> std::result::Result<(), Failed> {
        if self.began.elapsed() > self.fresh {
            return Err(Failed::new("Expired", "the attempt is too old to write"));
        }
        Ok(())
    }
}

/// How a queue is stored once. There is no default: say what a store needs.
#[derive(Debug, Clone)]
pub struct Once {
    pub batches: Batches,
    /// How long a claim lasts. It bounds how long a store that froze can take to commit a write
    /// before another worker may store the same messages, so it must be longer than `fresh` and
    /// the longest a write can run, together.
    pub claim: Duration,
    /// How old an attempt may be when it sends a write.
    pub fresh: Duration,
    /// The waits between attempts, the last repeating.
    pub waits: Vec<Duration>,
}

/// The claims of one process: in Redis across workers, and in memory between the batches of
/// this process. Share one between every worker of a process that stores the same messages.
pub struct Claims {
    redis: ConnectionManager,
    prefix: String,
    local: Local,
}

impl Claims {
    /// Claims on the Redis server behind `redis`, each under `<prefix>:<id>`.
    pub fn new(redis: ConnectionManager, prefix: impl Into<String>) -> Self {
        Self { redis, prefix: prefix.into(), local: Local::default() }
    }

    fn claim(&self, id: &str, ttl: Duration) -> Distributed {
        Distributed::new(self.redis.clone(), format!("{}:{id}", self.prefix), ttl.as_secs().max(1) as i64)
    }
}

/// The ids a batch of this process is storing, each with what its waiters watch: the sender is
/// dropped when it is done.
#[derive(Default)]
struct Local(Mutex<HashMap<String, watch::Receiver<()>>>);

/// The ids one batch took, given back when dropped.
struct Taken<'a> {
    local: &'a Local,
    ids: Vec<String>,
    _done: Vec<watch::Sender<()>>,
}

impl Local {
    /// Takes the ids no other batch has. For each one another has, what to wait on.
    fn take<'a>(&'a self, ids: &[&str]) -> (Taken<'a>, Vec<(usize, watch::Receiver<()>)>) {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut taken = Taken { local: self, ids: Vec::new(), _done: Vec::new() };
        let mut busy = Vec::new();
        for (at, id) in ids.iter().enumerate() {
            match map.get(*id) {
                Some(done) => busy.push((at, done.clone())),
                None => {
                    let (sender, receiver) = watch::channel(());
                    map.insert((*id).to_owned(), receiver);
                    taken.ids.push((*id).to_owned());
                    taken._done.push(sender);
                }
            }
        }
        (taken, busy)
    }
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        let mut map = self.local.0.lock().unwrap_or_else(|e| e.into_inner());
        for id in &self.ids {
            map.remove(id);
        }
        // The senders drop after this, waking the waiters, who no longer find the ids taken.
    }
}

impl Worker {
    /// Consumes the queue with [`consume_once`](Worker::consume_once) until `stop` completes,
    /// reporting each broker pull error to `on_error` and retrying after a short backoff.
    pub async fn run_once<S: Store>(
        &self,
        once: &Once,
        claims: &Claims,
        stop: impl Future,
        on_error: impl FnMut(Error),
        on_failed: impl Fn(&Failed, usize),
        new: impl Fn() -> S,
    ) {
        crate::retry_until(stop, RETRY_WAIT, on_error, async |stop| {
            self.consume_once(once, claims, stop, &on_failed, &new).await
        })
        .await;
    }

    /// Consumes the queue in batches, as [`consume_batch`](Worker::consume_batch) does, storing
    /// each message once in the [`Store`] `new` makes.
    ///
    /// Each attempt claims the batch's messages, asks the store what of them it has, and writes
    /// the rest. A message stored by this attempt or an earlier one, here or on another worker,
    /// is committed. One another worker has claimed is rejected to come back later (on Redis, to
    /// the failed list, for `retry()`): waiting for it would hold up every batch behind this one.
    /// That costs a delivery, so give the queue deliveries to spare.
    ///
    /// A failed attempt goes to `on_failed` with its number, from 1, and the next follows after
    /// `once.waits`, for as long as it takes: the messages are held meanwhile. When `stop`
    /// completes during the wait, what is not stored goes back to the queue, and its claims are
    /// left to lapse, since a write may still be running.
    pub async fn consume_once<S: Store>(
        &self,
        once: &Once,
        claims: &Claims,
        stop: impl Future,
        on_failed: &impl Fn(&Failed, usize),
        new: impl Fn() -> S,
    ) -> Result<()> {
        let (stopping, stopped) = watch::channel(false);
        let stop = async move {
            stop.await;
            let _ = stopping.send(true);
        };
        self.consume_batch(once.batches, stop, || Batched {
            store: new(),
            ids: Vec::new(),
            once,
            claims,
            stopped: stopped.clone(),
            on_failed,
        })
        .await
    }
}

/// A [`Store`]'s batch, as [`Worker::consume_batch`] writes it.
struct Batched<'a, S, F> {
    store: S,
    /// Each message's id, by position.
    ids: Vec<String>,
    once: &'a Once,
    claims: &'a Claims,
    stopped: watch::Receiver<bool>,
    on_failed: &'a F,
}

impl<S: Store, F: Fn(&Failed, usize)> Batch for Batched<'_, S, F> {
    fn add(&mut self, delivery: &Delivery) -> std::result::Result<(), Failure> {
        self.ids.push(self.store.add(delivery)?);
        Ok(())
    }

    fn full(&self) -> bool {
        self.store.full()
    }

    async fn flush(mut self) -> Flushed {
        self.store.prepare().await;
        // Copies of one message are stored as their first, and settled as it is.
        let first = firsts(&self.ids);
        let mut todo: Vec<usize> = (0..first.len()).filter(|at| first[*at] == *at).collect();
        let mut retried = HashSet::new();
        while !todo.is_empty() {
            let ids: Vec<&str> = todo.iter().map(|at| self.ids[*at].as_str()).collect();
            let (taken, busy) = self.claims.local.take(&ids);
            let free: Vec<usize> =
                todo.iter().enumerate().filter(|(i, _)| !busy.iter().any(|(b, _)| b == i)).map(|(_, at)| *at).collect();
            self.store_claimed(free, &mut retried).await;
            // Given back before waiting on another batch, so two batches never wait on each other.
            drop(taken);
            if busy.is_empty() {
                break;
            }
            todo = busy.iter().map(|(i, _)| todo[*i]).collect();
            let done = join_all(busy.into_iter().map(|(_, mut done)| async move { done.changed().await }));
            let mut stopped = self.stopped.clone();
            tokio::select! {
                _ = done => {}
                _ = stopped.wait_for(|stopped| *stopped) => {
                    retried.extend(todo.drain(..));
                }
            }
        }

        let failed: Vec<(usize, Failure)> =
            (0..first.len()).filter(|at| retried.contains(&first[*at])).map(|at| (at, Failure::Retry)).collect();
        let positions = failed.iter().map(|(at, _)| *at).collect();
        self.store.settled(&positions);
        Ok(failed)
    }
}

impl<S: Store, F: Fn(&Failed, usize)> Batched<'_, S, F> {
    /// Stores the messages at `positions`, attempt after attempt, until each is stored, another
    /// worker has it, or a stop comes. Those that are not stored go into `retried`.
    async fn store_claimed(&self, mut pending: Vec<usize>, retried: &mut HashSet<usize>) {
        let claims: HashMap<usize, Distributed> =
            pending.iter().map(|at| (*at, self.claims.claim(&self.ids[*at], self.once.claim))).collect();
        let mut attempt = 0;
        while !pending.is_empty() {
            attempt += 1;
            let Err(failed) = self.attempt(&claims, &mut pending, retried).await else { break };
            (self.on_failed)(&failed, attempt);
            let wait = failed.wait(&self.once.waits, attempt);
            let mut stopped = self.stopped.clone();
            let stopping = tokio::select! {
                _ = stopped.wait_for(|stopped| *stopped) => true,
                () = tokio::time::sleep(wait) => false,
            };
            if stopping {
                // Their claims lapse by themselves: a write may still be running.
                retried.extend(pending.drain(..));
            }
        }
        // Stored: the claims have nothing left to guard.
        join_all(pending.iter().map(|at| async { claims[at].release().await })).await;
    }

    /// Claims the pending messages and stores what of them is missing. Those another worker has
    /// claimed leave `pending` for `retried`.
    async fn attempt(
        &self,
        claims: &HashMap<usize, Distributed>,
        pending: &mut Vec<usize>,
        retried: &mut HashSet<usize>,
    ) -> std::result::Result<(), Failed> {
        let began = Instant::now();
        let held = join_all(pending.iter().map(|at| hold(&claims[at]))).await;
        let mut mine = Vec::with_capacity(pending.len());
        for (at, held) in pending.iter().zip(held) {
            match held {
                Ok(true) => mine.push(*at),
                Ok(false) => {
                    retried.insert(*at);
                }
                Err(error) => return Err(Failed::new("Lock", error.to_string())),
            }
        }
        *pending = mine;
        if pending.is_empty() {
            return Ok(());
        }

        let attempt = self.store.begin(pending).await?;
        let missing: Vec<usize> = pending.iter().copied().filter(|at| !self.store.stored(&attempt, *at)).collect();
        if missing.is_empty() {
            return Ok(());
        }
        let lease = Lease { began, fresh: self.once.fresh };
        lease.check()?;
        self.store.write(&attempt, &missing, &lease).await
    }
}

/// Holds a claim for its full time from now: false when another worker has it. A lock store that
/// can't be reached is an error, never a claim.
async fn hold(claim: &Distributed) -> std::result::Result<bool, utopia_lock::Error> {
    Ok(claim.refresh().await? || claim.try_acquire().await?)
}

/// For each position, the position of the first with its id.
fn firsts(ids: &[String]) -> Vec<usize> {
    let mut seen = HashMap::new();
    ids.iter().enumerate().map(|(at, id)| *seen.entry(id.as_str()).or_insert(at)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_copy_is_settled_as_its_first() {
        let ids = ["a", "b", "a", "a", "c", "b"].map(String::from);
        assert_eq!(firsts(&ids), [0, 1, 0, 0, 4, 1]);
    }

    #[tokio::test(start_paused = true)]
    async fn the_next_attempt_waits_until_an_unanswered_write_has_ended() {
        let waits = [Duration::from_secs(5), Duration::from_secs(60)];
        let refused = Failed::new("Insert", "refused");
        assert_eq!(refused.wait(&waits, 1), Duration::from_secs(5));
        assert_eq!(refused.wait(&waits, 9), Duration::from_secs(60), "the last wait repeats");

        let unanswered = Failed::new("Insert", "timed out").running_until(Instant::now() + Duration::from_secs(30));
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!(unanswered.wait(&waits, 1), Duration::from_secs(29));
    }

    #[tokio::test(start_paused = true)]
    async fn an_attempt_too_old_to_write_says_so() {
        let lease = Lease { began: Instant::now(), fresh: Duration::from_secs(45) };
        assert!(lease.check().is_ok());
        tokio::time::advance(Duration::from_secs(46)).await;
        assert_eq!(lease.check().map_err(|failed| failed.kind).unwrap_err(), "Expired");
    }

    #[tokio::test]
    async fn a_batch_waits_for_another_storing_the_same_id_and_then_has_it() {
        let local = Local::default();
        let (first, busy) = local.take(&["a", "b"]);
        assert!(busy.is_empty());

        let (second, busy) = local.take(&["b", "c"]);
        assert_eq!(second.ids, ["c"]);
        let [(at, mut done)] = <[_; 1]>::try_from(busy).ok().unwrap();
        assert_eq!(at, 0, "b, by its position in the second batch");

        let waited = tokio::spawn(async move { done.changed().await });
        tokio::task::yield_now().await;
        assert!(!waited.is_finished(), "b is still being stored");
        drop(first);
        assert!(waited.await.unwrap().is_err(), "the wait ends when the first batch is done");

        let (third, busy) = local.take(&["a", "b"]);
        assert!(busy.is_empty(), "given back");
        assert_eq!(third.ids, ["a", "b"]);
    }
}
