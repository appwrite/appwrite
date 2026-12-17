//! Adaptive concurrency and prefetch control for [`Worker::consume`](crate::Worker::consume).
//!
//! ## Concurrency
//!
//! Combines TCP slow start, a median-window latency-gradient controller with epoch-gated,
//! jittered BBR/Envoy-style `ProbeRTT` baseline refreshes, wave-scoped multiplicative backoff on
//! [`Failure::Retry`](crate::Failure::Retry), and a local Tokio scheduling-lag brake:
//!
//! - **Slow start:** starting from `min`, each healthy saturated window doubles `limit` until
//!   reaching `max` or hitting the first congestion signal (`gradient < 1.0`, `Failure::Retry`,
//!   or runtime lag), then switches permanently to `+1/window` additive probing. While in slow
//!   start, lower RTT samples snap `long_rtt` downward rapidly so a cold-start connection spike
//!   in window 1 cannot mask a downstream bottleneck.
//! - **Symmetric `long_rtt` + epoch-gated `ProbeRTT`:** `long_rtt` tracks symmetrically with
//!   ratio clamping (`[prev / 1.5, prev * 1.5]`) so normal variance and modest slowdowns do not
//!   cause a one-way ratchet collapse. Every `16..=24` steady-state windows (jittered per pod so
//!   replicas do not dip in lockstep), `ProbeRTT` dips concurrency to `0.5 * limit`, **drains**
//!   until active concurrency is `<= dipped_limit`, opens a fresh `probe_epoch`, and samples only
//!   completions that started in that epoch so pre-dip congested handlers never pollute the
//!   baseline refresh.
//! - **Errors:** [`Failure::Permanent`](crate::Failure::Permanent) is ignored completely;
//!   [`Failure::Retry`](crate::Failure::Retry) applies multiplicative backoff with a cooldown
//!   sized to the full in-flight wave (`in_flight.max(limit)`), suppresses duplicate gradient
//!   shrinkage in the same window, and does not update `long_rtt` during failure windows.
//!
//! ## Prefetch
//!
//! When [`Prefetch::Adaptive`] is selected, prefetch is sized by Little's Law across one broker
//! fetch round trip: `round(2 * limit * broker_rtt / handler_rtt)` (the factor of 2 matches
//! `consume`'s half-buffer refill threshold), capped by `limit` and a graceful-shutdown drain
//! budget, and reset to `0` whenever a pull ends short or trickles in over longer than
//! `MAX_BROKER_RTT` while unsaturated. `broker_rtt` is updated via EWMA only on already-backlogged
//! pulls below `MAX_BROKER_RTT` so empty-queue waits, Redis maintenance sweeps, and
//! `maxAckPending` backpressure stalls cannot poison it.

use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::Failure;

/// Lower floor applied to latency samples when computing gradients, preventing sub-millisecond
/// scheduler noise (or zero-duration handlers) from producing extreme ratios.
const RTT_FLOOR_SECS: f64 = 0.001;

/// Jitter tolerance above `long_rtt` before treating higher latency as queueing.
/// Also sets the steady-state cushion above exact bottleneck capacity (~15%).
const RTT_TOLERANCE: f64 = 1.15;

/// EWMA weight applied when shrinking toward `limit * gradient`.
const BACKOFF_SMOOTHING: f64 = 0.50;

/// Minimum gradient clamp per window (limits a single noisy window to at most halving the target).
const MIN_GRADIENT: f64 = 0.50;

/// Two-sided symmetric EWMA weight for `long_rtt` in steady state so unbiased latency noise stays
/// centered on the true median rather than ratcheting downward, while keeping upward creep
/// between `ProbeRTT` dips tiny.
const LONG_RTT_ALPHA: f64 = 0.02;

/// Symmetric ratio clamp applied to steady-state `long_rtt` updates (`[prev / 1.5, prev * 1.5]`),
/// preventing skewed/bimodal spikes from biasing the baseline in either direction.
const LONG_RTT_RATIO_CLAMP: f64 = 1.5;

/// Faster downward snap during `slow_start` so a cold-start spike in window 1 does not mask a
/// bottleneck as concurrency doubles.
const LONG_RTT_ALPHA_DOWN_SLOW_START: f64 = 0.75;

/// Symmetric weight used when a `ProbeRTT` window refreshes unloaded latency (pulls down on
/// bottleneck drift and pulls up on genuine slowdowns without biasing noisy workloads).
const LONG_RTT_ALPHA_PROBE: f64 = 0.35;

/// Faster upward re-baselining when already at `min` (unloaded) after a large permanent slowdown.
const LONG_RTT_ALPHA_UP_AT_MIN: f64 = 0.25;

/// Jittered range of steady-state windows between single-window BBR/Envoy-style `ProbeRTT` dips
/// so replicas do not synchronize their concurrency dips.
const PROBE_RTT_MIN_INTERVAL: usize = 16;
const PROBE_RTT_MAX_INTERVAL: usize = 24;

/// Fraction of `limit` used during a single-window `ProbeRTT` measurement.
const PROBE_RTT_FACTOR: f64 = 0.50;

/// Multiplicative backoff applied on [`Failure::Retry`](crate::Failure::Retry) (at most once per
/// in-flight wave).
const RETRY_BACKOFF: f64 = 0.80;

/// Tokio timer scheduling lag above which growth is frozen for the current window.
pub(crate) const LAG_FREEZE: Duration = Duration::from_millis(20);

/// Tokio timer scheduling lag above which concurrency also backs off (at most once per wave).
const LAG_BACKOFF_THRESHOLD: Duration = Duration::from_millis(50);

/// Multiplicative backoff applied on severe runtime scheduling lag.
const LAG_BACKOFF: f64 = 0.85;

/// How often the consume loop checks Tokio scheduling lag while handlers are running.
pub(crate) const LAG_TICK: Duration = Duration::from_millis(25);

/// How often the consume loop polls Linux cgroup memory working-set usage while work is held.
pub(crate) const MEMORY_TICK: Duration = Duration::from_secs(1);

/// Working-set memory ratio (`(current - inactive_file) / max`) above which `slow_start` exits
/// so memory-heavy workers probe gently (+1/window) rather than doubling into an OOMKill.
const MEMORY_SLOW_START_CAP_RATIO: f64 = 0.50;

/// Working-set memory ratio above which concurrency growth is frozen (level-triggered until
/// memory drops below this threshold).
const MEMORY_FREEZE_RATIO: f64 = 0.75;

/// Working-set memory ratio above which concurrency backs off multiplicatively.
const MEMORY_BACKOFF_RATIO: f64 = 0.85;

/// Multiplicative backoff applied per `MEMORY_TICK` while working-set memory exceeds
/// `MEMORY_BACKOFF_RATIO`.
const MEMORY_BACKOFF: f64 = 0.85;

/// Bounds on completions per evaluation window. At least 3 so a single outlier never moves the
/// median; capped at 16 so large limits react within a fraction of a wave.
const MIN_WINDOW: usize = 3;
const MAX_WINDOW: usize = 16;

/// Initial prior for in-cluster broker fetch RTT before backlogged pulls measure it.
const DEFAULT_BROKER_RTT_SECS: f64 = 0.002;

/// Upper bound on plausible broker fetch RTT samples. Anything slower than this is almost
/// certainly an empty-queue publisher wait, Redis `maintain()` sweep, or `maxAckPending` stall.
const MAX_BROKER_RTT: Duration = Duration::from_millis(100);

