//! The loop: reconcile schedules from a [`Source`], select due occurrences
//! over tiled windows, hand them over, and commit coverage to a [`Store`].

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::time::{Duration, Instant};

use time::OffsetDateTime;
use utopia_telemetry::{Counter, Gauge, Histogram, NoTelemetry, Telemetry, Value};

use crate::clock::{Clock, SystemClock};
use crate::moment::{earlier, later, truncated};
use crate::occurrence::Occurrence;
use crate::source::{Row, Source};
use crate::store::{Claim, MemoryStore, Store};
use crate::trigger::Trigger;
use crate::{BoxError, Error};

/// How far an incremental sync reaches back past the previous one. A writer
/// stamps a change before committing it, so a read between the two misses it.
const SYNC_OVERLAP: Duration = Duration::from_secs(10);

/// The cadences and identity of a [`Scheduler`]. Every field has a default
/// ([`Options::default`]), so name the ones that differ:
///
/// ```
/// use std::time::Duration;
///
/// use utopia_schedule::Options;
///
/// let options = Options { sync: Duration::from_secs(30), lead: Duration::from_secs(1), ..Options::default() };
/// assert_eq!(options.tick, Duration::from_secs(1));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The time between ticks in [`Scheduler::run`], anchored to the wall
    /// clock. At least a second, the default.
    pub tick: Duration,
    /// The time between reads of the source. At least a second; defaults to
    /// 10 seconds.
    pub sync: Duration,
    /// How far past "now" a tick may reach. Zero (the default) hands
    /// occurrences over once due; raising it selects them early, and
    /// [`Scheduler::run`] holds each until its exact moment.
    pub lead: Duration,
    /// The time between full snapshot syncs when the source has a change
    /// feed; defaults to 30 sync cadences, and zero disables periodic
    /// relisting.
    pub snapshot: Option<Duration>,
    /// The ceiling on how far behind the watermark a window may start, which
    /// bounds the catch-up burst after downtime; defaults to 5 minutes.
    pub recover: Option<Duration>,
    /// How long a leadership claim lives before it must be renewed; defaults
    /// to three ticks of delivery (tick plus lead) and must outlive two.
    pub lease: Option<Duration>,
    /// This instance's identity in the claim; random by default.
    pub token: Option<String>,
}

impl Default for Options {
    /// A tick a second, a sync every 10 seconds, no lead.
    fn default() -> Self {
        Self {
            tick: Duration::from_secs(1),
            sync: Duration::from_secs(10),
            lead: Duration::ZERO,
            snapshot: None,
            recover: None,
            lease: None,
            token: None,
        }
    }
}

/// A loaded schedule.
struct Registered<P> {
    trigger: Arc<dyn Trigger>,
    payload: P,
    version: String,
    cover_from: Option<OffsetDateTime>,
}

/// The four golden signals.
struct Metrics {
    dispatch_delay: Histogram,
    tick_duration: Histogram,
    reconcile_duration: Histogram,
    dispatch_total: Counter,
    error_total: Counter,
    entries: Gauge,
    lag: Gauge,
}

impl Metrics {
    fn new(telemetry: &dyn Telemetry) -> Self {
        // Dispatch delay spans "on time" (well under a second) to a full
        // recovery window of catch-up; the default OpenTelemetry buckets stop
        // at 10 seconds and would flatten every recovery into one bucket.
        let boundaries = [0.1, 0.5, 1.0, 2.0, 5.0, 15.0, 30.0, 60.0, 120.0, 300.0];
        Self {
            dispatch_delay: telemetry.histogram("schedule.dispatch.delay", Some("s"), None, Some(&boundaries)),
            tick_duration: telemetry.histogram("schedule.tick.duration", Some("s"), None, None),
            reconcile_duration: telemetry.histogram("schedule.reconcile.duration", Some("s"), None, None),
            dispatch_total: telemetry.counter("schedule.dispatch.total", None, None),
            error_total: telemetry.counter("schedule.error.total", None, None),
            entries: telemetry.gauge("schedule.entries", None, None),
            lag: telemetry.gauge("schedule.lag", Some("s"), None),
        }
    }