/// Minimum handler RTT floor used in the prefetch ratio (50 µs) so sub-millisecond handlers still
/// scale prefetch properly without dividing by zero.
const PREFETCH_HANDLER_FLOOR_SECS: f64 = 0.000_05;

/// Maximum extra graceful-shutdown drain time prefetched messages may add (`prefetch *
/// handler_rtt / limit <= MAX_PREFETCH_DRAIN_SECS`).
const MAX_PREFETCH_DRAIN_SECS: f64 = 2.0;

/// EWMA weights for tracking broker fetch RTT (min-biased so occasional stalls do not inflate it).
const BROKER_RTT_ALPHA_DOWN: f64 = 0.25;
const BROKER_RTT_ALPHA_UP: f64 = 0.10;

/// Minimum measured backlogged pulls before publishing `broker_rtt_secs` in a broker hint.
const BROKER_RTT_MIN_SAMPLES: usize = 2;

/// EWMA weight for tracking handler duration in adaptive prefetch.
const PREFETCH_HANDLER_ALPHA: f64 = 0.15;

/// Fraction of a broker-hinted steady-state limit a fresh worker starts at. Conservative enough
/// to limit overshoot during a KEDA scale-up or slower code deploy while avoiding a cold start
/// from `min`.
const WARM_START_FACTOR: f64 = 0.50;

/// Current on-wire schema version for [`Hint`].
pub(crate) const HINT_VERSION: u8 = 1;

/// How long a published warm-start hint stays valid in the broker (Redis `EX` / NATS KV `max_age`).
pub(crate) const HINT_TTL: Duration = Duration::from_secs(300);

/// How often an active adaptive worker refreshes the broker hint.
pub(crate) const HINT_INTERVAL: Duration = Duration::from_secs(10);

/// Shorter backoff after a transient `put()` failure against an already-initialized KV bucket.
pub(crate) const HINT_PUT_RETRY_BACKOFF: Duration = Duration::from_secs(30);

/// Upper bound on how long a best-effort hint read or write may wait on the broker.
pub(crate) const HINT_IO_TIMEOUT: Duration = Duration::from_millis(500);

/// Ephemeral warm-start state shared across replicas of a queue via the broker.
///
/// Both `limit` and `long_rtt_secs` are persisted together so a fresh worker knows the unloaded
/// baseline latency immediately and never mistakes congested latency for its baseline.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Hint {
    pub(crate) version: u8,
    pub(crate) limit: f64,
    pub(crate) long_rtt_secs: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) broker_rtt_secs: Option<f64>,
}

impl Hint {
    pub(crate) fn is_valid(&self) -> bool {
        self.version == HINT_VERSION
            && self.limit.is_finite()
            && self.limit >= 1.0
            && self.long_rtt_secs.is_finite()
            && self.long_rtt_secs > 0.0
            && self
                .broker_rtt_secs
                .is_none_or(|rtt| rtt.is_finite() && rtt > 0.0 && rtt <= MAX_BROKER_RTT.as_secs_f64())
    }
}

/// How many handler calls [`Worker::consume`](crate::Worker::consume) runs at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Concurrency {
    /// Run at most this many handler calls at once (clamped to at least 1).
    Fixed(usize),
    /// Adjust concurrency between `min` and `max` from handler latency, [`Failure::Retry`]
    /// outcomes, local Tokio scheduling lag, and Linux cgroup working-set memory pressure.
    ///
    /// Best for queues hitting shared downstream bottlenecks (databases, caches, internal APIs,
    /// single providers). Starts at `min` (or `0.5 * hint.limit` when broker hints are enabled
    /// and a valid hint is present) and never exceeds `max` (if `min > max`, `min` is clamped
    /// down to `max`).
    Adaptive { min: usize, max: usize },
    /// Adjust concurrency between `min` and `max` from local Tokio scheduling lag, Linux cgroup
    /// working-set memory pressure, and [`Failure::Retry`] outcomes — without backing off on
    /// handler latency.
    ///
    /// Best for multi-tenant fan-out or highly heterogeneous queues (e.g. webhooks to arbitrary
    /// customer URLs, bimodal cache-hit/miss jobs, or variable-size deletes) where latency
    /// reflects per-job size or slow unrelated peers rather than a shared bottleneck.
    ResourceBounded { min: usize, max: usize },
}

/// How many messages [`Worker::consume`](crate::Worker::consume) buffers ahead of the running
/// handler calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prefetch {
    /// Hold up to this many messages ahead of running calls (`0` disables prefetching).
    Fixed(usize),
    /// Size the prefetch buffer automatically from active concurrency, handler duration, and
    /// observed broker fetch RTT, bounded by active concurrency and a graceful-shutdown drain
    /// budget, and dropping to `0` when the queue drains.
    Adaptive,
}

/// Internal concurrency and prefetch controller owned by a single
/// [`Worker::consume`](crate::Worker::consume) loop.
pub(crate) struct Controller {
    concurrency: ConcurrencyMode,
    prefetch: PrefetchMode,
}

enum ConcurrencyMode {
    Fixed(usize),
    Adaptive(AdaptiveConcurrency),
}

enum PrefetchMode {
    Fixed(usize),
    Adaptive(AdaptivePrefetch),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProbeState {
    Idle,
    /// Dipped concurrency waiting for pre-dip in-flight handlers to drain down to
    /// `<= effective_limit()` before starting the measurement epoch.
    Draining,
    /// Measuring unloaded latency strictly from handlers that acquired their slot in
    /// `probe_epoch` (after draining completed).
    Sampling,
}

struct AdaptiveConcurrency {
    min: usize,
    max: usize,
    /// When `true` (`Concurrency::Adaptive`), apply latency-gradient backoff and `ProbeRTT`.
    /// When `false` (`Concurrency::ResourceBounded`), scale purely on local CPU lag, cgroup
    /// memory pressure, and `Failure::Retry`.
    latency_control: bool,
    limit: f64,
    /// Doubles `limit` each healthy saturated window until reaching `max`, crossing 50% cgroup
    /// memory, or hitting the first congestion signal.
    slow_start: bool,
    long_rtt: Option<f64>,
    /// Latest observed container working-set memory ratio (`0.0..=1.0+`), level-triggered across
    /// windows so fast queues do not resume growing between 1 s cgroup polls.
    memory_ratio: f64,
    /// Counts steady-state windows at `limit > min` until the next `ProbeRTT` dip.
    windows_since_probe: usize,
    /// Jittered window interval for the next `ProbeRTT` dip.
    probe_interval: usize,
    probe_state: ProbeState,
    /// Monotonic epoch incremented each time `ProbeRTT` finishes draining and begins sampling.
    probe_epoch: u64,
    /// If warm-started from a broker hint (`0.5 * target`), healthy `+1` probing below `target`
    /// does not mark `hint_dirty` so slow-handler rolling deploys do not cause geometric decay.
    /// Cleared once `limit >= target` or on any congestion/retry/lag/memory backoff.
    warm_start_target: Option<f64>,
    /// Set once a saturated window (above `warm_start_target`) or backoff updates state; cleared
    /// when a hint is published so idle pods do not refresh dead TTLs.
    hint_dirty: bool,
    samples: Vec<f64>,
    window_retries: usize,
    window_saturated: bool,
    window_had_retry: bool,
    window_had_lag: bool,
    /// Remaining completions before another `Failure::Retry` may apply multiplicative backoff,
    /// sized to the full in-flight wave so one simultaneous failure wave backs off once.
    retry_cooldown: usize,
    /// Remaining completions before another severe lag event may apply multiplicative backoff.
    lag_cooldown: usize,
}

struct AdaptivePrefetch {
    broker_rtt: f64,
    broker_rtt_samples: usize,
    handler_rtt: Option<f64>,
    backlogged: bool,
}

fn next_probe_interval(salt: u64) -> usize {
    let span = (PROBE_RTT_MAX_INTERVAL - PROBE_RTT_MIN_INTERVAL + 1) as u64;
    PROBE_RTT_MIN_INTERVAL + (RandomState::new().hash_one(salt) % span) as usize
}

impl Controller {
    pub(crate) fn new(concurrency: Concurrency, prefetch: Prefetch) -> Self {
        let concurrency = match concurrency {
            Concurrency::Fixed(n) => ConcurrencyMode::Fixed(n.max(1)),
            Concurrency::Adaptive { min, max } | Concurrency::ResourceBounded { min, max } => {
                let latency_control = matches!(concurrency, Concurrency::Adaptive { .. });
                // Never exceed the caller's `max`: clamp `min` down to `max` if inverted.
                let max = max.max(1);
                let min = min.clamp(1, max);
                if min == max {
                    ConcurrencyMode::Fixed(min)
                } else {
                    ConcurrencyMode::Adaptive(AdaptiveConcurrency {
                        min,
                        max,
                        latency_control,
                        limit: min as f64,
                        slow_start: true,
                        long_rtt: None,
                        memory_ratio: 0.0,
                        windows_since_probe: 0,
                        probe_interval: next_probe_interval(0),
                        probe_state: ProbeState::Idle,
                        probe_epoch: 0,
                        warm_start_target: None,
                        hint_dirty: false,
                        samples: Vec::with_capacity(MAX_WINDOW),
                        window_retries: 0,
                        window_saturated: false,
                        window_had_retry: false,
                        window_had_lag: false,
                        retry_cooldown: 0,
                        lag_cooldown: 0,
                    })
                }
            }
        };
        let prefetch = match prefetch {
            Prefetch::Fixed(n) => PrefetchMode::Fixed(n),
            Prefetch::Adaptive => PrefetchMode::Adaptive(AdaptivePrefetch {
                broker_rtt: DEFAULT_BROKER_RTT_SECS,
                broker_rtt_samples: 0,
                handler_rtt: None,
                backlogged: false,
            }),
        };
        Self { concurrency, prefetch }
    }

    pub(crate) fn is_adaptive_concurrency(&self) -> bool {
        matches!(self.concurrency, ConcurrencyMode::Adaptive(_))
    }

    /// Current integer concurrency ceiling (always in `[min, max]`, at least 1).
    pub(crate) fn limit(&self) -> usize {
        match &self.concurrency {
            ConcurrencyMode::Fixed(n) => *n,
            ConcurrencyMode::Adaptive(state) => state.effective_limit(),
        }
    }

    /// Current probe epoch tagged onto handlers when they acquire a concurrency slot.
    pub(crate) fn probe_epoch(&self) -> u64 {
        match &self.concurrency {
            ConcurrencyMode::Fixed(_) => 0,
            ConcurrencyMode::Adaptive(state) => state.probe_epoch,
        }
    }

    /// Current prefetch buffer target.
    pub(crate) fn prefetch(&self) -> usize {
        let limit = self.limit();
        match &self.prefetch {
            PrefetchMode::Fixed(n) => *n,
            PrefetchMode::Adaptive(state) => state.prefetch(limit),
        }
    }

    /// Record one completed handler call.
    ///
    /// - `in_flight`: active handlers running during this call (excluding waiting/settling).
    /// - `started_epoch`: `probe_epoch()` when this call acquired its concurrency slot.
    /// - `running_now`: active handlers still running right now (used to detect `ProbeRTT` drain).
    pub(crate) fn on_complete(
        &mut self,
        duration: Duration,
        in_flight: usize,
        started_epoch: u64,
        running_now: usize,
        result: Result<(), Failure>,
    ) {
        if let ConcurrencyMode::Adaptive(state) = &mut self.concurrency {
            state.on_complete(duration, in_flight, started_epoch, running_now, result);
        }
        if let PrefetchMode::Adaptive(state) = &mut self.prefetch
            && result.is_ok()
        {
            state.on_handler_duration(duration);
        }
    }

    /// Record one completed broker pull request.
    ///
    /// `received` includes broker-delivered messages that were parked (poison/spare) so they do
    /// not falsely signal an empty queue. `first_delivery` is elapsed time from polling the pull
    /// until the first message arrived; `total_elapsed` is the full pull lifetime.
    pub(crate) fn on_pull_complete(
        &mut self,
        requested: usize,
        received: usize,
        first_delivery: Option<Duration>,
        total_elapsed: Duration,
        saturated: bool,
    ) {
        if let PrefetchMode::Adaptive(state) = &mut self.prefetch {
            state.on_pull_complete(requested, received, first_delivery, total_elapsed, saturated);
        }
    }

    /// Seed the controller from a broker warm-start hint before consuming begins.
    ///
    /// Starts at `WARM_START_FACTOR * hint.limit` with `slow_start` disabled so a rolling deploy
    /// or KEDA scale-up starts warm without doubling past a shared bottleneck.
    pub(crate) fn apply_hint(&mut self, hint: Hint) {
        if !hint.is_valid() {
            return;
        }
        if let ConcurrencyMode::Adaptive(state) = &mut self.concurrency {
            let target = hint.limit.clamp(state.min as f64, state.max as f64);
            state.limit = (hint.limit * WARM_START_FACTOR).clamp(state.min as f64, state.max as f64);
            state.long_rtt = Some(hint.long_rtt_secs.max(RTT_FLOOR_SECS));
            state.slow_start = false;
            state.warm_start_target = Some(target);
            state.hint_dirty = false;
        }
        if let PrefetchMode::Adaptive(state) = &mut self.prefetch
            && let Some(broker_rtt) = hint.broker_rtt_secs
        {
            state.broker_rtt = broker_rtt.max(PREFETCH_HANDLER_FLOOR_SECS);
            state.broker_rtt_samples = BROKER_RTT_MIN_SAMPLES;
        }
    }

    /// Returns a fresh hint to publish to the broker if this adaptive worker has evaluated a
    /// saturated window (past any warm-start ramp) or experienced congestion/retry backoff since
    /// the last publish.
    pub(crate) fn take_hint(&mut self) -> Option<Hint> {
        let ConcurrencyMode::Adaptive(state) = &mut self.concurrency else {
            return None;
        };
        if !state.hint_dirty {
            return None;
        }
        let long_rtt_secs = state.long_rtt?;
        state.hint_dirty = false;
        let broker_rtt_secs = match &self.prefetch {
            PrefetchMode::Adaptive(prefetch) if prefetch.broker_rtt_samples >= BROKER_RTT_MIN_SAMPLES => {
                Some(prefetch.broker_rtt)
            }
            _ => None,
        };
        Some(Hint { version: HINT_VERSION, limit: state.limit, long_rtt_secs, broker_rtt_secs })
    }

    /// Record observed Tokio scheduling lag (`actual_wakeup - scheduled_wakeup`).
    pub(crate) fn on_runtime_lag(&mut self, lag: Duration) {
        if let ConcurrencyMode::Adaptive(state) = &mut self.concurrency {
            state.on_runtime_lag(lag);
        }
    }

    /// Record observed container working-set memory ratio (`working_set / memory_limit`).
    pub(crate) fn on_memory_pressure(&mut self, ratio: f64) {
        if let ConcurrencyMode::Adaptive(state) = &mut self.concurrency {
            state.on_memory_pressure(ratio);
        }
    }
}

impl AdaptiveConcurrency {
    fn base_limit(&self) -> usize {
        (self.limit.floor() as usize).clamp(self.min, self.max)
    }