    fn error(&self, stage: &'static str) {
        self.error_total.add(1, &[("stage", Value::Str(Cow::Borrowed(stage)))]);
    }
}

/// A span of time that is never negative.
fn span(duration: time::Duration) -> Duration {
    Duration::try_from(duration).unwrap_or_default()
}

/// What reconciliation failures go to instead of failing the sync.
type OnError<D> = Box<dyn Fn(&Error, Option<&Row<D>>) + Send + Sync>;

/// A running loop with two duties: reconcile schedules into memory from a
/// source of truth, and dispatch their occurrences at the right time.
///
/// The correctness rules it enforces:
///
/// - Selection happens over an explicit half-open window, never against a
///   moving "now": a minute boundary the loop crosses mid-evaluation cannot
///   drop the occurrence sitting on it.
/// - Windows tile: each opens where the previous committed window closed
///   (the watermark, part of the [`Claim`] held in the [`Store`]). Nothing
///   falls between ticks, and with shared state nothing falls across a
///   restart either.
/// - Delivery is at-least-once: [`Scheduler::commit`] advances the
///   watermark only after the caller has handled a tick's occurrences.
/// - Catch-up is bounded by [`Options::recover`].
/// - Coverage extends to late discoveries: an entry that appears or changes
///   between syncs is covered once from the moment it took effect
///   ([`Row::active_from`]), so a one-shot due sooner than the sync lag runs
///   late instead of never.
/// - The watermark never rewinds: a clock stepping backwards produces empty
///   windows.
/// - Reconciliation is level-based: a full snapshot diff converges
///   additions, updates and removals, including hard deletes.
/// - Leadership and the watermark share one claim: replicas sharing a
///   [`Store`] elect one dispatcher, a standby takes over when the claim
///   expires, and a deposed leader's late commit is fenced. The leader renews
///   its claim while its handler runs. Failover trades
///   duplicates, never losses; [`Occurrence::key`] lets consumers drop them.
///
/// One instance is one loop: reconciliation, selection and the commit all
/// run on the caller's task, so the schedule map needs no locking.
///
/// ```
/// use std::sync::Arc;
/// use std::time::Duration;
///
/// use time::macros::datetime;
/// use utopia_schedule::{BoxError, Cron, Entry, MemoryStore, Options, Row, Scheduler, Source, TestClock};
///
/// /// Every row is a minutely cron.
/// struct Minutely(Vec<&'static str>);
///
/// impl Source for Minutely {
///     type Data = ();
///     type Payload = ();
///
///     async fn snapshot(&self) -> Result<Vec<Row<()>>, BoxError> {
///         Ok(self.0.iter().map(|id| Row::new(*id, "v1", ())).collect())
///     }
///
///     async fn make(&self, _: &Row<()>) -> Result<Entry<()>, BoxError> {
///         Ok(Entry::new(Cron::new("* * * * *")?, ()))
///     }
/// }
///
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// let clock = Arc::new(TestClock::new(datetime!(2026-08-18 03:00:30 UTC)));
/// let mut scheduler = Scheduler::new(Minutely(vec!["fn"]), MemoryStore::new(), clock.clone(), Options::default())?;
///
/// scheduler.reconcile(false).await?;
/// scheduler.tick().await?;
/// scheduler.commit().await?;
///
/// clock.advance(Duration::from_secs(90));
/// let due = scheduler.tick().await?;
/// assert_eq!(due[0].key(), "fn@1787022060.000000");
/// scheduler.commit().await?;
/// # Ok::<(), utopia_schedule::Error>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Scheduler<S: Source, St: Store = MemoryStore, C: Clock = SystemClock> {
    source: S,
    store: St,
    clock: C,
    tick: Duration,
    sync: Duration,
    lead: Duration,
    snapshot: Duration,
    recover: Duration,
    lease: Duration,
    token: String,
    entries: HashMap<String, Registered<S::Payload>>,
    /// Delivered one-shots, id => version, kept so the next snapshot does
    /// not re-add a row whose completion the source has not recorded yet.
    tombstones: HashMap<String, String>,
    pending_covered_until: Option<OffsetDateTime>,
    /// The source read that fed the pending tick.
    pending_synced_until: Option<OffsetDateTime>,
    pending_one_shots: Vec<(String, String)>,
    pending_covered: Vec<(String, String)>,
    /// Cursor for incremental syncs; `None` forces the next sync to be full.
    last_sync_at: Option<OffsetDateTime>,
    /// When the next sync, and the next full one, are due; `None` is at once.
    next_sync_at: Option<OffsetDateTime>,
    next_snapshot_at: Option<OffsetDateTime>,
    metrics: Metrics,
    on_error: Option<OnError<S::Data>>,
}