    fn effective_limit(&self) -> usize {
        if self.probe_state != ProbeState::Idle {
            ((self.limit * PROBE_RTT_FACTOR).floor() as usize).clamp(self.min, self.max)
        } else {
            self.base_limit()
        }
    }

    fn window_size(&self) -> usize {
        self.effective_limit().clamp(MIN_WINDOW, MAX_WINDOW)
    }

    fn on_runtime_lag(&mut self, lag: Duration) {
        if lag < LAG_FREEZE {
            return;
        }
        self.slow_start = false;
        self.probe_state = ProbeState::Idle;
        self.window_had_lag = true;
        if lag >= LAG_BACKOFF_THRESHOLD && self.lag_cooldown == 0 {
            self.lag_cooldown = self.base_limit().max(MIN_WINDOW);
            self.limit = (self.limit * LAG_BACKOFF).max(self.min as f64);
            self.warm_start_target = None;
            self.hint_dirty = true;
        }
    }

    fn on_memory_pressure(&mut self, ratio: f64) {
        if !ratio.is_finite() || ratio < 0.0 {
            return;
        }
        self.memory_ratio = ratio;
        if ratio >= MEMORY_SLOW_START_CAP_RATIO {
            self.slow_start = false;
        }
        if ratio >= MEMORY_FREEZE_RATIO {
            self.probe_state = ProbeState::Idle;
        }
        if ratio >= MEMORY_BACKOFF_RATIO {
            self.limit = (self.limit * MEMORY_BACKOFF).max(self.min as f64);
            self.warm_start_target = None;
            self.hint_dirty = true;
        }
    }

    fn on_complete(
        &mut self,
        duration: Duration,
        in_flight: usize,
        started_epoch: u64,
        running_now: usize,
        result: Result<(), Failure>,
    ) {
        match result {
            Ok(()) => {
                self.retry_cooldown = self.retry_cooldown.saturating_sub(1);
                self.lag_cooldown = self.lag_cooldown.saturating_sub(1);

                match self.probe_state {
                    ProbeState::Draining => {
                        // Discard pre-dip completions until active concurrency actually drains
                        // down to `<= effective_limit()`, then start a fresh sampling epoch.
                        if running_now <= self.effective_limit() {
                            self.probe_state = ProbeState::Sampling;
                            self.probe_epoch = self.probe_epoch.wrapping_add(1);
                            self.samples.clear();
                            self.window_retries = 0;
                        }
                        return;
                    }
                    ProbeState::Sampling => {
                        // Only accept samples from handlers that started after draining finished.
                        if started_epoch != self.probe_epoch {
                            return;
                        }
                        self.samples.push(duration.as_secs_f64().max(RTT_FLOOR_SECS));
                    }
                    ProbeState::Idle => {
                        if in_flight >= self.effective_limit() {
                            self.window_saturated = true;
                        }
                        self.samples.push(duration.as_secs_f64().max(RTT_FLOOR_SECS));
                    }
                }
            }
            Err(Failure::Permanent) => {
                // Bad input / terminal failure: neither a congestion signal nor a healthy latency
                // sample.
                return;
            }
            Err(Failure::Retry) => {
                self.slow_start = false;
                self.probe_state = ProbeState::Idle;
                self.window_retries += 1;
                self.window_had_retry = true;
                self.lag_cooldown = self.lag_cooldown.saturating_sub(1);
                if self.retry_cooldown == 0 {
                    // Size cooldown to the full in-flight wave so one simultaneous failure wave at
                    // high concurrency (e.g. 64 in flight) backs off once, not multiple times.
                    self.retry_cooldown = in_flight.max(self.base_limit()).max(MIN_WINDOW);
                    self.limit = (self.limit * RETRY_BACKOFF).max(self.min as f64);
                    self.warm_start_target = None;
                    self.hint_dirty = true;
                } else {
                    self.retry_cooldown -= 1;
                }
            }
        }

        if self.samples.len() + self.window_retries >= self.window_size() {
            self.evaluate_window(running_now);
        }
    }

    fn evaluate_window(&mut self, running_now: usize) {
        let was_probing = self.probe_state == ProbeState::Sampling;
        if was_probing {
            self.probe_state = ProbeState::Idle;
        }

        // Only update `long_rtt` and evaluate gradients on clean windows with enough samples to
        // preserve median outlier resistance and keep failure waves from corrupting the baseline.
        if !self.window_had_retry && self.samples.len() >= MIN_WINDOW {
            let sample_rtt = median(&mut self.samples);
            let long_rtt = match self.long_rtt {
                None => {
                    self.long_rtt = Some(sample_rtt);
                    sample_rtt
                }
                Some(prev) => {
                    let updated = if was_probing {
                        // Unbiased ProbeRTT refresh from genuinely dipped concurrency.
                        let clamped = sample_rtt.clamp(prev / LONG_RTT_RATIO_CLAMP, prev * LONG_RTT_RATIO_CLAMP);
                        prev * (1.0 - LONG_RTT_ALPHA_PROBE) + clamped * LONG_RTT_ALPHA_PROBE
                    } else if self.slow_start && sample_rtt < prev {
                        // Fast unclamped snap downward during slow start kills cold-start spikes.
                        prev * (1.0 - LONG_RTT_ALPHA_DOWN_SLOW_START) + sample_rtt * LONG_RTT_ALPHA_DOWN_SLOW_START
                    } else {
                        let alpha = if sample_rtt > prev && self.base_limit() <= self.min {
                            LONG_RTT_ALPHA_UP_AT_MIN
                        } else {
                            LONG_RTT_ALPHA
                        };
                        let clamped = sample_rtt.clamp(prev / LONG_RTT_RATIO_CLAMP, prev * LONG_RTT_RATIO_CLAMP);
                        prev * (1.0 - alpha) + clamped * alpha
                    };
                    self.long_rtt = Some(updated);
                    if self.slow_start || was_probing { updated } else { prev }
                }
            };

            if was_probing {
                // ProbeRTT exists only to refresh `long_rtt`; resume previous `limit` without
                // shrinking or probing from the dipped concurrency.
                self.windows_since_probe = 0;
                self.probe_interval = next_probe_interval(self.probe_epoch);
            } else {
                let gradient = if self.latency_control {
                    (RTT_TOLERANCE * long_rtt / sample_rtt).clamp(MIN_GRADIENT, 1.0)
                } else {
                    1.0
                };
                if gradient < 1.0 {
                    // Queueing detected: exit slow start and smoothly converge toward `limit *
                    // gradient`.
                    self.slow_start = false;
                    let target = self.limit * gradient;
                    self.limit = (self.limit * (1.0 - BACKOFF_SMOOTHING) + target * BACKOFF_SMOOTHING)
                        .clamp(self.min as f64, self.max as f64);
                    self.warm_start_target = None;
                    self.hint_dirty = true;
                } else if self.window_saturated && !self.window_had_lag && self.memory_ratio < MEMORY_FREEZE_RATIO {
                    if self.slow_start {
                        self.limit = (self.limit * 2.0).min(self.max as f64);
                        if self.limit >= self.max as f64 {
                            // Exit slow start at `max` so ProbeRTT activates and the 0.75x
                            // slow-start downward snap is disarmed.
                            self.slow_start = false;
                        }
                    } else {
                        self.limit = (self.limit + 1.0).min(self.max as f64);
                    }
                    // Suppress hint writes while still climbing back up from a conservative warm
                    // start (`0.5 * hint`), preventing slow-handler rolling deploys from decaying
                    // the shared hint downward.
                    match self.warm_start_target {
                        Some(target) if self.limit < target => {}
                        Some(_) => {
                            self.warm_start_target = None;
                            self.hint_dirty = true;
                        }
                        None => self.hint_dirty = true,
                    }
                }

                // Periodically dip concurrency to refresh unloaded latency and kill upward drift.
                if self.latency_control
                    && !self.slow_start
                    && self.base_limit() > self.min
                    && self.window_saturated
                    && self.memory_ratio < MEMORY_FREEZE_RATIO
                {
                    self.windows_since_probe += 1;
                    if self.windows_since_probe >= self.probe_interval {
                        self.probe_state = ProbeState::Draining;
                        if running_now <= self.effective_limit() {
                            self.probe_state = ProbeState::Sampling;
                            self.probe_epoch = self.probe_epoch.wrapping_add(1);
                        }
                    }
                }
            }
        }

        self.samples.clear();
        self.window_retries = 0;
        self.window_saturated = false;
        self.window_had_retry = false;
        self.window_had_lag = false;
    }
}

impl AdaptivePrefetch {
    fn on_handler_duration(&mut self, duration: Duration) {
        let sample = duration.as_secs_f64().max(PREFETCH_HANDLER_FLOOR_SECS);
        self.handler_rtt = Some(match self.handler_rtt {
            None => sample,
            Some(prev) => {
                let clamped = sample.clamp(prev * 0.25, prev * 4.0);
                prev * (1.0 - PREFETCH_HANDLER_ALPHA) + clamped * PREFETCH_HANDLER_ALPHA
            }
        });
    }