impl<S: Source, St: Store, C: Clock> Scheduler<S, St, C> {
    /// A scheduler reconciling against `source`, keeping its claim in
    /// `store` (share a [`RedisStore`](crate::RedisStore) between replicas to
    /// elect one dispatcher) and reading time from `clock`.
    ///
    /// Fails with [`Error::Options`] on a tick or sync cadence under
    /// a second, or a lease shorter than two ticks of delivery.
    pub fn new(source: S, store: St, clock: C, options: Options) -> Result<Self, Error> {
        let Options { tick, sync, lead, snapshot, recover, lease, token } = options;
        let snapshot = snapshot.unwrap_or(sync.saturating_mul(30));
        let recover = recover.unwrap_or(Duration::from_secs(300));
        // A tick holds its claim through delivery, to the end of the lead time.
        let delivery = tick.saturating_add(lead);
        let lease = lease.unwrap_or(delivery.saturating_mul(3));

        if tick < Duration::from_secs(1) {
            return Err(Error::Options("Tick interval must be at least 1 second"));
        }
        if sync < Duration::from_secs(1) {
            return Err(Error::Options("Sync cadence must be at least 1 second"));
        }
        if lease < delivery.saturating_mul(2) {
            return Err(Error::Options("A leadership claim must outlive at least two ticks, delivery included"));
        }

        let token = token.unwrap_or_else(|| {
            let mut bytes = [0u8; 8];
            let _ = getrandom::fill(&mut bytes);
            bytes.iter().map(|b| format!("{b:02x}")).collect()
        });

        Ok(Self {
            source,
            store,
            clock,
            tick,
            sync,
            lead,
            snapshot,
            recover,
            lease,
            token,
            entries: HashMap::new(),
            tombstones: HashMap::new(),
            pending_covered_until: None,
            pending_synced_until: None,
            pending_one_shots: Vec::new(),
            pending_covered: Vec::new(),
            last_sync_at: None,
            next_sync_at: None,
            next_snapshot_at: None,
            metrics: Metrics::new(&NoTelemetry),
            on_error: None,
        })
    }

    /// The scheduler, recording its metrics through `telemetry`: the four
    /// golden signals as `schedule.dispatch.delay` and
    /// `schedule.tick.duration` (latency), `schedule.dispatch.total` and
    /// `schedule.entries` (traffic), `schedule.error.total` by `stage`
    /// (errors) and `schedule.lag` (saturation: seconds the window start
    /// trails "now"), plus `schedule.reconcile.duration`.
    pub fn with_telemetry(mut self, telemetry: &dyn Telemetry) -> Self {
        self.metrics = Metrics::new(telemetry);
        self
    }

    /// The scheduler, sending reconciliation failures (a sync that fails, a
    /// row [`Source::make`] rejects) to `handler` so dispatch keeps running
    /// on the last good view; without one those failures are returned. The
    /// handler receives the row `make` rejected, or `None` for a failure no
    /// single row owns.
    pub fn on_error(mut self, handler: impl Fn(&Error, Option<&Row<S::Data>>) + Send + Sync + 'static) -> Self {
        self.on_error = Some(Box::new(handler));
        self
    }

    /// This instance's identity in the claim.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The source.
    pub fn source(&self) -> &S {
        &self.source
    }

    /// The store.
    pub fn store(&self) -> &St {
        &self.store
    }

    /// The clock.
    pub fn clock(&self) -> &C {
        &self.clock
    }

    /// Synchronizes memory with the source: one full snapshot diff (`full`,
    /// the first sync, or a source without a change feed), or one
    /// incremental pass over [`Source::since`].
    ///
    /// A source that fails to list discards the whole batch: a failed sync
    /// never looks like a mass removal. A row [`Source::make`] rejects is
    /// skipped (reported through [`Scheduler::on_error`]) and its previous
    /// entry, if any, stays.
    pub async fn reconcile(&mut self, full: bool) -> Result<(), Error> {
        let started = Instant::now();
        let sync_start = self.now();
        let since = self.last_sync_at.map(|at| earlier(at, SYNC_OVERLAP));

        // A change feed cannot report a hard delete, so only a full snapshot
        // converges removals; incremental syncs fill the gaps between them.
        let changes = match since {
            Some(moment) if !full => self.source.since(moment).await.map_err(Error::Source)?,
            _ => None,
        };
        let full = changes.is_none();
        let feed = match changes {
            Some(changes) => changes,
            None => self.source.snapshot().await.map_err(Error::Source)?,
        };

        // A row listed twice counts once, as it was listed last.
        let last: HashMap<&str, usize> = feed.iter().enumerate().map(|(at, row)| (row.id.as_str(), at)).collect();

        for (at, row) in feed.iter().enumerate() {
            let id = &row.id;
            if last[id.as_str()] != at {
                continue;
            }

            if !row.active {
                self.entries.remove(id);
                self.tombstones.remove(id);
                continue;
            }

            if self.tombstones.get(id).is_some_and(|version| *version == row.version) {
                continue; // a delivered one-shot whose row the source still lists
            }
            self.tombstones.remove(id);

            let existing = self.entries.get(id).map(|entry| entry.version == row.version);
            if existing == Some(true) {
                continue;
            }

            let entry = match self.source.make(row).await {
                Ok(entry) => entry,
                Err(error) => {
                    self.report(Error::Source(error), "make", Some(row))?;
                    continue;
                }
            };

            let cover_from = self.cover_from(row.active_from, since, existing.is_some()).await?;
            self.entries.insert(
                id.clone(),
                Registered { trigger: entry.trigger, payload: entry.payload, version: row.version.clone(), cover_from },
            );
        }

        if full {
            let listed: HashSet<&str> = last.into_keys().collect();
            self.entries.retain(|id, _| listed.contains(id.as_str()));
            self.tombstones.retain(|id, _| listed.contains(id.as_str()));
        }

        self.last_sync_at = Some(sync_start);
        self.metrics.reconcile_duration.record(started.elapsed().as_secs_f64(), &[("full", Value::Bool(full))]);
        Ok(())
    }

    /// Where a freshly made entry's own coverage starts: from the moment it
    /// took effect when nobody who committed the current coverage could have
    /// known about it (it took effect after the source was last read), or
    /// when it replaces a definition this process held; otherwise it rides
    /// the watermark like everything else.
    async fn cover_from(
        &self,
        active_from: Option<OffsetDateTime>,
        since: Option<OffsetDateTime>,
        replaced: bool,
    ) -> Result<Option<OffsetDateTime>, Error> {
        let Some(active_from) = active_from.map(truncated) else {
            return Ok(None);
        };
        if replaced {
            return Ok(Some(active_from));
        }
        let seen = match since {
            Some(since) => Some(since),
            None => self.store.load().await?.and_then(|claim| claim.synced_until),
        };
        Ok(match seen {
            Some(seen) if active_from <= seen => None,
            _ => Some(active_from),
        })
    }

    /// Whether the definition `occurrence` was selected against is still the
    /// one memory holds: `false` once the source disables, deletes or
    /// rewrites it. [`Scheduler::run`] applies this before every hand-over.
    pub fn is_current(&self, occurrence: &Occurrence<S::Payload>) -> bool {
        self.entries.get(&occurrence.id).is_some_and(|entry| entry.version == occurrence.version)
    }