    fn on_pull_complete(
        &mut self,
        requested: usize,
        received: usize,
        first_delivery: Option<Duration>,
        total_elapsed: Duration,
        saturated: bool,
    ) {
        if requested == 0 || received < requested {
            // Pull ended short (WAIT expiry or empty queue): drop prefetch to 0 so quiet workers
            // do not hoard messages from other replicas.
            self.backlogged = false;
            return;
        }
        let Some(first) = first_delivery else {
            self.backlogged = false;
            return;
        };
        // A full pull proves backlog only if the worker was actually saturated or the entire batch
        // arrived promptly (`<= MAX_BROKER_RTT`, ruling out a slow trickle over NATS's 5 s WAIT).
        let is_backlogged = saturated || total_elapsed <= MAX_BROKER_RTT;
        let was_backlogged = self.backlogged;
        self.backlogged = is_backlogged;

        // Update `broker_rtt` via clamped EWMA only when ALREADY backlogged and within a plausible
        // network RTT so idle waits, Redis `maintain()` sweeps, and `maxAckPending` stalls cannot
        // poison it.
        if was_backlogged && is_backlogged && first <= MAX_BROKER_RTT {
            let sample = first.as_secs_f64().max(PREFETCH_HANDLER_FLOOR_SECS);
            let alpha = if sample < self.broker_rtt { BROKER_RTT_ALPHA_DOWN } else { BROKER_RTT_ALPHA_UP };
            let capped = sample.min(self.broker_rtt * 4.0);
            self.broker_rtt = self.broker_rtt * (1.0 - alpha) + capped * alpha;
            self.broker_rtt_samples = self.broker_rtt_samples.saturating_add(1);
        }
    }

    fn prefetch(&self, limit: usize) -> usize {
        if !self.backlogged {
            return 0;
        }
        let Some(handler_rtt) = self.handler_rtt else {
            return 0;
        };
        let handler_rtt = handler_rtt.max(PREFETCH_HANDLER_FLOOR_SECS);
        // Refill triggers once half of prefetch drains (`threshold = prefetch / 2`), so the
        // remaining half must cover one broker round trip:
        //   prefetch / 2 = (limit / handler_rtt) * broker_rtt
        let mut raw = (2.0 * limit as f64 * (self.broker_rtt / handler_rtt)).round() as usize;
        // `prefetch == 1` triggers refill at `threshold = 1` (zero overlap during RTT); bump to 2
        // when caps allow so at least 1 message buffers the round trip.
        if raw == 1 {
            raw = 2;
        }
        // Cap by `limit` (guide.md rule of thumb) and by the shutdown drain budget:
        //   prefetch * (handler_rtt / limit) <= MAX_PREFETCH_DRAIN_SECS
        let drain_cap = ((MAX_PREFETCH_DRAIN_SECS * limit as f64) / handler_rtt).floor() as usize;
        raw.min(limit).min(drain_cap)
    }
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 { values[mid] } else { (values[mid - 1] + values[mid]) * 0.5 }
}

/// Reads container working-set memory ratio (`(current - inactive_file) / limit`) from Linux
/// cgroupfs (v2, with v1 fallback). Returns `None` on non-Linux hosts, under unit tests, or in
/// unlimited containers.
#[cfg(all(target_os = "linux", not(test)))]
pub(crate) fn cgroup_memory_ratio() -> Option<f64> {
    if let (Ok(current), Ok(max)) =
        (std::fs::read_to_string("/sys/fs/cgroup/memory.current"), std::fs::read_to_string("/sys/fs/cgroup/memory.max"))
    {
        let stat = std::fs::read_to_string("/sys/fs/cgroup/memory.stat").unwrap_or_default();
        if let Some(ratio) = parse_cgroup_memory(&current, &max, &stat, "inactive_file") {
            return Some(ratio);
        }
    }
    if let (Ok(current), Ok(max)) = (
        std::fs::read_to_string("/sys/fs/cgroup/memory/memory.usage_in_bytes"),
        std::fs::read_to_string("/sys/fs/cgroup/memory/memory.limit_in_bytes"),
    ) {
        let stat = std::fs::read_to_string("/sys/fs/cgroup/memory/memory.stat").unwrap_or_default();
        return parse_cgroup_memory(&current, &max, &stat, "total_inactive_file");
    }
    None
}

#[cfg(not(all(target_os = "linux", not(test))))]
pub(crate) fn cgroup_memory_ratio() -> Option<f64> {
    None
}

/// Sentinel limit used by cgroup v1 to represent "unlimited" (~8 EiB).
#[cfg(any(target_os = "linux", test))]
const CGROUP_UNLIMITED_SENTINEL: u64 = 1 << 60;

/// Parses cgroup memory files into working-set ratio (`(current - inactive_file) / max`),
/// matching Kubernetes `container_memory_working_set_bytes`.
#[cfg(any(target_os = "linux", test))]
fn parse_cgroup_memory(current: &str, max: &str, stat: &str, inactive_key: &str) -> Option<f64> {
    let max_trimmed = max.trim();
    if max_trimmed == "max" {
        return None;
    }
    let limit: u64 = max_trimmed.parse().ok()?;
    if limit == 0 || limit >= CGROUP_UNLIMITED_SENTINEL {
        return None;
    }
    let usage: u64 = current.trim().parse().ok()?;
    let inactive_file = stat
        .lines()
        .find_map(|line| {
            let (key, val) = line.split_once(' ')?;
            (key == inactive_key).then(|| val.trim().parse::<u64>().ok())?
        })
        .unwrap_or(0);
    let working_set = usage.saturating_sub(inactive_file);
    Some(working_set as f64 / limit as f64)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Concurrency, Controller, HINT_VERSION, Hint, Prefetch};
    use crate::Failure;

    /// Simulated downstream with `capacity` slots and base service time `service_ms`.
    fn bottleneck_rtt(in_flight: usize, capacity: usize, service_ms: f64) -> Duration {
        let mult = (in_flight as f64 / capacity as f64).max(1.0);
        Duration::from_secs_f64((service_ms * mult) / 1000.0)
    }

    /// Helper for synchronous single-step unit tests where no previous handlers remain in flight.
    fn step_ok(ctrl: &mut Controller, duration: Duration, in_flight: usize) {
        let epoch = ctrl.probe_epoch();
        ctrl.on_complete(duration, in_flight, epoch, 0, Ok(()));
    }

    #[test]
    fn fixed_never_changes() {
        let mut ctrl = Controller::new(Concurrency::Fixed(4), Prefetch::Fixed(2));
        assert!(!ctrl.is_adaptive_concurrency());
        for _ in 0..100 {
            step_ok(&mut ctrl, Duration::from_millis(10), 4);
            ctrl.on_complete(Duration::from_millis(500), 4, 0, 0, Err(Failure::Retry));
            ctrl.on_runtime_lag(Duration::from_millis(200));
            assert_eq!(ctrl.limit(), 4);
            assert_eq!(ctrl.prefetch(), 2);
        }
    }

    #[test]
    fn inverted_bounds_never_exceed_caller_max() {
        let ctrl = Controller::new(Concurrency::Adaptive { min: 16, max: 8 }, Prefetch::Fixed(0));
        assert_eq!(ctrl.limit(), 8, "min > max must clamp min down to max, never raise max");
        assert!(!ctrl.is_adaptive_concurrency());
    }