    /// How many schedules are loaded (the `schedule.entries` gauge).
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// Selects every occurrence in the next window, oldest first, after
    /// confirming (or taking) leadership; a follower gets an empty list.
    ///
    /// The window opens at the claimed watermark (clamped to the recovery
    /// ceiling, "now" on the first ever run) and closes at now plus the lead
    /// time; an entry with pending coverage of its own is covered from there
    /// instead, once. The result stays pending until [`Scheduler::commit`];
    /// ticking again without committing selects the same occurrences.
    pub async fn tick(&mut self) -> Result<Vec<Occurrence<S::Payload>>, Error> {
        let started = Instant::now();

        let Some(claim) = self.elect().await? else {
            self.clear_pending();
            return Ok(Vec::new());
        };

        let now = self.now();
        let end = later(now, self.lead);
        let floor = earlier(now, self.recover);
        let start = claim.covered_until.unwrap_or(now).max(floor);

        self.metrics.entries.record(self.entries.len() as i64, &[]);
        self.metrics.lag.record((now - start).as_seconds_f64().max(0.0), &[]);

        if start >= end {
            // Nothing to cover, but committing `start` still initializes the
            // watermark on first run, and never rewinds it when the clock has
            // stepped backwards past the committed edge.
            self.pending_covered_until = Some(start);
            self.pending_synced_until = self.last_sync_at;
            self.pending_one_shots.clear();
            self.pending_covered.clear();
            return Ok(Vec::new());
        }

        let mut occurrences = Vec::new();
        let mut one_shots = Vec::new();
        let mut covered = Vec::new();

        for (id, entry) in &self.entries {
            let entry_start = entry.cover_from.unwrap_or(start).max(floor);
            if entry_start >= end {
                continue;
            }

            let dues = entry.trigger.occurrences_between(entry_start, end);
            let delivered = !dues.is_empty();
            occurrences.extend(dues.into_iter().map(|due| Occurrence {
                id: id.clone(),
                due,
                payload: entry.payload.clone(),
                version: entry.version.clone(),
            }));

            if entry.cover_from.is_some() {
                covered.push((id.clone(), entry.version.clone()));
            }
            if delivered && !entry.trigger.recurring() {
                one_shots.push((id.clone(), entry.version.clone()));
            }
        }

        occurrences.sort_by(|a, b| a.due.cmp(&b.due).then_with(|| a.id.cmp(&b.id)));

        self.pending_covered_until = Some(end);
        self.pending_synced_until = self.last_sync_at;
        self.pending_one_shots = one_shots;
        self.pending_covered = covered;
        self.metrics.tick_duration.record(started.elapsed().as_secs_f64(), &[]);

        Ok(occurrences)
    }

    /// Reconciles if the source's cadence says it is time.
    async fn sync_if_due(&mut self) -> Result<(), Error> {
        let now = self.now();
        if self.next_sync_at.is_some_and(|due| now < due) {
            return Ok(());
        }

        let full = !self.snapshot.is_zero() && self.next_snapshot_at.is_none_or(|due| now >= due);
        if let Err(error) = self.reconcile(full).await {
            self.report(error, "reconcile", None)?;
        }

        self.next_sync_at = Some(later(now, self.sync));
        if full {
            self.next_snapshot_at = Some(later(now, self.snapshot));
        }
        Ok(())
    }

    /// Waits for a delivery moment, still reconciling on the way: sleeping
    /// straight through would leave a cancellation during the wait
    /// unobservable.
    async fn wait(&mut self, until: OffsetDateTime) -> Result<(), Error> {
        loop {
            let now = self.now();
            if now >= until {
                return Ok(());
            }

            self.sync_if_due().await?;

            let to_sync = self.next_sync_at.map_or(Duration::ZERO, |due| span(due - now));
            self.clock.sleep(to_sync.max(Duration::from_millis(1)).min(span(until - now))).await;
        }
    }