    #[test]
    fn slow_start_ramps_to_max_and_exits_at_max() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Fixed(0));
        assert_eq!(ctrl.limit(), 1);
        for _ in 0..40 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(20), l);
        }
        assert_eq!(ctrl.limit(), 32, "slow start should reach 32 within ~34 completions");

        // After reaching `max`, slow_start must be exited: one fast 5 ms window must NOT trigger
        // the 75% slow-start downward snap and cause a spurious backoff on the next 20 ms window.
        for _ in 0..16 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(5), l);
        }
        for _ in 0..16 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(20), l);
        }
        assert_eq!(ctrl.limit(), 32, "exited slow_start at max must not snap long_rtt by 75% on one fast window");
    }

    #[test]
    fn cold_start_spike_in_window_one_does_not_mask_bottleneck() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 64 }, Prefetch::Fixed(0));
        for _ in 0..3 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(200), l);
        }
        let mut peak = 0;
        for _ in 0..300 {
            let l = ctrl.limit();
            peak = peak.max(l);
            step_ok(&mut ctrl, bottleneck_rtt(l, 8, 20.0), l);
        }
        assert!(peak <= 20, "cold spike must snap down quickly so slow_start does not blow past C=8, peak={peak}");
        assert!((4..=12).contains(&ctrl.limit()), "should settle near C=8, got {}", ctrl.limit());
    }

    #[test]
    fn probe_rtt_drains_pre_dip_in_flight_completions_before_sampling() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Fixed(0));
        // Ramp to 32 and run until ProbeRTT triggers.
        for _ in 0..60 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(20), l);
        }
        assert_eq!(ctrl.limit(), 32);

        // Keep running at 32 with `running_now = 32` until ProbeRTT enters Draining (`limit` dips to 16).
        let pre_epoch = ctrl.probe_epoch();
        let mut entered_drain = false;
        for _ in 0..500 {
            let l = ctrl.limit();
            if l < 32 {
                entered_drain = true;
                break;
            }
            ctrl.on_complete(Duration::from_millis(20), 32, pre_epoch, 32, Ok(()));
        }
        assert!(entered_drain, "ProbeRTT should trigger after hitting max and running steady windows");
        assert_eq!(ctrl.limit(), 16, "ProbeRTT should dip limit to 0.5 * 32 = 16");
        assert_eq!(ctrl.probe_epoch(), pre_epoch, "epoch must not advance while still draining");

        // Feed 16 congested pre-dip completions while `running_now` drains 31 -> 17 (> 16):
        // ProbeRTT must NOT close on these pre-dip congested samples!
        for remaining in (17..=31).rev() {
            ctrl.on_complete(Duration::from_millis(100), 32, pre_epoch, remaining, Ok(()));
            assert_eq!(ctrl.limit(), 16, "must stay dipped while draining pre-dip handlers (running={remaining})");
        }
        // Reaching `running_now = 16` completes drain and advances `probe_epoch`.
        ctrl.on_complete(Duration::from_millis(100), 32, pre_epoch, 16, Ok(()));
        let probe_epoch = ctrl.probe_epoch();
        assert_eq!(probe_epoch, pre_epoch + 1, "draining to <= 16 must open a fresh probe epoch");

        // Pre-epoch completions arriving late must be ignored by Sampling.
        for _ in 0..20 {
            ctrl.on_complete(Duration::from_millis(100), 16, pre_epoch, 16, Ok(()));
            assert_eq!(ctrl.limit(), 16, "pre-epoch completions must not close ProbeRTT sampling");
        }

        // 16 genuine post-drain completions at `probe_epoch` close ProbeRTT and restore limit=32.
        for _ in 0..16 {
            ctrl.on_complete(Duration::from_millis(20), 16, probe_epoch, 16, Ok(()));
        }
        assert_eq!(ctrl.limit(), 32, "16 post-drain samples should finish ProbeRTT and restore limit");
    }

    #[test]
    fn does_not_grow_when_unsaturated() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 4, max: 32 }, Prefetch::Fixed(0));
        for _ in 0..200 {
            step_ok(&mut ctrl, Duration::from_millis(20), 1);
        }
        assert_eq!(ctrl.limit(), 4);
    }

    #[test]
    fn settles_near_bottleneck_capacity_without_long_term_drift() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 64 }, Prefetch::Fixed(0));
        let capacity = 8;
        let mut recent = Vec::new();
        for step in 0..5_000 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, bottleneck_rtt(l, capacity, 20.0), l);
            if step >= 4_500 {
                recent.push(ctrl.limit());
            }
        }
        let max_seen = *recent.iter().max().unwrap();
        let avg: f64 = recent.iter().map(|&v| v as f64).sum::<f64>() / recent.len() as f64;
        assert!(
            (7.5..=12.0).contains(&avg) && max_seen <= 14,
            "expected limit to stay locked near capacity {capacity} over 5000 steps, avg={avg:.2}, max={max_seen}"
        );
    }

    #[test]
    fn noisy_congestion_free_workload_does_not_collapse_to_min() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Fixed(0));
        let mut seed: u64 = 0x1234_5678_9abc_def0;
        let mut recent = Vec::new();
        for step in 0..3_000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let frac = ((seed >> 33) as f64) / ((1u64 << 31) as f64);
            let rtt = Duration::from_secs_f64((10.0 + 40.0 * frac) / 1000.0);
            let l = ctrl.limit();
            step_ok(&mut ctrl, rtt, l);
            if step >= 2_000 {
                recent.push(ctrl.limit());
            }
        }
        let avg: f64 = recent.iter().map(|&v| v as f64).sum::<f64>() / recent.len() as f64;
        assert!(avg >= 20.0, "noisy congestion-free workload must stay high instead of collapsing, avg={avg:.2}");
    }

    #[test]
    fn modest_slowdown_rebaselines_without_collapsing_to_min() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 64 }, Prefetch::Fixed(0));
        for _ in 0..100 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(20), l);
        }
        assert_eq!(ctrl.limit(), 64);

        let mut min_during_transition = usize::MAX;
        for _ in 0..1_000 {
            let l = ctrl.limit();
            min_during_transition = min_during_transition.min(l);
            step_ok(&mut ctrl, Duration::from_millis(25), l);
        }
        assert!(
            min_during_transition >= 16,
            "modest 25% slowdown should re-baseline smoothly without collapsing to min=1, dipped to {min_during_transition}"
        );
        assert!(ctrl.limit() >= 32, "should stay high after re-baselining, got {}", ctrl.limit());
    }

    #[test]
    fn tracks_bottleneck_shrink_and_recovery() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 64 }, Prefetch::Fixed(0));
        let mut run_phase = |steps: usize, capacity: usize| -> (f64, usize) {
            let mut tail = Vec::new();
            let tail_start = steps / 2;
            for step in 0..steps {
                let l = ctrl.limit();
                step_ok(&mut ctrl, bottleneck_rtt(l, capacity, 20.0), l);
                if step >= tail_start {
                    tail.push(ctrl.limit());
                }
            }
            let avg = tail.iter().map(|&v| v as f64).sum::<f64>() / tail.len() as f64;
            let max = *tail.iter().max().unwrap();
            (avg, max)
        };

        let (avg1, max1) = run_phase(600, 16);
        assert!((14.0..=24.0).contains(&avg1) && max1 <= 26, "phase 1 settled at avg={avg1:.2}, max={max1}");

        let (avg2, max2) = run_phase(600, 4);
        assert!((3.0..=7.5).contains(&avg2) && max2 <= 9, "phase 2 backed off to avg={avg2:.2}, max={max2}");

        let (avg3, max3) = run_phase(800, 16);
        assert!(
            (14.0..=24.0).contains(&avg3) && max3 <= 26 && avg3 >= avg2 * 2.0,
            "phase 3 recovered to avg={avg3:.2}, max={max3} (phase 2 avg={avg2:.2})"
        );
    }

    #[test]
    fn ignores_isolated_tail_outliers() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Fixed(0));
        for i in 0..500 {
            let l = ctrl.limit();
            let rtt = if i % 6 == 0 { Duration::from_millis(500) } else { Duration::from_millis(20) };
            step_ok(&mut ctrl, rtt, l);
        }
        assert!(ctrl.limit() >= 16, "median window should ignore 1-in-6 tail outliers, got {}", ctrl.limit());
    }

    #[test]
    fn permanent_failures_neither_backoff_nor_corrupt_baseline() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 16 }, Prefetch::Fixed(0));
        for _ in 0..100 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(30), l);
        }
        assert_eq!(ctrl.limit(), 16);

        for _ in 0..50 {
            ctrl.on_complete(Duration::ZERO, 16, 0, 0, Err(Failure::Permanent));
        }
        assert_eq!(ctrl.limit(), 16);

        for _ in 0..60 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(30), l);
        }
        assert_eq!(ctrl.limit(), 16);
    }

    #[test]
    fn high_concurrency_retry_wave_backs_off_once_and_outage_marks_hint_dirty() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 2, max: 64 }, Prefetch::Fixed(0));
        for _ in 0..150 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(20), l);
        }
        assert_eq!(ctrl.limit(), 64);
        let _ = ctrl.take_hint();

        for remaining in (1..=64).rev() {
            ctrl.on_complete(Duration::from_millis(1), remaining, 0, remaining - 1, Err(Failure::Retry));
        }
        assert_eq!(ctrl.limit(), 51, "full 64-in-flight failure wave must back off once to 51");
        let outage_hint = ctrl.take_hint().expect("100% Retry backoff must mark hint dirty");
        assert!((outage_hint.limit - 51.2).abs() < 0.1);

        for _ in 0..600 {
            let l = ctrl.limit();
            ctrl.on_complete(Duration::from_millis(1), l, 0, 0, Err(Failure::Retry));
        }
        assert_eq!(ctrl.limit(), 2);
    }

    #[test]
    fn rebaselines_after_permanent_downstream_slowdown() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 2, max: 24 }, Prefetch::Fixed(0));
        for _ in 0..300 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, bottleneck_rtt(l, 10, 15.0), l);
        }
        assert!((5..=14).contains(&ctrl.limit()));

        for _ in 0..1_000 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, bottleneck_rtt(l, 10, 60.0), l);
        }
        let final_limit = ctrl.limit();
        assert!(
            (5..=14).contains(&final_limit),
            "should re-baseline to 60 ms and recover near capacity 10, got {final_limit}"
        );
    }

    #[test]
    fn runtime_lag_freezes_and_backs_off() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Fixed(0));
        for _ in 0..100 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(10), l);
        }
        assert_eq!(ctrl.limit(), 32);

        for _ in 0..20 {
            ctrl.on_runtime_lag(Duration::from_millis(80));
            for _ in 0..32 {
                let l = ctrl.limit();
                step_ok(&mut ctrl, Duration::from_millis(10), l);
            }
        }
        assert!(ctrl.limit() < 16, "severe runtime lag should shrink limit, got {}", ctrl.limit());
    }

    #[test]
    fn adaptive_prefetch_ignores_trickles_and_idle_waits_and_scales_when_backlogged() {
        // Trickling unsaturated queue (8 msgs arriving over 2.7 s on 5 s NATS WAIT) must NOT turn
        // on prefetch.
        let mut trickle = Controller::new(Concurrency::Fixed(8), Prefetch::Adaptive);
        for _ in 0..10 {
            step_ok(&mut trickle, Duration::from_millis(5), 1);
        }
        trickle.on_pull_complete(8, 8, Some(Duration::from_millis(300)), Duration::from_millis(2_700), false);
        assert_eq!(trickle.prefetch(), 0, "slow trickling pull while unsaturated must stay prefetch=0");

        // Even a 90 ms Redis `maintain()` sweep on a single pull must not spike broker_rtt to 90 ms.
        let mut slow = Controller::new(Concurrency::Fixed(10), Prefetch::Adaptive);
        for _ in 0..10 {
            step_ok(&mut slow, Duration::from_millis(500), 10);
        }
        slow.on_pull_complete(10, 10, Some(Duration::from_millis(2)), Duration::from_millis(3), true);
        slow.on_pull_complete(10, 10, Some(Duration::from_millis(90)), Duration::from_millis(95), true);
        assert_eq!(slow.prefetch(), 0, "single 90 ms maintain() sweep must not poison slow handler prefetch");

        // Medium handler (20 ms) with 2 ms broker RTT at limit=16 -> 2 * 16 * 2/20 = 3.2 -> 3.
        let mut medium = Controller::new(Concurrency::Fixed(16), Prefetch::Adaptive);
        medium.on_pull_complete(16, 16, Some(Duration::from_millis(2)), Duration::from_millis(3), true);
        medium.on_pull_complete(16, 16, Some(Duration::from_millis(2)), Duration::from_millis(3), true);
        for _ in 0..10 {
            step_ok(&mut medium, Duration::from_millis(20), 16);
        }
        assert_eq!(medium.prefetch(), 3, "medium handler should prefetch ~3");

        // Fast handler (2 ms) with 2 ms broker RTT at limit=16 -> capped at limit=16.
        let mut fast = Controller::new(Concurrency::Fixed(16), Prefetch::Adaptive);
        fast.on_pull_complete(16, 16, Some(Duration::from_millis(2)), Duration::from_millis(3), true);
        fast.on_pull_complete(16, 16, Some(Duration::from_millis(2)), Duration::from_millis(3), true);
        for _ in 0..10 {
            step_ok(&mut fast, Duration::from_millis(2), 16);
        }
        assert_eq!(fast.prefetch(), 16, "fast handler should prefetch up to limit");

        // Queue drains (partial pull OR slow unsaturated room=1 pull) -> prefetch drops to 0.
        fast.on_pull_complete(1, 1, Some(Duration::from_millis(500)), Duration::from_millis(500), false);
        assert_eq!(fast.prefetch(), 0, "unsaturated room=1 pull must clear backlogged and drop prefetch to 0");
    }

    #[test]
    fn broker_hint_warm_starts_conservatively_prevents_rolling_decay_and_protects_regressions() {
        let mut old_pod = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Adaptive);
        assert!(old_pod.take_hint().is_none(), "fresh pod must not publish before evaluating traffic");

        for _ in 0..80 {
            let l = old_pod.limit();
            step_ok(&mut old_pod, Duration::from_millis(20), l);
        }
        assert_eq!(old_pod.limit(), 32);
        let hint = old_pod.take_hint().expect("warm pod should emit a hint");
        assert_eq!(hint.version, HINT_VERSION);
        assert!(old_pod.take_hint().is_none(), "clean pod must not re-emit until another window finishes");

        // Normal rollout pod: starts at 0.5 * 32 = 16 with slow start disabled (+1, not 2x).
        let mut new_pod = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Adaptive);
        new_pod.apply_hint(hint);
        assert_eq!(new_pod.limit(), 16);

        // Saturated windows while climbing 16 -> 20 (< warm_start_target 32) must NOT overwrite the
        // broker's `32` hint (prevents geometric rolling decay on slow handlers).
        for _ in 0..64 {
            let l = new_pod.limit();
            step_ok(&mut new_pod, Duration::from_millis(20), l);
        }
        assert!(new_pod.limit() > 16 && new_pod.limit() < 32);
        assert!(
            new_pod.take_hint().is_none(),
            "warm-started pod still below hinted target must not overwrite hint with lower limit"
        );

        // Once it reaches the hinted target (32), it resumes publishing hints.
        for _ in 0..300 {
            let l = new_pod.limit();
            step_ok(&mut new_pod, Duration::from_millis(20), l);
        }
        assert!(new_pod.take_hint().is_some(), "pod reaching hinted target should resume hint publishing");

        // Regression pod: new code is 3x slower (60 ms vs hinted 20 ms) -> immediately backs off AND
        // publishes the lower limit right away.
        let mut regressed_pod = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Adaptive);
        regressed_pod.apply_hint(hint);
        assert_eq!(regressed_pod.limit(), 16);
        for _ in 0..16 {
            step_ok(&mut regressed_pod, Duration::from_millis(60), 16);
        }
        assert!(regressed_pod.limit() < 16);
        assert!(regressed_pod.take_hint().is_some(), "regression backoff must clear warm_start_target and emit hint");

        // Corrupt or wrong-version hints are ignored cleanly.
        let mut cold = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Adaptive);
        cold.apply_hint(Hint { version: 99, limit: 20.0, long_rtt_secs: 0.02, broker_rtt_secs: None });
        cold.apply_hint(Hint { version: HINT_VERSION, limit: f64::NAN, long_rtt_secs: 0.02, broker_rtt_secs: None });
        cold.apply_hint(Hint { version: HINT_VERSION, limit: 20.0, long_rtt_secs: 0.0, broker_rtt_secs: None });
        assert_eq!(cold.limit(), 1);
    }

    #[test]
    fn parses_cgroup_v2_and_v1_working_set_memory_ratios() {
        use super::parse_cgroup_memory;

        // cgroup v2: 400 MiB current - 100 MiB inactive_file = 300 MiB working set / 500 MiB max = 0.60.
        let stat = "anon 280000000\nfile 120000000\ninactive_file 100000000\n";
        let ratio = parse_cgroup_memory("400000000\n", "500000000\n", stat, "inactive_file").unwrap();
        assert!((ratio - 0.60).abs() < 1e-6, "got {ratio}");

        // Unlimited cgroup v2 ("max") and cgroup v1 sentinel return None.
        assert!(parse_cgroup_memory("1000", "max\n", "", "inactive_file").is_none());
        assert!(parse_cgroup_memory("1000", "9223372036854771712\n", "", "total_inactive_file").is_none());

        // inactive_file exceeding current saturates cleanly at 0.0.
        assert_eq!(parse_cgroup_memory("100", "1000", "inactive_file 200\n", "inactive_file"), Some(0.0));
        assert!(parse_cgroup_memory("bad", "1000", "", "inactive_file").is_none());
    }

    #[test]
    fn memory_pressure_caps_slow_start_freezes_at_75_and_backs_off_at_85() {
        let mut ctrl = Controller::new(Concurrency::Adaptive { min: 1, max: 32 }, Prefetch::Fixed(0));
        // Ramp to 8 via slow start (1 -> 2 -> 4 -> 8).
        for _ in 0..10 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(10), l);
        }
        assert_eq!(ctrl.limit(), 8);

        // At 55% memory: exits slow start -> probes +1 (8 -> 9), NOT 2x (8 -> 16).
        ctrl.on_memory_pressure(0.55);
        for _ in 0..8 {
            step_ok(&mut ctrl, Duration::from_millis(10), 8);
        }
        assert_eq!(ctrl.limit(), 9, "memory >= 50% must exit slow start into +1 probing");

        // At 78% memory: level-triggered freeze holds across MANY windows (not just one).
        ctrl.on_memory_pressure(0.78);
        for _ in 0..200 {
            step_ok(&mut ctrl, Duration::from_millis(10), 9);
        }
        assert_eq!(ctrl.limit(), 9, "memory >= 75% must freeze growth across all windows until cleared");

        // At 88% memory: backs off multiplicatively per tick (9 * 0.85 = 7.65 -> 7, then 6).
        ctrl.on_memory_pressure(0.88);
        assert_eq!(ctrl.limit(), 7);
        ctrl.on_memory_pressure(0.88);
        assert_eq!(ctrl.limit(), 6);

        // Once memory drops to 40%, normal growth resumes.
        ctrl.on_memory_pressure(0.40);
        for _ in 0..40 {
            let l = ctrl.limit();
            step_ok(&mut ctrl, Duration::from_millis(10), l);
        }
        assert!(ctrl.limit() > 6, "growth must resume once memory drops below 75%, got {}", ctrl.limit());
    }

    #[test]
    fn resource_bounded_ignores_bimodal_latency_but_respects_memory_lag_and_retries() {
        let mut ctrl = Controller::new(Concurrency::ResourceBounded { min: 1, max: 32 }, Prefetch::Fixed(0));
        // Wild bimodal fan-out webhook latencies (10 ms vs 5,000 ms) must ramp cleanly to max=32.
        for i in 0..200 {
            let l = ctrl.limit();
            let rtt = if i % 2 == 0 { Duration::from_millis(10) } else { Duration::from_millis(5_000) };
            step_ok(&mut ctrl, rtt, l);
        }
        assert_eq!(ctrl.limit(), 32, "ResourceBounded must ignore wild latency variance and reach max");

        // Still backs off on cgroup memory pressure, runtime lag, and Failure::Retry.
        ctrl.on_memory_pressure(0.90);
        assert!(ctrl.limit() < 32, "ResourceBounded must back off on >= 85% memory");
        let after_mem = ctrl.limit();
        ctrl.on_complete(Duration::from_millis(10), after_mem, 0, after_mem - 1, Err(Failure::Retry));
        assert!(ctrl.limit() < after_mem, "ResourceBounded must back off on Failure::Retry");
    }
}