    /// Hands a tick's occurrences to `handler` as each falls due: those
    /// sharing a moment together, those already past due immediately and in
    /// order. Waiting is against an absolute target, so a slow handler
    /// cannot push the ones behind it late.
    async fn deliver(
        &mut self,
        occurrences: Vec<Occurrence<S::Payload>>,
        handler: &mut impl AsyncFnMut(Vec<Occurrence<S::Payload>>) -> Result<(), BoxError>,
    ) -> Result<(), Error> {
        // A tick's occurrences arrive oldest first, so those sharing a moment are neighbours.
        let mut occurrences = occurrences.into_iter().peekable();
        while let Some(first) = occurrences.next() {
            let due = first.due;
            let mut batch = vec![first];
            while let Some(next) = occurrences.next_if(|next| next.due == due) {
                batch.push(next);
            }

            if due > self.now() {
                self.wait(due).await?;
            }

            // The wait, or the batches before this one, can have outlived the tick's election.
            if self.elect().await?.is_none() {
                return Ok(());
            }

            batch.retain(|occurrence| self.is_current(occurrence));
            if batch.is_empty() {
                continue;
            }

            // Lateness is measured at hand-over, not after the handler.
            let delay = (self.now() - due).as_seconds_f64().max(0.0);
            let count = batch.len();

            let (handled, held) = {
                let mut handling = pin!(handler(batch));
                tokio::select! {
                    biased;
                    handled = &mut handling => (handled, true),
                    // The new leader sends this window again; what is in flight still settles.
                    () = self.hold() => (handling.await, false),
                }
            };
            if let Err(error) = handled {
                self.metrics.error("dispatch");
                return Err(Error::Handler(error));
            }

            self.metrics.dispatch_total.add(count as i64, &[]);
            for _ in 0..count {
                self.metrics.dispatch_delay.record(delay, &[]);
            }
            if !held {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Renews the claim three times a lease, so a handler slower than the lease keeps it.
    /// Returns once another instance has taken it.
    async fn hold(&mut self) {
        loop {
            self.clock.sleep(self.lease / 3).await;
            match self.renew().await {
                Ok(true) => {}
                Ok(false) => return,
                // The next renewal may succeed, and the commit meets the same store.
                Err(_) => self.metrics.error("lease"),
            }
        }
    }

    /// Extends the claim by a lease; `false` when this instance no longer holds it.
    async fn renew(&mut self) -> Result<bool, Error> {
        match self.store.load().await? {
            Some(claim) if claim.token == self.token => {
                let renewed = Claim { expires_at: later(self.now(), self.lease), ..claim };
                self.store.swap(Some(&self.token), &renewed).await
            }
            _ => Ok(false),
        }
    }

    /// Advances the watermark past the last tick's window, renews the
    /// leadership claim (one compare-and-swap does both) and retires what
    /// the tick consumed. Call it after handling the tick's occurrences;
    /// skipping it on failure is what makes re-delivery work.
    ///
    /// The swap is fenced: if another instance took the claim while the tick
    /// was in flight, nothing is written and the pending tick is dropped
    /// (counted as `schedule.error.total{stage="lease"}`). Returns whether
    /// the watermark advanced.
    pub async fn commit(&mut self) -> Result<bool, Error> {
        let Some(covered_until) = self.pending_covered_until else {
            return Ok(false);
        };

        let expires_at = later(self.now(), self.lease);
        // The read that fed *this* tick, not the newest one; a tick that has
        // not reconciled at all keeps what a predecessor recorded.
        let synced_until = match self.pending_synced_until {
            Some(synced) => Some(synced),
            None => self.store.load().await?.and_then(|claim| claim.synced_until),
        };
        let next = Claim { token: self.token.clone(), expires_at, covered_until: Some(covered_until), synced_until };

        if !self.store.swap(Some(&self.token), &next).await? {
            // Deposed mid-tick: the new leader re-covers this window.
            self.metrics.error("lease");
            self.clear_pending();
            return Ok(false);
        }

        for (id, version) in std::mem::take(&mut self.pending_covered) {
            if let Some(entry) = self.entries.get_mut(&id)
                && entry.version == version
            {
                entry.cover_from = None;
            }
        }

        for (id, version) in std::mem::take(&mut self.pending_one_shots) {
            if self.entries.get(&id).is_some_and(|entry| entry.version == version) {
                self.entries.remove(&id);
            }
            self.tombstones.insert(id, version);
        }

        self.clear_pending();
        Ok(true)
    }

    /// The loop: elect, reconcile on the source's cadence, then tick, dispatch and commit on a
    /// wall-anchored cadence, until `stop` completes. Followers idle and poll for the claim.
    ///
    /// `handler` is called once per due moment in a tick: everything sharing a moment arrives
    /// together, oldest first, and a moment still ahead is held until it arrives. It must return
    /// only once its work has settled, because the window is committed after the last hand-over
    /// returns. An error means "do not commit": the loop returns it ([`Error::Handler`]) and the
    /// whole tick is delivered again on the next run. To run the loop on a spawned task, give it
    /// a handler that owns what it captures (`async move |due| …`). A store that times out or
    /// drops its connection does not end the loop: it counts as
    /// `schedule.error.total{stage="store"}`, the tick goes uncommitted and is delivered again,
    /// and the loop retries a tick later. One still failing more than a lease after its first
    /// error does: the loop returns the error. The turn that met the first error does not count,
    /// since it may have spent longer than a lease in the handler.
    ///
    /// `stop` is the shutdown signal: any future that completes with `()`, such as a
    /// cancellation token's, a `Notify`'s, or `async { tokio::signal::ctrl_c().await.ok(); }`
    /// ([`std::future::pending`] for none). It is honoured between ticks, never in the
    /// middle of one: a tick in flight is delivered and committed first. One that has already
    /// completed returns without ticking. The claim is released however the loop ends, so a
    /// standby takes over at once; dropping the future instead leaves the claim to expire with
    /// its lease.
    pub async fn run(
        &mut self,
        mut handler: impl AsyncFnMut(Vec<Occurrence<S::Payload>>) -> Result<(), BoxError>,
        stop: impl Future<Output = ()>,
    ) -> Result<(), Error> {
        let result = self.run_loop(&mut handler, pin!(stop)).await;
        let released = self.release().await;
        released.and(result)
    }

    async fn run_loop(
        &mut self,
        handler: &mut impl AsyncFnMut(Vec<Occurrence<S::Payload>>) -> Result<(), BoxError>,
        mut stop: Pin<&mut impl Future<Output = ()>>,
    ) -> Result<(), Error> {
        let mut pause = Duration::ZERO;
        // How long the store has been failing, from its first error on: the pauses and the turns
        // since, so neither a stepping wall clock nor a slow command stretches the limit.
        let mut outage: Option<Duration> = None;
        loop {
            // Stopping wins over a pause that has also run out.
            tokio::select! {
                biased;
                () = &mut stop => return Ok(()),
                () = self.clock.sleep(pause) => {}
            }

            let started = Instant::now();
            match self.turn(handler).await {
                Ok(true) => outage = None,
                Ok(false) => {
                    outage = None;
                    pause = self.tick;
                    continue;
                }
                // A store that cannot be reached is an outage to ride out, not a reason to stop:
                // the window stays uncommitted and is delivered again, and the lease fences
                // whichever instance leads once the store answers. More than a lease after the
                // first error it is returned: a timeout does not make the connection reopen, so
                // one that has gone silent would fail every retry.
                Err(Error::Redis(error))
                    if error.is_io_error()
                        || error.is_connection_dropped()
                        || error.is_connection_refusal()
                        || error.is_timeout() =>
                {
                    self.metrics.error("store");
                    self.clear_pending();
                    let failing = outage.map_or(Duration::ZERO, |outage| outage + pause + started.elapsed());
                    if failing > self.lease {
                        return Err(Error::Redis(error));
                    }
                    outage = Some(failing);
                    pause = self.tick;
                    continue;
                }
                Err(error) => return Err(error),
            }

            // Pause to the next tick boundary of the wall clock, not for a tick from here.
            let tick = self.tick.as_nanos() as i128;
            let mut ahead = tick - self.now().unix_timestamp_nanos().rem_euclid(tick);
            if ahead < 1_000_000 {
                ahead += tick;
            }
            pause = Duration::from_nanos(u64::try_from(ahead).unwrap_or(u64::MAX));
        }
    }

    /// One turn of the loop as leader: reconcile if due, then tick, deliver and commit. `false`
    /// when this instance does not lead, or has nothing loaded to tick against yet.
    async fn turn(
        &mut self,
        handler: &mut impl AsyncFnMut(Vec<Occurrence<S::Payload>>) -> Result<(), BoxError>,
    ) -> Result<bool, Error> {
        if self.elect().await?.is_none() {
            return Ok(false);
        }

        self.sync_if_due().await?;

        // With nothing loaded yet, a tick would find nothing due and commit the window as
        // covered: every run in it would be lost. The first load that succeeds catches up.
        if self.last_sync_at.is_none() {
            self.next_sync_at = None;
            return Ok(false);
        }

        let occurrences = self.tick().await?;
        self.deliver(occurrences, handler).await?;
        self.commit().await?;
        Ok(true)
    }

    /// Confirms or takes leadership: the current claim when this instance
    /// holds it (or just took it), `None` when another holder's claim is
    /// still live.
    async fn elect(&mut self) -> Result<Option<Claim>, Error> {
        let claim = self.store.load().await?;
        let now = self.now();
        let expires_at = later(now, self.lease);

        let (expected, covered_until, synced_until) = match claim {
            Some(claim) if claim.token == self.token => {
                // Renew before the tick, not only at commit, so the lease
                // covers the dispatch ahead; half a lease of slack keeps this
                // to one extra write per lease.
                if claim.expires_at - now >= self.lease / 2 {
                    return Ok(Some(claim));
                }
                let renewed = Claim { expires_at, ..claim };
                if self.store.swap(Some(&self.token), &renewed).await? {
                    return Ok(Some(renewed));
                }
                self.clear_pending();
                return Ok(None); // lost the claim between load and swap
            }
            Some(claim) => {
                if claim.expires_at > now {
                    return Ok(None); // another instance leads
                }
                // Coverage, and how much of the source produced it, carry
                // over from the predecessor.
                (Some(claim.token), claim.covered_until, claim.synced_until)
            }
            None => (None, None, None),
        };

        let next = Claim { token: self.token.clone(), expires_at, covered_until, synced_until };
        if !self.store.swap(expected.as_deref(), &next).await? {
            return Ok(None); // lost the takeover race
        }

        // A tick left pending from before losing leadership must never commit
        // after re-acquiring: its window predates the successor's coverage.
        self.clear_pending();
        Ok(Some(next))
    }

    /// An empty, expired claim keeps the watermark and frees the lease.
    async fn release(&mut self) -> Result<(), Error> {
        let Some(claim) = self.store.load().await? else {
            return Ok(());
        };
        if claim.token != self.token {
            return Ok(());
        }
        let released = Claim { token: String::new(), expires_at: OffsetDateTime::UNIX_EPOCH, ..claim };
        self.store.swap(Some(&self.token), &released).await?;
        self.clear_pending();
        Ok(())
    }

    /// The clock's moment, at the precision a store keeps.
    fn now(&self) -> OffsetDateTime {
        truncated(self.clock.now())
    }

    fn clear_pending(&mut self) {
        self.pending_covered_until = None;
        self.pending_synced_until = None;
        self.pending_one_shots.clear();
        self.pending_covered.clear();
    }

    /// Counts a failure, then hands it to the `on_error` handler, or returns
    /// it when there is none.
    fn report(&self, error: Error, stage: &'static str, row: Option<&Row<S::Data>>) -> Result<(), Error> {
        self.metrics.error(stage);
        match &self.on_error {
            Some(handler) => {
                handler(&error, row);
                Ok(())
            }
            None => Err(error),
        }
    }
}
