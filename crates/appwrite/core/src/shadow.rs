//! Shadow mode (`_APP_RUST_SHADOW=enabled`): the API answers copies of
//! production reads and changes nothing.
//!
//! A shadow process serves `GET` and `HEAD` only (anything else is a 405),
//! skips every write a read makes as a side effect (access times, key usage,
//! certificates, resource tokens, the response cache) and never schedules the
//! shutdown work (usage, audits, events, realtime, queues, deletes, abuse
//! resets, onboarding). Abuse limits are only read.
//!
//! Behind those skips, each layer refuses what got through and counts it:
//!
//! * every database is read-only at the SQL adapter
//!   (`Database::set_read_only`): it refuses any statement no read event
//!   labels before it runs, raw statements included, and reports each;
//! * [`WriteGuard`], on every database, counts and logs what it refuses: a
//!   statement of a write event, and any write that reached the adapter;
//! * [`ReadOnlyCache`], under every cache: loads, versioned entries included, so a read is
//!   served from PHP's cache as it would be live; a cache-aside fill after a miss is skipped
//!   without a lease (taking one writes it) and is not a refusal; a purge, flush or touch is;
//! * the queue publisher and the realtime and MQTT publishes refuse to send.
//!
//! Every refusal is logged (`rust_shadow_write_blocked`) and counted in
//! [`Shadow`]: in shadow mode a refusal is a bug in the skips above.
//!
//! # Long reads and the pools
//!
//! A shadow process's lists and counts (`find`, `count`, `sum`) hold at most half of each
//! database pool's connections ([`lane`], [`LANE_SHARE`]): a read by id, and anything else,
//! always has the other half. A long read that finds the half taken for [`LANE_WAIT`] is shed:
//! it fails without running, and the request it is part of is answered with the server's busy
//! answer, a 503 without a body, whatever the route made of the failure ([`shedding`]). The API
//! counts that answer as an `overload`, not a difference. Each shed read is counted in
//! [`Shadow::shed_total`] and logged (`rust_shadow_shed`). A live process has no lanes.
//!
//! # Dry runs of writes
//!
//! A write a shadow process is sent is still a 405, unless its route opted in
//! ([`crate::platform::Labels::dry_run`]) and the request is marked `X-Appwrite-Shadow: 1`. The
//! request must also carry the process's key ([`key`] of [`secret`]) in [`KEY_HEADER`], since a
//! dry run's effects hold the documents it wrote, password hashes included: without it, or when
//! the process has no key, it is a 401 and nothing runs. Then the action runs as a dry run
//! ([`DryRun`]) and nothing is written:
//!
//! * the project database is an [`Overlay`](utopia_database::adapter::overlay::Overlay) over
//!   the read-only one: writes go to its buffer and later reads see them;
//! * the cache is the dry run's own ([`Scratch`]) over the live one: a key the dry run has not
//!   saved, purged or swapped is read from the live cache, as a live request reads it; every save
//!   and purge is recorded and stays in the dry run;
//! * queue jobs and realtime and MQTT publishes are recorded instead of refused;
//! * the shutdown work that publishes (deletes, events, audits, usage) runs before the
//!   response is returned and is recorded, with the size the response has once compressed, as
//!   the usage of the write counts it; the rest of it (onboarding, the abuse reset, the
//!   session limit, an edition's shutdown hooks) is skipped and named in the effects;
//! * the console project is not covered: its documents are the platform database's, which has
//!   no overlay, so a write to it is a 405 and `console-project` is named in the effects.
//!
//! The shadow headers are taken off the request before the route sees it: the request it
//! handles, and whose size the usage counts, is the write alone.
//!
//! What a dry run does not cover: the lookups a write makes over the network (the pwned
//! passwords check) are made as for a write; an edition's hooks before the action (plan,
//! password validation, session attributes) run, and a client of their own is not recorded.
//!
//! With `X-Appwrite-Shadow-Effects: 1` the answer is a 200 holding
//! `{"mode", "status", "speed", "body", "effects": {"database", "cache": {"purged", "saved"}, "queues",
//! "pubsub", "skipped"}}`; without it, the response alone.
//!
//! ## The two modes
//!
//! **Current state** ([`Mode::Current`]): the request is the write as the client sent it, with
//! the shadow header. The dry run starts from the databases as they are, so it has to be sent
//! before PHP makes the write (a test client's tee does). The ids, secrets and times it
//! generates are its own.
//!
//! **Replay** ([`Mode::Replay`]): the write is sent after PHP made it, with what it started
//! from. The state does not fit in headers, so the request is wrapped: its content type is
//! [`REPLAY_CONTENT_TYPE`] (`application/vnd.appwrite.shadow+json`) and its body is
//!
//! ```json
//! {
//!   "state": {"<collection>": {"<id>": <the document as the adapter stores it> | null}},
//!   "base64": {"<collection>": {"<id>": ["<the attributes of it that are base64 in state>"]}},
//!   "ids": ["<the ids PHP's ID::unique() generated, in order>"],
//!   "contentType": "<the content type of the write>",
//!   "body": "<the body of the write, as text>"
//! }
//! ```
//!
//! `state` holds the documents PHP's write changed as they were before it, `null` for those it
//! created; the overlay reads them instead of the rows. `base64` (optional) names the attributes
//! whose bytes JSON cannot carry, as a geometry's. `ids` (optional) are handed out by
//! `ID::unique()` first. `contentType` and `body` (both optional; `bodyBase64` for a body that
//! is not text) are put back as the request's own before the route sees it, so a route's body
//! never shares a namespace with the dry run's. A body under that content type that does not
//! parse is a 400, and nothing runs.
//!
//! A dry run that names the build of the server that made the write ([`VERSION_HEADER`],
//! PHP's `_APP_VERSION`) is answered only by the same build: otherwise it is a 409, and
//! nothing runs, so a rollout that has the two on different releases is not reported as a
//! difference. The guard exists once PHP sends the header: a dry run that names no build is
//! run.
//!
//! A replay's rows are as PHP's MariaDB adapter stores them, which is how MariaDB and MySQL
//! give them. One for a project whose pool is of another engine, or of none the process could
//! name, is answered with a 409 of type
//! `general_not_implemented` before its database is made
//! ([`crate::database::Databases::with_engines`]), and `engine` is among the effects' `skipped`.
//!
//! A process that is not in shadow mode answers a write marked as a dry run, and any request
//! of the replay content type, with a 405 before anything else looks at it: it would make
//! the write PHP already made a second time, or take a replay's wrapper for the write's body.
//! A marked read is served there as any read: a copy that went astray costs a second read.
//!
//! The guards above stay armed under all of it. The dry run is a task-local ([`dry_run`]): a
//! write made outside the request's future, or through a handle the dry run does not cover (the
//! platform database), still meets the read-only adapter, [`WriteGuard`] and the refusing
//! publisher, and is counted.
//!
//! # Metrics
//!
//! Exported with the request metrics ([`crate::telemetry`], `_APP_TELEMETRY_ENDPOINT_METRICS`),
//! as counters:
//!
//! * `shadow.writes.blocked` {`kind`: `database`, `cache` or `publish`}: the refusals above;
//! * `shadow.reads.shed` {`method`: `find`, `count` or `sum`, `pool`}: the long reads shed
//!   ([`lane`]);
//! * `shadow.dry_run.results` {`result` ([`WriteResult`]), `http.route`}: how the dry runs that
//!   ran ended, each also logged (`rust_shadow_dry_run_result`) with its status and error type;
//! * `rust.writes.results` {`result` ([`WriteResult`]), `http.route`, `console`}: how the writes a
//!   live process served ended, so a route PHP no longer serves can be compared with its PHP
//!   baseline, and whether the project was the console's (`false` too for a request refused before
//!   its project is known). The OAuth2 redirect counts too, by its error when it redirects to the
//!   failure URL, and names its `provider`;
//! * `shadow.dry_runs` {`outcome` ([`Outcome`]), `http.route`}: the dry runs sent, by what
//!   became of them;
//! * `unported.requests` {`reason`, `http.route`, `mode`}: requests refused as not ported yet
//!   ([`crate::unported`]), switched-off routes included;
//! * `fallback.requests` {`outcome`, `http.route`}: the ones a live process sent PHP
//!   ([`crate::fallback`]).
//!
//! Suggested alerts, in PromQL (the exporter adds `_total`):
//!
//! * `sum(increase(shadow_writes_blocked_total[5m])) > 0`: any refusal is a bug;
//! * `sum by (outcome) (rate(shadow_dry_runs_total{outcome=~"forbidden|live"}[10m])) > 0`: a tee
//!   without the key, or sending dry runs to a live process;
//! * `sum(rate(shadow_dry_runs_total{outcome="skewed"}[30m])) / sum(rate(shadow_dry_runs_total[30m])) > 0.5`
//!   past a rollout: PHP and Rust are on different builds;
//! * `sum by (reason, http_route) (rate(unported_requests_total{mode="live"}[15m])) > 0`: live
//!   traffic Rust does not serve;
//! * `sum by (outcome) (rate(fallback_requests_total{outcome=~"failed|looped"}[5m])) > 0`: PHP
//!   does not serve what Rust declines.

use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use async_trait::async_trait;
use php_std::types::Value as CacheValue;
use utopia_cache::telemetry::Telemetry;
use utopia_cache::{DynAdapter, Fields, Snapshot};
use utopia_database::adapter::overlay::Buffer;
use utopia_database::change::Change;
use utopia_database::event::Event;
use utopia_database::hook::{Transform, Write, WriteContext};
use utopia_database::{Document, Kind};
use utopia_http::{Request, ServerOptions};
use utopia_telemetry::{Counter, Value};

/// What a refusal was about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    /// A database statement or write.
    Database,
    /// A cache save, purge or version.
    Cache,
    /// A queue job, or a realtime or MQTT publish.
    Publish,
}

impl Blocked {
    fn name(self) -> &'static str {
        match self {
            Blocked::Database => "database",
            Blocked::Cache => "cache",
            Blocked::Publish => "publish",
        }
    }
}

/// Shadow mode's key and refusal counters (`rust_shadow_write_blocked`, by kind), exported as
/// `shadow.writes.blocked` once [`Shadow::set_telemetry`] is given a backend.
#[derive(Debug, Default)]
pub struct Shadow {
    /// What a dry run must carry ([`key`]); empty, none is run.
    key: String,
    database: AtomicU64,
    cache: AtomicU64,
    publish: AtomicU64,
    metric: RwLock<Option<Counter>>,
    /// Long reads shed ([`lane`]).
    shed: AtomicU64,
    shed_metric: RwLock<Option<Counter>>,
}

impl Shadow {
    /// `Some` when `_APP_RUST_SHADOW` is `enabled`, with the [`key`] of [`secret`]; an error when
    /// it is enabled without a signing key.
    pub fn from_env() -> Result<Option<Arc<Shadow>>, String> {
        if utopia_system::env_or("_APP_RUST_SHADOW", "disabled") != "enabled" {
            return Ok(None);
        }
        Ok(Some(Arc::new(Shadow::new(key(&secret(&utopia_system::env_raw)?)))))
    }

    /// Shadow mode that runs the dry runs carrying `key` ([`KEY_HEADER`]); none when it is empty.
    pub fn new(key: impl Into<String>) -> Self {
        Shadow { key: key.into(), ..Shadow::default() }
    }

    /// Whether `request` carries this process's key: never when it has none.
    pub fn admits(&self, request: &Request) -> bool {
        !self.key.is_empty()
            && request
                .header(KEY_HEADER)
                .is_some_and(|sent| utopia_auth::hash_equals(self.key.as_bytes(), sent.as_bytes()))
    }

    /// Exports the refusals to `telemetry` (`shadow.writes.blocked`).
    pub fn set_telemetry(&self, telemetry: &dyn Telemetry) {
        let counter = telemetry.counter("shadow.writes.blocked", Some("{write}"), None);
        *self.metric.write().unwrap_or_else(|e| e.into_inner()) = Some(counter);
        let shed = telemetry.counter("shadow.reads.shed", Some("{read}"), None);
        *self.shed_metric.write().unwrap_or_else(|e| e.into_inner()) = Some(shed);
    }

    /// Counts and logs a long read of `pool` ([`lane`]) shed, and marks the request it is part
    /// of to be answered as shed ([`shedding`]).
    pub fn shed(&self, pool: &str, method: &'static str) {
        let total = self.shed.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some(metric) = &*self.shed_metric.read().unwrap_or_else(|e| e.into_inner()) {
            metric.add(1, &[("method", Value::from(method)), ("pool", Value::from(pool))]);
        }
        let _ = SHEDDING.try_with(|shed| shed.store(true, Ordering::Relaxed));
        tracing::warn!(
            metric = "rust_shadow_shed",
            pool,
            method,
            total,
            "shadow mode shed a long read: the pool's share for long reads stayed taken"
        );
    }

    /// The long reads shed so far ([`Shadow::shed`]).
    pub fn shed_total(&self) -> u64 {
        self.shed.load(Ordering::Relaxed)
    }

    /// Counts and logs a refused side effect; `what` names it.
    pub fn block(&self, kind: Blocked, what: &str) {
        let counter = match kind {
            Blocked::Database => &self.database,
            Blocked::Cache => &self.cache,
            Blocked::Publish => &self.publish,
        };
        let total = counter.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some(metric) = &*self.metric.read().unwrap_or_else(|e| e.into_inner()) {
            metric.add(1, &[("kind", Value::from(kind.name()))]);
        }
        tracing::error!(
            metric = "rust_shadow_write_blocked",
            kind = kind.name(),
            what,
            total,
            "shadow mode refused a write"
        );
    }

    /// The refusals counted so far, of `kind`.
    pub fn blocked(&self, kind: Blocked) -> u64 {
        match kind {
            Blocked::Database => self.database.load(Ordering::Relaxed),
            Blocked::Cache => self.cache.load(Ordering::Relaxed),
            Blocked::Publish => self.publish.load(Ordering::Relaxed),
        }
    }

    /// The refusals counted so far, of every kind.
    pub fn blocked_total(&self) -> u64 {
        [Blocked::Database, Blocked::Cache, Blocked::Publish].into_iter().map(|k| self.blocked(k)).sum()
    }
}

/// What became of a dry run a process was sent (`shadow.dry_runs`'s `outcome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Run: its status is the action's.
    Ran,
    /// A 401: without the process's key.
    Forbidden,
    /// A 405: its route did not opt in.
    Refused,
    /// A 409: made by another build.
    Skewed,
    /// A 400: a replay that does not parse.
    Invalid,
    /// A 405: sent to a process that is not in shadow mode.
    Live,
}

impl Outcome {
    /// The `outcome` attribute.
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Ran => "ran",
            Outcome::Forbidden => "forbidden",
            Outcome::Refused => "refused",
            Outcome::Skewed => "skewed",
            Outcome::Invalid => "invalid",
            Outcome::Live => "live",
        }
    }
}

/// How a write ended: a dry run's (`shadow.dry_run.results`), from its answer before the effects
/// envelope wraps it, or a live one's (`rust.writes.results`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteResult {
    /// A 2xx or 3xx.
    Success,
    /// Refused as not ported ([`crate::unported::HEADER`]): live, the fallback has PHP serve it.
    Refused,
    /// A 409.
    Conflict,
    /// Any other 4xx.
    Validation,
    /// A 5xx.
    Error,
}

impl WriteResult {
    /// The class of an answer with `status`, refused as not ported when `unported`.
    pub fn of(status: u16, unported: bool) -> Self {
        match status {
            _ if unported => WriteResult::Refused,
            200..=399 => WriteResult::Success,
            409 => WriteResult::Conflict,
            400..=499 => WriteResult::Validation,
            _ => WriteResult::Error,
        }
    }

    /// The `result` attribute.
    pub fn name(self) -> &'static str {
        match self {
            WriteResult::Success => "success",
            WriteResult::Refused => "refused",
            WriteResult::Conflict => "conflict",
            WriteResult::Validation => "validation",
            WriteResult::Error => "error",
        }
    }
}

/// Whether a shadow process serves `method`: `GET` and `HEAD` only.
pub fn serves(method: &str) -> bool {
    method == "GET" || method == "HEAD"
}

/// How long the API waits for a shadow copy's answer when `_APP_RUST_SHADOW_TIMEOUT` names
/// no wait (Cloud's `Shadow\Transport::TIMEOUT`).
const WAIT: Duration = Duration::from_secs(2);
/// The longest wait `_APP_RUST_SHADOW_TIMEOUT` can name (`Shadow\Transport::TIMEOUT_MAX`).
const WAIT_MAX: Duration = Duration::from_secs(30);
/// How long a shadow statement runs past the API's wait for the copy.
pub const STATEMENT_MARGIN: Duration = Duration::from_millis(500);

/// How long the API waits for a shadow copy's answer, as `Shadow\Transport::timeout()` reads
/// `_APP_RUST_SHADOW_TIMEOUT` (`value`): seconds above zero, at most [`WAIT_MAX`], else
/// [`WAIT`]. The shadow process shares the API's configuration, so it reads the same value.
pub fn wait(value: &str) -> Duration {
    match value.trim().parse::<f64>() {
        Ok(seconds) if seconds > 0.0 && seconds.is_finite() => {
            Duration::from_secs_f64(seconds.min(WAIT_MAX.as_secs_f64()))
        }
        _ => WAIT,
    }
}

/// The cap on each statement of a shadow process: [`STATEMENT_MARGIN`] past the API's
/// [`wait`]. Once the API stops waiting, the answer is of no use, and a statement still
/// running holds a customer database's connection for nobody.
pub fn statement_timeout() -> Duration {
    wait(&utopia_system::env_or("_APP_RUST_SHADOW_TIMEOUT", "")) + STATEMENT_MARGIN
}

/// The share of each database pool a shadow process's long reads (`find`, `count`, `sum`) may
/// hold: one in [`LANE_SHARE`] of its connections, at least one.
pub const LANE_SHARE: usize = 2;
/// How long a shadow process's long read waits for the pool's share before it is shed. A read
/// by id never waits for the share, so it is not bounded by it.
pub const LANE_WAIT: Duration = Duration::from_millis(250);

/// The lane of a shadow process's pool `pool` of `size` connections: its long reads hold at most
/// [`LANE_SHARE`] of it, and one that waits [`LANE_WAIT`] for a slot is shed and counted in
/// `shadow` ([`Shadow::shed`]).
pub fn lane(shadow: Arc<Shadow>, pool: &str, size: usize) -> utopia_database::adapter::pool::Lane {
    let pool = pool.to_owned();
    utopia_database::adapter::pool::Lane::new(size / LANE_SHARE, LANE_WAIT)
        .on_shed(move |method| shadow.shed(&pool, method))
}

utopia_async::task_local! {
    static SHEDDING: Arc<std::sync::atomic::AtomicBool>;
}

/// Runs a shadow request's `future`, answering also whether a long read of it was shed
/// ([`Shadow::shed`]) while it ran.
pub async fn shedding<F: Future>(future: F) -> (F::Output, bool) {
    let shed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let output = SHEDDING.scope(shed.clone(), future).await;
    (output, shed.load(Ordering::Relaxed))
}

/// Whether a long read of the current request was shed ([`shedding`]).
pub fn was_shed() -> bool {
    SHEDDING.try_with(|shed| shed.load(Ordering::Relaxed)).unwrap_or(false)
}

/// The server options of a shadow process: a request stops when the API's copy leaves
/// ([`ServerOptions::cancel_on_disconnect`]), its statements dropped with it.
pub fn server_options(options: ServerOptions) -> ServerOptions {
    ServerOptions { cancel_on_disconnect: true, ..options }
}

/// Marks a write sent to the shadow process to be run as a dry run.
pub const HEADER: &str = "x-appwrite-shadow";
/// The process's key ([`key`]), which a dry run must carry ([`Shadow::admits`]).
pub const KEY_HEADER: &str = "x-appwrite-shadow-key";

/// What [`key`] signs.
const KEY_LABEL: &[u8] = b"rust-shadow";

/// What [`key`] is derived from, read through `raw` (`env_raw`): the current signing key
/// (`_APP_SIGNING_KEY_V<_APP_SIGNING_KEY_CURRENT>`), an error when it is not set. The key is
/// never stored: senders derive it from the same variables.
pub fn secret(raw: &dyn Fn(&str) -> Option<String>) -> Result<String, String> {
    let version = utopia_system::env_value(raw("_APP_SIGNING_KEY_CURRENT")).unwrap_or_else(|| "1".to_owned());
    raw(&format!("_APP_SIGNING_KEY_V{version}"))
        .filter(|signing| !signing.is_empty())
        .ok_or_else(|| format!("_APP_SIGNING_KEY_V{version} is not set. Set it to sign tokens."))
}

/// The key a dry run carries: the hex HMAC-SHA256 of `rust-shadow` under `secret`
/// ([`secret`]), as PHP's `hash_hmac('sha256', 'rust-shadow', $secret)` gives it, so
/// every process holding the secret knows it. Empty for an empty secret, which runs no dry run.
pub fn key(secret: &str) -> String {
    use hmac::{Hmac, Mac};
    if secret.is_empty() {
        return String::new();
    }
    let mut mac =
        <Hmac<sha2::Sha256> as Mac>::new_from_slice(secret.as_bytes()).expect("HMAC takes keys of any length");
    mac.update(KEY_LABEL);
    mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}
/// `1`: answer with `{"mode", "status", "speed", "body", "effects"}` instead of the response alone.
pub const EFFECTS_HEADER: &str = "x-appwrite-shadow-effects";
/// The content type of a replayed write: the write wrapped with the state it started from
/// (the [module docs](self)).
pub const REPLAY_CONTENT_TYPE: &str = "application/vnd.appwrite.shadow+json";
/// Request header naming the build ([`crate::config::Config::version`]) of the process that
/// made the write: a dry run is answered only by the same build ([`skewed`]).
pub const VERSION_HEADER: &str = "x-appwrite-shadow-version";

/// Whether `request` is a replay by its content type.
pub fn is_replay(request: &Request) -> bool {
    let content_type = request.header_or_empty("content-type");
    content_type.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case(REPLAY_CONTENT_TYPE)
}

/// The version `request` was made by, when it names one ([`VERSION_HEADER`]) other than
/// `version`, this process's.
pub fn skewed<'a>(request: &'a Request, version: &str) -> Option<&'a str> {
    request.header(VERSION_HEADER).map(str::trim).filter(|sent| *sent != version)
}

/// Whether a shadow process may run `request` as a dry run, as far as the request says: a
/// write marked for it. The route decides the rest.
pub fn may_dry_run(request: &Request) -> bool {
    matches!(request.method(), "POST" | "PUT" | "PATCH" | "DELETE") && request.header(HEADER) == Some("1")
}

/// What a dry run starts from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    /// The databases as they are: the write has not been made.
    #[default]
    Current,
    /// The documents the request carries, as they were before the write PHP already made.
    Replay,
}

impl Mode {
    /// `current` or `replay`.
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Current => "current",
            Mode::Replay => "replay",
        }
    }
}

/// The dry run of one write request: what it reads instead of the stored documents, and what
/// it would have written, cached, purged and published.
#[derive(Debug, Default)]
pub struct DryRun {
    mode: Mode,
    buffer: Arc<Buffer>,
    cache: Scratch,
    ids: Vec<String>,
    wants_effects: bool,
    purged: Mutex<Vec<String>>,
    saved: Mutex<Vec<String>>,
    queued: Mutex<Vec<(String, serde_json::Value)>>,
    published: Mutex<Vec<(String, serde_json::Value)>>,
    skipped: Mutex<Vec<&'static str>>,
}

utopia_async::task_local! {
    static DRY_RUN: Arc<DryRun>;
}

/// The dry run the current future is part of ([`DryRun::scope`]), if any.
pub fn dry_run() -> Option<Arc<DryRun>> {
    DRY_RUN.try_with(Arc::clone).ok()
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// A cache key and the hash field under it, as the effects name them.
fn entry(key: &str, hash: &str) -> String {
    if hash.is_empty() { key.to_owned() } else { format!("{key} {hash}") }
}

impl DryRun {
    /// The dry run `request` asks for. A request of [`REPLAY_CONTENT_TYPE`] is a replay: its
    /// state seeds the dry run, and the write it wraps becomes the request's own content.
    /// Any other request runs from the current state. `Err` says what is wrong with a
    /// replay's body.
    pub fn of(request: &mut Request) -> Result<Arc<DryRun>, String> {
        let wants_effects = request.header(EFFECTS_HEADER) == Some("1");
        // The request the route sees, and whose size the usage counts, is the write alone.
        request
            .remove_header(HEADER)
            .remove_header(KEY_HEADER)
            .remove_header(EFFECTS_HEADER)
            .remove_header(VERSION_HEADER);
        if !is_replay(request) {
            return Ok(Self::current(wants_effects));
        }
        let (run, content_type, body) = Self::replay(request.body(), wants_effects)?;
        request.set_content(content_type.as_deref(), body);
        Ok(run)
    }

    /// A dry run from the current state.
    pub fn current(wants_effects: bool) -> Arc<DryRun> {
        Arc::new(DryRun { wants_effects, ..DryRun::default() })
    }

    /// A replay, from the body that wraps it (the [module docs](self)): the dry run, and the
    /// content type and body of the write itself.
    pub fn replay(wrapped: &[u8], wants_effects: bool) -> Result<(Arc<DryRun>, Option<String>, bytes::Bytes), String> {
        use base64::Engine;
        let mut wrapped: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(wrapped).map_err(|e| format!("The replay is not a JSON object: {e}"))?;
        let state = match wrapped.remove("state") {
            Some(serde_json::Value::Object(state)) => state,
            _ => return Err("The replay's state is not an object".to_owned()),
        };
        let mut binary: HashMap<String, HashMap<String, Vec<String>>> = match wrapped.remove("base64") {
            None | Some(serde_json::Value::Null) => HashMap::new(),
            Some(named) => serde_json::from_value(named)
                .map_err(|e| format!("The replay's base64 does not name attributes by document: {e}"))?,
        };
        let buffer = Buffer::new();
        let mut started: HashMap<String, std::collections::HashSet<String>> = HashMap::new();
        for (collection, documents) in &state {
            let documents =
                documents.as_object().ok_or_else(|| format!("The replay's state: {collection} is not an object"))?;
            for (id, document) in documents {
                let document = match document {
                    serde_json::Value::Null => None,
                    serde_json::Value::Object(fields) if !fields.is_empty() => {
                        match utopia_database::Value::from_json(document) {
                            utopia_database::Value::Array(mut attributes) => {
                                let named = binary.get_mut(collection).and_then(|documents| documents.remove(id));
                                for key in named.unwrap_or_default() {
                                    let bytes = fields
                                        .get(&key)
                                        .and_then(serde_json::Value::as_str)
                                        .and_then(|text| base64::engine::general_purpose::STANDARD.decode(text).ok())
                                        .ok_or_else(|| {
                                            format!("The replay's state: {collection}/{id} has an attribute that is not base64")
                                        })?;
                                    attributes.set(
                                        utopia_database::value::ArrayKey::normalize(key.as_str().into()),
                                        utopia_database::Value::Str(bytes.into()),
                                    );
                                }
                                Some(Document::from_array_unchecked(attributes))
                            }
                            _ => return Err(format!("The replay's state: {collection}/{id} is not a document")),
                        }
                    }
                    _ => return Err(format!("The replay's state: {collection}/{id} is neither a document nor null")),
                };
                if document.as_ref().is_some_and(|d| d.id() != id) {
                    return Err(format!("The replay's state: {collection}/{id} holds another document's $id"));
                }
                buffer.seed(collection, id, document);
                started.entry(collection.to_ascii_lowercase()).or_default().insert(id.to_ascii_lowercase());
            }
        }
        if binary.values().any(|documents| !documents.is_empty()) {
            return Err("The replay's base64 names a document its state does not hold".to_owned());
        }
        let ids = match wrapped.remove("ids") {
            None | Some(serde_json::Value::Null) => Vec::new(),
            Some(ids) => serde_json::from_value(ids).map_err(|e| format!("The replay's ids are not a list: {e}"))?,
        };
        let content_type = match wrapped.remove("contentType") {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(content_type)) => Some(content_type),
            Some(_) => return Err("The replay's contentType is not a string".to_owned()),
        };
        let body = match (wrapped.remove("body"), wrapped.remove("bodyBase64")) {
            (None | Some(serde_json::Value::Null), None | Some(serde_json::Value::Null)) => bytes::Bytes::new(),
            (Some(serde_json::Value::String(body)), None | Some(serde_json::Value::Null)) => bytes::Bytes::from(body),
            (None | Some(serde_json::Value::Null), Some(serde_json::Value::String(encoded))) => {
                base64::engine::general_purpose::STANDARD
                    .decode(encoded.trim())
                    .map(bytes::Bytes::from)
                    .map_err(|e| format!("The replay's bodyBase64 is not base64: {e}"))?
            }
            _ => return Err("The replay's body is not a string, or comes with a bodyBase64".to_owned()),
        };
        let run = DryRun {
            mode: Mode::Replay,
            buffer,
            ids,
            wants_effects,
            cache: Scratch::starting_from(started),
            ..DryRun::default()
        };
        Ok((Arc::new(run), content_type, body))
    }

    /// Runs `future` as this dry run: [`dry_run`] answers it there, and `ID::unique()` hands
    /// out a replay's ids first.
    pub async fn scope<F: Future>(self: &Arc<Self>, future: F) -> F::Output {
        DRY_RUN.scope(self.clone(), utopia_database::id::scripted(self.ids.clone(), future)).await
    }

    /// What the dry run started from.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// What the project database's overlays write to.
    pub fn buffer(&self) -> Arc<Buffer> {
        self.buffer.clone()
    }

    /// Whether the caller asked for the effects ([`EFFECTS_HEADER`]).
    pub fn wants_effects(&self) -> bool {
        self.wants_effects
    }

    /// Records a cache purge: the key as the cache's adapter is given it (namespace included),
    /// then the hash field when one alone is purged.
    pub fn purged(&self, key: &str, hash: &str) {
        locked(&self.purged).push(entry(key, hash));
    }

    /// Records a cache save: the key as the cache's adapter is given it, then the hash field.
    /// The value is not kept.
    pub fn saved(&self, key: &str, hash: &str) {
        locked(&self.saved).push(entry(key, hash));
    }

    /// Records a queue job.
    pub fn queued(&self, queue: &str, payload: serde_json::Value) {
        locked(&self.queued).push((queue.to_owned(), payload));
    }

    /// Records a realtime or MQTT publish; a message that is not JSON is recorded as text.
    pub fn published(&self, channel: &str, message: &[u8]) {
        let message = serde_json::from_slice(message)
            .unwrap_or_else(|_| serde_json::Value::String(String::from_utf8_lossy(message).into_owned()));
        locked(&self.published).push((channel.to_owned(), message));
    }

    /// Records a side effect the dry run neither made nor recorded.
    pub fn skipped(&self, what: &'static str) {
        locked(&self.skipped).push(what);
    }

    /// What the request would have done: `database` (the document writes, in order, each
    /// document as the adapter would store it; `base64`, when there are any, holds the path, a
    /// list of keys, of each string in it that JSON cannot carry and is base64 there), `cache` (the keys `purged` and `saved`, in
    /// order, without the values), `queues` (the jobs), `pubsub` (the realtime and MQTT
    /// publishes) and `skipped`.
    pub fn effects(&self) -> serde_json::Value {
        let database: Vec<serde_json::Value> = self
            .buffer
            .writes()
            .into_iter()
            .map(|write| {
                let mut binary = Vec::new();
                let document = write.document.map(|document| {
                    let plain = utopia_database::value::to_plain(&utopia_database::Value::from(document));
                    carried(&plain, &mut Vec::new(), &mut binary).to_json()
                });
                let mut entry = serde_json::json!({
                    "op": write.op.as_str(),
                    "collection": write.collection,
                    "id": write.id,
                    "document": document,
                });
                if !binary.is_empty() {
                    entry["base64"] = serde_json::Value::Array(binary);
                }
                entry
            })
            .collect();
        let pairs = |entries: &Mutex<Vec<(String, serde_json::Value)>>, name: &str, value: &str| {
            locked(entries).iter().map(|(n, v)| serde_json::json!({ name: n, value: v })).collect::<Vec<_>>()
        };
        serde_json::json!({
            "database": database,
            "cache": { "purged": *locked(&self.purged), "saved": *locked(&self.saved) },
            "queues": pairs(&self.queued, "queue", "payload"),
            "pubsub": pairs(&self.published, "channel", "message"),
            "skipped": *locked(&self.skipped),
        })
    }
}

/// `value` with each string that is not UTF-8 as its base64, whose path from `path` is added to
/// `binary`.
fn carried(value: &CacheValue, path: &mut Vec<serde_json::Value>, binary: &mut Vec<serde_json::Value>) -> CacheValue {
    use base64::Engine;

    let mut each = |items: &php_std::Array| {
        items
            .iter()
            .map(|(key, item)| {
                path.push(match key {
                    php_std::types::KeyRef::Int(index) => index.into(),
                    php_std::types::KeyRef::Str(name) => String::from_utf8_lossy(name).into(),
                });
                let item = carried(item, path, binary);
                path.pop();
                (key.to_owned(), item)
            })
            .collect()
    };
    match value {
        CacheValue::Array(items) => CacheValue::Array(each(items)),
        CacheValue::Object(fields) => CacheValue::Object(each(fields)),
        CacheValue::Str(text) if text.as_str().is_none() => {
            binary.push(serde_json::Value::Array(path.clone()));
            CacheValue::from(base64::engine::general_purpose::STANDARD.encode(text.as_bytes()).as_str())
        }
        other => other.clone(),
    }
}

/// The cache of one dry run: empty at first, in memory, gone with the dry run. It keeps the
/// fields of a key apart and one version per key, replaced by every write and dropped by every
/// purge, as the Redis adapters do, so the database's versioned document cache works over it
/// as it does live. It knows the keys the dry run changed ([`Scratch::changed`]): only those
/// are its own, and [`ReadOnlyCache`] reads every other from the live cache.
#[derive(Debug)]
pub struct Scratch {
    /// Which dry run of the process this is: its versions are no other's, so what the process
    /// keeps by version (a project, for 30 seconds) is never taken from an earlier dry run.
    run: u64,
    keys: Mutex<HashMap<String, Held>>,
    versions: AtomicU64,
    /// The keys saved, purged or swapped in this dry run; `None` once it flushed them all.
    changed: Mutex<Option<std::collections::HashSet<String>>>,
    /// A replay's state: the documents, by collection, it reads as they were before PHP's write,
    /// in lowercase as the cache folds its keys.
    started: HashMap<String, std::collections::HashSet<String>>,
}

impl Default for Scratch {
    fn default() -> Self {
        static RUNS: AtomicU64 = AtomicU64::new(0);
        Self {
            run: RUNS.fetch_add(1, Ordering::Relaxed) + 1,
            keys: Mutex::default(),
            versions: AtomicU64::new(0),
            changed: Mutex::new(Some(std::collections::HashSet::new())),
            started: HashMap::new(),
        }
    }
}

/// One key of a [`Scratch`]: its version, once one was asked for or written, and its fields
/// with the time each was saved.
#[derive(Debug, Default)]
struct Held {
    version: Option<String>,
    fields: HashMap<String, (i64, CacheValue)>,
}

impl Scratch {
    fn fresh(&self) -> String {
        format!("dry-run-{}-{}", self.run, self.versions.fetch_add(1, Ordering::Relaxed) + 1)
    }

    fn now() -> i64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
    }

    fn with<T>(&self, f: impl FnOnce(&mut HashMap<String, Held>) -> T) -> T {
        f(&mut locked(&self.keys))
    }

    /// The cache of a replay that starts from `started`, by collection the ids of its state.
    fn starting_from(started: HashMap<String, std::collections::HashSet<String>>) -> Self {
        Self { started, ..Self::default() }
    }

    /// Whether this dry run saved, purged or swapped `key` (or flushed every key), or `key` is
    /// a replay's state's (a document of it, or its collection's query cache): then what the
    /// live cache holds for it is not what the dry run would read.
    pub fn changed(&self, key: &str) -> bool {
        locked(&self.changed).as_ref().is_none_or(|changed| changed.contains(key)) || self.started(key)
    }

    /// Whether `key` is the cache of a document of the replay's state, or of its collection's
    /// queries: `…:collection:<collection>:<id>` or `…:collection:<collection>:query`.
    fn started(&self, key: &str) -> bool {
        let key = key.to_ascii_lowercase();
        let Some((_, entry)) = key.rsplit_once(":collection:") else { return false };
        let Some((collection, id)) = entry.split_once(':') else { return false };
        self.started.get(collection).is_some_and(|ids| id == "query" || ids.contains(id))
    }

    fn change(&self, key: &str) {
        if let Some(changed) = locked(&self.changed).as_mut() {
            changed.insert(key.to_owned());
        }
    }

    fn version_of(&self, key: &str) -> String {
        let fresh = self.fresh();
        self.with(|keys| keys.entry(key.to_owned()).or_default().version.get_or_insert(fresh).clone())
    }

    fn put(&self, key: &str, data: &CacheValue, hash: &str) -> String {
        self.change(key);
        let version = self.fresh();
        self.with(|keys| {
            let held = keys.entry(key.to_owned()).or_default();
            held.fields.insert(hash.to_owned(), (Self::now(), data.clone()));
            held.version = Some(version.clone());
        });
        version
    }
}

impl utopia_cache::Adapter for Scratch {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        let now = Self::now();
        Ok(self.with(|keys| {
            let (time, data) = keys.get(key)?.fields.get(hash)?;
            time.checked_add(ttl).is_none_or(|expiry| expiry > now).then(|| data.clone())
        }))
    }

    async fn save(&self, key: &str, data: &CacheValue, hash: &str, _ttl: i64) -> utopia_cache::Result<bool> {
        if key.is_empty() {
            return Ok(false);
        }
        self.put(key, data, hash);
        Ok(true)
    }

    async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        let now = Self::now();
        Ok(self.with(|keys| {
            keys.get_mut(key).and_then(|held| held.fields.get_mut(hash)).map(|field| field.0 = now).is_some()
        }))
    }

    async fn list(&self, _key: &str) -> utopia_cache::Result<Vec<String>> {
        Ok(Vec::new())
    }

    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.change(key);
        Ok(self.with(|keys| {
            if hash.is_empty() {
                return keys.remove(key).is_some_and(|held| !held.fields.is_empty());
            }
            let Some(held) = keys.get_mut(key) else { return false };
            held.version = None;
            held.fields.remove(hash).is_some()
        }))
    }

    async fn flush(&self) -> utopia_cache::Result<bool> {
        self.with(HashMap::clear);
        *locked(&self.changed) = None;
        Ok(true)
    }

    async fn ping(&self) -> utopia_cache::Result<bool> {
        Ok(true)
    }

    async fn size(&self) -> utopia_cache::Result<i64> {
        Ok(self.with(|keys| keys.len() as i64))
    }

    fn name(&self, _key: Option<&str>) -> &str {
        "dry-run"
    }

    fn batchable(&self) -> bool {
        true
    }

    async fn load_many(&self, key: &str, fields: &[&str], ttl: i64) -> utopia_cache::Result<Fields> {
        let now = Self::now();
        Ok(self.with(|keys| {
            let Some(held) = keys.get(key) else { return Fields::new() };
            let live = |time: i64| time.checked_add(ttl).is_none_or(|expiry| expiry > now);
            let mut names: Vec<&str> = match fields {
                [] => held.fields.keys().map(String::as_str).collect(),
                fields => fields.to_vec(),
            };
            if fields.is_empty() {
                names.sort_unstable();
            }
            let mut loaded = Fields::new();
            for name in names {
                if let Some((time, data)) = held.fields.get(name)
                    && live(*time)
                {
                    loaded.insert(name.to_owned(), data.clone());
                }
            }
            loaded
        }))
    }

    async fn save_many(&self, key: &str, data: &Fields, _ttl: i64) -> utopia_cache::Result<bool> {
        if key.is_empty() || data.is_empty() {
            return Ok(false);
        }
        for (field, value) in data {
            self.put(key, value, field);
        }
        Ok(true)
    }

    fn supports_versioning(&self) -> bool {
        true
    }

    async fn version(&self, key: &str) -> utopia_cache::Result<String> {
        Ok(self.version_of(key))
    }

    async fn load_versioned(&self, key: &str) -> utopia_cache::Result<Snapshot> {
        let version = self.version_of(key);
        let value = self.load(key, i64::MAX, "").await?;
        Ok(Snapshot { version, value })
    }

    async fn compare_and_swap(
        &self,
        key: &str,
        data: &CacheValue,
        hash: &str,
        version: &str,
    ) -> utopia_cache::Result<Option<String>> {
        if self.version_of(key) != version {
            return Ok(None);
        }
        Ok(Some(self.put(key, data, hash)))
    }
}

/// Refuses every write to a database: a transform refusing each statement
/// not run for a read, before it runs, and a write hook refusing whatever
/// write reached the adapter anyway.
pub struct WriteGuard {
    shadow: Arc<Shadow>,
}

impl WriteGuard {
    pub fn new(shadow: Arc<Shadow>) -> Self {
        Self { shadow }
    }

    /// What the read-only adapter calls for each statement it refuses that
    /// no hook saw (a raw statement, an event-less write): it is counted and
    /// logged as the hooks' refusals are.
    pub fn refused(&self) -> utopia_database::adapter::Refused {
        let shadow = self.shadow.clone();
        Arc::new(move |event: Option<Event>| {
            shadow.block(Blocked::Database, event.map_or("raw statement", Event::as_str));
        })
    }

    fn refuse(&self, what: &str) -> utopia_database::Error {
        self.shadow.block(Blocked::Database, what);
        utopia_database::Error::new(Kind::Database, format!("Shadow mode refused a database write ({what})."))
    }
}

impl Transform for WriteGuard {
    fn transform(&self, event: Event, query: String) -> utopia_database::Result<String> {
        if event.reads() { Ok(query) } else { Err(self.refuse(event.as_str())) }
    }
}

#[async_trait]
impl Write for WriteGuard {
    async fn after_document_create(
        &self,
        collection: &str,
        _: &[Document],
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("create {collection}")))
    }

    async fn after_document_update(
        &self,
        collection: &str,
        _: &str,
        _: &Document,
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("update {collection}")))
    }

    async fn after_document_batch_update(
        &self,
        collection: &str,
        _: &Document,
        _: &[Document],
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("update {collection}")))
    }

    async fn after_document_upsert(
        &self,
        collection: &str,
        _: &[Change],
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("upsert {collection}")))
    }

    async fn after_document_delete(
        &self,
        collection: &str,
        _: &[String],
        _: &dyn WriteContext,
    ) -> utopia_database::Result<()> {
        Err(self.refuse(&format!("delete {collection}")))
    }
}

/// A cache that only loads: saves, touches, purges and flushes are refused
/// (counted, and answered as not done). It keeps no versions: taking a
/// version writes one when the key has none (`LUA_VERSION`), so
/// `utopia-database` does not use its versioned document cache over it and
/// reads the database instead.
///
/// In a dry run ([`dry_run`]) every write goes to the dry run's own cache ([`Scratch`]) and is
/// recorded, and a load is the dry run's own for a key it changed ([`Scratch::changed`]), else
/// the cache's under it, read as a live request reads it. Its loads are counted under the
/// adapter name `dry-run`, apart from the cache's.
const DRY_RUN_CACHE: &str = "dry-run";

pub struct ReadOnlyCache {
    inner: Arc<dyn DynAdapter>,
    shadow: Arc<Shadow>,
}

impl ReadOnlyCache {
    pub fn new(inner: Arc<dyn DynAdapter>, shadow: Arc<Shadow>) -> Self {
        Self { inner, shadow }
    }

    fn refuse<T>(&self, what: &'static str, answer: T) -> utopia_cache::Result<T> {
        self.shadow.block(Blocked::Cache, what);
        Ok(answer)
    }
}

fn no_swap() -> utopia_cache::Error {
    utopia_cache::Error::Unavailable { message: "Shadow mode swaps no cache versions".to_owned(), previous: None }
}

impl utopia_cache::Adapter for ReadOnlyCache {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        match dry_run() {
            Some(run) if run.cache.changed(key) => run.cache.load(key, ttl, hash).await,
            _ => self.inner.dyn_load(key, ttl, hash).await,
        }
    }

    /// A cache-aside fill: not written, and not a refusal.
    async fn save(&self, key: &str, data: &CacheValue, hash: &str, ttl: i64) -> utopia_cache::Result<bool> {
        let Some(run) = dry_run() else { return Ok(false) };
        let saved = run.cache.save(key, data, hash, ttl).await?;
        if saved {
            run.saved(key, hash);
        }
        Ok(saved)
    }

    async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        match dry_run() {
            Some(run) => run.cache.touch(key, hash).await,
            None => self.refuse("touch", false),
        }
    }

    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        match dry_run() {
            Some(run) if run.cache.changed(key) => run.cache.list(key).await,
            _ => self.inner.dyn_list(key).await,
        }
    }

    /// In a dry run a purge is done whatever the dry run's cache held: PHP's entry would go.
    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        let Some(run) = dry_run() else { return self.refuse("purge", false) };
        run.purged(key, hash);
        run.cache.purge(key, hash).await?;
        Ok(true)
    }

    async fn flush(&self) -> utopia_cache::Result<bool> {
        self.refuse("flush", false)
    }

    fn ping(&self) -> impl Future<Output = utopia_cache::Result<bool>> + Send {
        self.inner.dyn_ping()
    }

    fn size(&self) -> impl Future<Output = utopia_cache::Result<i64>> + Send {
        self.inner.dyn_size()
    }

    fn name(&self, key: Option<&str>) -> &str {
        match dry_run() {
            Some(_) => DRY_RUN_CACHE,
            None => self.inner.dyn_name(key),
        }
    }

    fn batchable(&self) -> bool {
        match dry_run() {
            Some(run) => run.cache.batchable(),
            None => self.inner.dyn_batchable(),
        }
    }

    async fn load_many(&self, key: &str, fields: &[&str], ttl: i64) -> utopia_cache::Result<Fields> {
        match dry_run() {
            Some(run) if run.cache.changed(key) => run.cache.load_many(key, fields, ttl).await,
            _ => self.inner.dyn_load_many(key, fields, ttl).await,
        }
    }

    async fn save_many(&self, key: &str, data: &Fields, ttl: i64) -> utopia_cache::Result<bool> {
        let Some(run) = dry_run() else { return Ok(false) };
        let saved = run.cache.save_many(key, data, ttl).await?;
        if saved {
            for (field, _) in data.iter() {
                run.saved(key, field);
            }
        }
        Ok(saved)
    }

    /// A dry run's own cache keeps versions; the one under this does, but is not given any.
    fn supports_versioning(&self) -> bool {
        dry_run().is_some() || self.inner.dyn_supports_versioning()
    }

    async fn version(&self, key: &str) -> utopia_cache::Result<String> {
        match dry_run() {
            Some(run) => run.cache.version(key).await,
            None => Ok(String::new()),
        }
    }

    /// In a dry run the version is the dry run's own, so a swap lands in its cache; the value is
    /// the live cache's while the dry run has not changed the key and the live cache keeps a
    /// version for it; a live cache that cannot say is a miss, read from the database.
    async fn load_versioned(&self, key: &str) -> utopia_cache::Result<Snapshot> {
        if let Some(run) = dry_run() {
            let mut snapshot = run.cache.load_versioned(key).await?;
            if !run.cache.changed(key) {
                snapshot.value = self.inner.dyn_peek_versioned(key).await.ok().flatten().and_then(|live| live.value);
            }
            return Ok(snapshot);
        }
        self.inner.dyn_peek_versioned(key).await?.ok_or_else(|| utopia_cache::Error::Unavailable {
            message: "Shadow mode creates no cache versions".to_owned(),
            previous: None,
        })
    }

    /// Outside a dry run a swap fails as unavailable.
    async fn compare_and_swap(
        &self,
        key: &str,
        data: &CacheValue,
        hash: &str,
        version: &str,
    ) -> utopia_cache::Result<Option<String>> {
        let Some(run) = dry_run() else { return Err(no_swap()) };
        let swapped = run.cache.compare_and_swap(key, data, hash, version).await?;
        if swapped.is_some() {
            run.saved(key, hash);
        }
        Ok(swapped)
    }

    async fn load_bytes(&self, key: &str, hash: &str) -> utopia_cache::Result<Option<Vec<u8>>> {
        match dry_run() {
            Some(run) if run.cache.changed(key) => run.cache.load_bytes(key, hash).await,
            _ => self.inner.dyn_load_bytes(key, hash).await,
        }
    }

    async fn save_bytes(&self, key: &str, bytes: &[u8], hash: &str, ttl: i64) -> utopia_cache::Result<bool> {
        let Some(run) = dry_run() else { return Ok(false) };
        let saved = run.cache.save_bytes(key, bytes, hash, ttl).await?;
        if saved {
            run.saved(key, hash);
        }
        Ok(saved)
    }

    async fn compare_and_swap_bytes(
        &self,
        key: &str,
        bytes: &[u8],
        hash: &str,
        version: &str,
    ) -> utopia_cache::Result<Option<String>> {
        let Some(run) = dry_run() else { return Err(no_swap()) };
        let swapped = run.cache.compare_and_swap_bytes(key, bytes, hash, version).await?;
        if swapped.is_some() {
            run.saved(key, hash);
        }
        Ok(swapped)
    }

    fn set_telemetry(&self, telemetry: Arc<dyn Telemetry>) {
        self.inner.dyn_set_telemetry(telemetry)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_dry_runs_answer_is_classed_by_its_status() {
        use super::WriteResult::{Conflict, Error, Refused, Success, Validation};
        let classed = [
            (200, false),
            (204, false),
            (301, false),
            (409, false),
            (400, false),
            (404, false),
            (500, false),
            (503, false),
            (501, true),
            (200, true),
        ]
        .map(|(status, unported)| super::WriteResult::of(status, unported));
        assert_eq!(
            classed,
            [Success, Success, Success, Conflict, Validation, Validation, Error, Error, Refused, Refused]
        );
    }

    use super::*;

    /// A shadow pool's long reads hold half of it, one slot at least.
    #[test]
    fn a_lane_is_half_the_pool() {
        let shadow = Arc::new(Shadow::default());
        assert_eq!(lane(shadow.clone(), "database_db_main", 24).size(), 12);
        assert_eq!(lane(shadow.clone(), "database_db_main", 3).size(), 1);
        assert_eq!(lane(shadow, "console", 1).size(), 1);
    }

    /// A shed read is counted, and marks only the request it was part of.
    #[utopia_async::test]
    async fn a_shed_read_marks_its_request() {
        let shadow = Arc::new(Shadow::default());
        shadow.shed("console", "count");
        assert!(!was_shed(), "outside a request");
        let ((), shed) = shedding(async { shadow.shed("database_db_main", "find") }).await;
        assert!(shed);
        let ((), shed) = shedding(async {}).await;
        assert!(!shed);
        assert_eq!(shadow.shed_total(), 2);
    }

    /// The API's wait, read as `Shadow\Transport::timeout()` reads `_APP_RUST_SHADOW_TIMEOUT`.
    #[test]
    fn the_apis_wait_is_read_as_php_reads_it() {
        assert_eq!(wait(""), Duration::from_secs(2));
        assert_eq!(wait("10"), Duration::from_secs(10));
        assert_eq!(wait("2.5"), Duration::from_millis(2_500));
        assert_eq!(wait("0"), Duration::from_secs(2));
        assert_eq!(wait("-1"), Duration::from_secs(2));
        assert_eq!(wait("soon"), Duration::from_secs(2));
        assert_eq!(wait("90"), Duration::from_secs(30));
        assert_eq!(wait("1e300"), Duration::from_secs(30));
    }

    #[test]
    fn a_shadow_server_stops_a_request_whose_client_left() {
        let live = ServerOptions::default();
        assert!(!live.cancel_on_disconnect, "a live process runs a request to its end");
        let shadow = server_options(ServerOptions { max_concurrency: 7, ..ServerOptions::default() });
        assert!(shadow.cancel_on_disconnect);
        assert_eq!(shadow.max_concurrency, 7);
    }

    /// The key is PHP's `hash_hmac('sha256', 'rust-shadow', $secret)`; no secret, no key, and no
    /// request is admitted.
    #[test]
    fn the_key_is_php_s_hmac_of_the_openssl_key() {
        assert_eq!(key("fixture-openssl-key"), "e1612114304364062c474116b261e16ea44e842d5e383bc6fd53ea0f686a1c67");
        assert_eq!(key(""), "");

        let request = |sent: &str| Request::new("POST", "/v1/users", [(KEY_HEADER, sent)], bytes::Bytes::new());
        let shadow = Shadow::new(key("fixture-openssl-key"));
        assert!(shadow.admits(&request(&key("fixture-openssl-key"))));
        assert!(!shadow.admits(&request(&key("another-key"))));
        assert!(!Shadow::new(key("")).admits(&request("")));
    }

    /// The secret is the current signing key; without one there is no secret, whatever
    /// `_APP_OPENSSL_KEY_V<n>` holds.
    #[test]
    fn the_secret_is_the_signing_key() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
        };
        let missing = env(&[("_APP_OPENSSL_KEY_V1", "first")]);
        assert_eq!(secret(&missing).unwrap_err(), "_APP_SIGNING_KEY_V1 is not set. Set it to sign tokens.");
        let signing = env(&[("_APP_OPENSSL_KEY_V1", "first"), ("_APP_SIGNING_KEY_V1", "signing-one")]);
        assert_eq!(secret(&signing).unwrap(), "signing-one");
        let rotated = env(&[
            ("_APP_OPENSSL_KEY_V1", "first"),
            ("_APP_SIGNING_KEY_V1", "signing-one"),
            ("_APP_SIGNING_KEY_V2", "signing-two"),
            ("_APP_SIGNING_KEY_CURRENT", "2"),
        ]);
        assert_eq!(secret(&rotated).unwrap(), "signing-two");
    }

    use utopia_cache::{Cache, Memory};

    #[test]
    fn only_get_and_head_are_served() {
        assert!(serves("GET"));
        assert!(serves("HEAD"));
        for method in ["POST", "PUT", "PATCH", "DELETE", "OPTIONS"] {
            assert!(!serves(method), "{method}");
        }
    }

    #[test]
    fn statements_of_reads_pass_and_the_rest_are_refused() {
        let shadow = Arc::new(Shadow::default());
        let guard = WriteGuard::new(shadow.clone());
        assert_eq!(guard.transform(Event::DocumentFind, "SELECT 1".to_owned()).unwrap(), "SELECT 1");
        assert_eq!(shadow.blocked_total(), 0);
        for event in [Event::DocumentCreate, Event::DocumentUpdate, Event::DocumentsDelete, Event::CollectionCreate] {
            assert!(guard.transform(event, "INSERT".to_owned()).is_err());
        }
        assert_eq!(shadow.blocked(Blocked::Database), 4);
    }

    #[utopia_async::test]
    async fn the_cache_loads_and_refuses_writes() {
        let backing: Arc<dyn DynAdapter> = Arc::new(Memory::new());
        Cache::from_dyn(backing.clone()).save("k", &CacheValue::from("v"), "", 0).await.unwrap();
        let shadow = Arc::new(Shadow::default());
        let metrics = utopia_telemetry::MemoryTelemetry::new();
        shadow.set_telemetry(&metrics);
        let cache = Cache::from_dyn(Arc::new(ReadOnlyCache::new(backing.clone(), shadow.clone())));

        crate::platform::params::check_cache_health(&cache).await.unwrap();
        assert_eq!(cache.load("k", 60, "").await.unwrap(), Some(CacheValue::from("v")));
        assert!(!cache.save("k", &CacheValue::from("w"), "", 0).await.unwrap());
        assert!(!cache.save("other", &CacheValue::from("w"), "", 0).await.unwrap());
        assert_eq!(cache.supports_versioning(), Cache::from_dyn(backing.clone()).supports_versioning());
        assert_eq!(cache.lease("k").await.unwrap(), "");
        assert!(!cache.save_with_lease("k", &CacheValue::from("w"), "", "").await.unwrap());
        let version = Cache::from_dyn(backing.clone()).lease("k").await.unwrap();
        assert!(matches!(
            cache.compare_and_swap("k", &CacheValue::from("w"), &version).await,
            Err(utopia_cache::Error::Unavailable { .. })
        ));
        // Fills are skipped quietly; an invalidation is a refusal.
        assert_eq!(shadow.blocked(Blocked::Cache), 0);
        cache.purge("k", "").await.unwrap();

        let backing = Cache::from_dyn(backing);
        assert_eq!(backing.load("k", 60, "").await.unwrap(), Some(CacheValue::from("v")));
        assert_eq!(backing.load("other", 60, "").await.unwrap(), None);
        assert_eq!(shadow.blocked(Blocked::Cache), 1);
        let exported = metrics.points(utopia_telemetry::Kind::Counter, "shadow.writes.blocked").unwrap();
        assert_eq!(exported.len(), 1);
        assert_eq!(exported[0].value, 1.into());
        assert_eq!(exported[0].attributes, [("kind".to_owned(), Value::from("cache"))]);
    }

    /// Counts the versioned reads it serves.
    struct Peeks {
        inner: Memory,
        peeks: AtomicU64,
        ping: utopia_cache::Result<bool>,
    }

    impl utopia_cache::Adapter for Peeks {
        async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
            utopia_cache::Adapter::load(&self.inner, key, ttl, hash).await
        }
        async fn save(&self, key: &str, data: &CacheValue, hash: &str, ttl: i64) -> utopia_cache::Result<bool> {
            utopia_cache::Adapter::save(&self.inner, key, data, hash, ttl).await
        }
        async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
            utopia_cache::Adapter::touch(&self.inner, key, hash).await
        }
        async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
            utopia_cache::Adapter::list(&self.inner, key).await
        }
        async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
            utopia_cache::Adapter::purge(&self.inner, key, hash).await
        }
        async fn flush(&self) -> utopia_cache::Result<bool> {
            utopia_cache::Adapter::flush(&self.inner).await
        }
        async fn ping(&self) -> utopia_cache::Result<bool> {
            self.ping.clone()
        }
        async fn size(&self) -> utopia_cache::Result<i64> {
            utopia_cache::Adapter::size(&self.inner).await
        }
        fn name(&self, _: Option<&str>) -> &str {
            "peeks"
        }
        fn supports_versioning(&self) -> bool {
            true
        }
        async fn version(&self, key: &str) -> utopia_cache::Result<String> {
            utopia_cache::Adapter::version(&self.inner, key).await
        }
        async fn peek_versioned(&self, key: &str) -> utopia_cache::Result<Option<Snapshot>> {
            self.peeks.fetch_add(1, Ordering::Relaxed);
            utopia_cache::Adapter::peek_versioned(&self.inner, key).await
        }
    }

    #[utopia_async::test]
    async fn shadow_cache_health_reports_failed_pings_without_adapter_details() {
        use crate::platform::params::check_cache_health;

        let shadow = Arc::new(Shadow::default());
        for ping in [Ok(false), Err(utopia_cache::Error::Runtime("private adapter detail".into()))] {
            let backing = Arc::new(Peeks { inner: Memory::new(), peeks: AtomicU64::new(0), ping });
            let cache = Cache::from_dyn(Arc::new(ReadOnlyCache::new(backing, shadow.clone())));
            let error = check_cache_health(&cache).await.unwrap_err();
            assert_eq!(error.status(), 500);
            assert_eq!(error.message, "Cache failure on: cache");
            assert_eq!(error.public_message(), "Server Error");
        }
        assert_eq!(shadow.blocked(Blocked::Cache), 0);
    }

    /// A mutation record with a version and no value cannot be filled by a shadow: reading its
    /// epoch fails after one read of the record, not after every attempt.
    #[utopia_async::test]
    async fn an_epoch_the_shadow_cannot_fill_fails_after_one_read() {
        let peeks = Arc::new(Peeks { inner: Memory::new(), peeks: AtomicU64::new(0), ping: Ok(true) });
        let backing = Cache::from_dyn(peeks.clone());
        backing.lease("collection#state").await.unwrap();
        let cache = Arc::new(Cache::from_dyn(Arc::new(ReadOnlyCache::new(peeks.clone(), Arc::new(Shadow::default())))));

        let read = utopia_database::cache::Mutation::new(cache).read("collection", 3600).await;
        assert_eq!(read.unwrap_err().kind(), Kind::CacheUnavailable);
        assert_eq!(peeks.peeks.load(Ordering::Relaxed), 1);
        assert_eq!(backing.load("collection#state", 60, "").await.unwrap(), None);
    }

    #[test]
    fn a_marked_write_may_be_a_dry_run_and_nothing_else() {
        let request = |method: &str, headers: &[(&str, &str)]| {
            Request::new(method, "/v1/users/u1/name", headers.iter().copied(), bytes::Bytes::new())
        };
        for method in ["POST", "PUT", "PATCH", "DELETE"] {
            assert!(may_dry_run(&request(method, &[(HEADER, "1")])), "{method}");
            assert!(!may_dry_run(&request(method, &[])), "{method}");
            assert!(!may_dry_run(&request(method, &[(HEADER, "0")])), "{method}");
            assert!(!may_dry_run(&request(method, &[(EFFECTS_HEADER, "1")])), "{method}");
        }
        assert!(!may_dry_run(&request("OPTIONS", &[(HEADER, "1")])));
    }

    #[test]
    fn a_dry_run_carries_the_key_of_a_process_that_has_one() {
        let request = |headers: &[(&str, &str)]| {
            Request::new("PATCH", "/v1/users/u1/name", headers.iter().copied(), bytes::Bytes::new())
        };
        let keyed = Shadow::new("secret");
        assert!(keyed.admits(&request(&[(KEY_HEADER, "secret")])));
        for sent in [&[][..], &[(KEY_HEADER, "")], &[(KEY_HEADER, "other")], &[(KEY_HEADER, "secret ")]] {
            assert!(!keyed.admits(&request(sent)), "{sent:?}");
        }
        for sent in [&[][..], &[(KEY_HEADER, "")], &[(KEY_HEADER, "secret")]] {
            assert!(!Shadow::default().admits(&request(sent)), "{sent:?}");
        }
    }

    fn wrapped(json: &serde_json::Value) -> Request {
        let headers = [("content-type", "application/vnd.appwrite.shadow+json; charset=utf-8"), (EFFECTS_HEADER, "1")];
        Request::new("PATCH", "/v1/users/u1/name", headers, bytes::Bytes::from(json.to_string()))
    }

    #[test]
    fn a_request_without_state_runs_from_the_current_state() {
        let body = bytes::Bytes::from_static(br#"{"name":"Bob","state":{"users":1}}"#);
        let mut request = Request::new("PATCH", "/v1/users/u1/name", [("content-type", "application/json")], body);
        let run = DryRun::of(&mut request).unwrap();
        assert_eq!(run.mode(), Mode::Current);
        assert!(!run.wants_effects());
        assert!(run.ids.is_empty());
        // The body is the route's own, whatever its keys are called.
        assert_eq!(request.param("name"), Some(&serde_json::json!("Bob")));
        assert_eq!(request.param("state"), Some(&serde_json::json!({ "users": 1 })));
    }

    #[test]
    fn a_replay_seeds_its_state_and_unwraps_the_write() {
        let mut request = wrapped(&serde_json::json!({
            "state": { "users": { "u1": { "$id": "u1", "name": "Ada" }, "u2": null } },
            "ids": ["a", "b"],
            "contentType": "application/json",
            "body": r#"{"name":"Bob","state":"mine"}"#,
        }));
        let run = DryRun::of(&mut request).unwrap();
        assert_eq!(run.mode(), Mode::Replay);
        assert!(run.wants_effects());
        assert_eq!(run.ids, ["a", "b"]);
        assert_eq!(run.effects()["database"], serde_json::json!([]), "the state is not a write");
        assert_eq!(request.header("content-type"), Some("application/json"));
        assert_eq!(request.param("name"), Some(&serde_json::json!("Bob")));
        assert_eq!(request.param("state"), Some(&serde_json::json!("mine")), "the route's own key");
        assert_eq!(request.param("ids"), None);

        // A form body, and one that is not text.
        let mut request = wrapped(&serde_json::json!({
            "state": {},
            "contentType": "application/x-www-form-urlencoded",
            "body": "name=Bob",
        }));
        DryRun::of(&mut request).unwrap();
        assert_eq!(request.param("name"), Some(&serde_json::json!("Bob")));
        let mut request = wrapped(&serde_json::json!({ "state": {}, "bodyBase64": "AAE=" }));
        DryRun::of(&mut request).unwrap();
        assert_eq!(request.body().as_ref(), [0, 1]);
        assert_eq!(request.header("content-type"), None);
        // A write without a body.
        let mut request = wrapped(&serde_json::json!({ "state": {} }));
        DryRun::of(&mut request).unwrap();
        assert!(request.body().is_empty());
    }

    /// Over the value itself, as a row stored through SQL keeps its lists as JSON text.
    #[test]
    fn a_string_json_cannot_carry_is_base64_at_its_path() {
        let raw = || CacheValue::Str(b"x\xff".as_slice().into());
        let list = CacheValue::Array([CacheValue::from("eP8="), raw()].into_iter().collect());
        let map = CacheValue::Object([("a.b".into(), raw()), ("n".into(), CacheValue::from(1))].into_iter().collect());
        let row = CacheValue::Array([("tags".into(), list), ("map".into(), map)].into_iter().collect());
        let mut binary = Vec::new();

        let document = carried(&row, &mut Vec::new(), &mut binary).to_json();
        assert_eq!(document, serde_json::json!({"tags": ["eP8=", "eP8="], "map": {"a.b": "eP8=", "n": 1}}));
        assert_eq!(binary, [serde_json::json!(["tags", 1]), serde_json::json!(["map", "a.b"])]);
    }

    #[test]
    fn a_replay_that_does_not_parse_is_refused() {
        for bad in [
            serde_json::json!([]),
            serde_json::json!({}),
            serde_json::json!({ "state": [] }),
            serde_json::json!({ "state": { "users": [] } }),
            serde_json::json!({ "state": { "users": { "u1": "Ada" } } }),
            serde_json::json!({ "state": { "users": { "u1": {} } } }),
            serde_json::json!({ "state": { "users": { "u1": { "$id": "u2" } } } }),
            serde_json::json!({ "state": {}, "base64": [] }),
            serde_json::json!({ "state": {}, "base64": { "users": { "u1": ["spot"] } } }),
            serde_json::json!({ "state": { "users": { "u1": null } }, "base64": { "users": { "u1": ["spot"] } } }),
            serde_json::json!({ "state": { "users": { "u1": { "$id": "u1" } } }, "base64": { "users": { "u1": ["spot"] } } }),
            serde_json::json!({
                "state": { "users": { "u1": { "$id": "u1", "spot": "not base64!" } } },
                "base64": { "users": { "u1": ["spot"] } },
            }),
            serde_json::json!({ "state": {}, "ids": {} }),
            serde_json::json!({ "state": {}, "contentType": 1 }),
            serde_json::json!({ "state": {}, "body": {} }),
            serde_json::json!({ "state": {}, "body": "a", "bodyBase64": "AAE=" }),
            serde_json::json!({ "state": {}, "bodyBase64": "not base64!" }),
        ] {
            let mut request = wrapped(&bad);
            assert!(DryRun::of(&mut request).is_err(), "{bad}");
            assert_eq!(request.body().as_ref(), bad.to_string().as_bytes(), "a refused replay was unwrapped");
        }
        let mut request = wrapped(&serde_json::json!({ "state": {} }));
        request.set_content(Some(REPLAY_CONTENT_TYPE), bytes::Bytes::from_static(b"not json"));
        assert!(DryRun::of(&mut request).is_err());
    }

    /// Inside a dry run the cache is the dry run's own: what PHP cached is not read, saves and
    /// purges are recorded and stay there; outside it, and in a task the dry run spawned, a
    /// purge is refused and counted as before.
    #[utopia_async::test]
    async fn two_dry_runs_never_share_a_version() {
        let backing: Arc<dyn DynAdapter> = Arc::new(Memory::new());
        let cache = Arc::new(Cache::from_dyn(Arc::new(ReadOnlyCache::new(backing, Arc::new(Shadow::default())))));
        let first = DryRun::current(false).scope(cache.lease("k")).await.unwrap();
        let second = DryRun::current(false).scope(cache.lease("k")).await.unwrap();
        assert!(!first.is_empty());
        assert_ne!(first, second, "a copy kept under the first dry run's version would be current in the second");
    }

    #[utopia_async::test]
    async fn a_dry_runs_cache_is_counted_apart_from_the_cache() {
        let backing: Arc<dyn DynAdapter> = Arc::new(Memory::new());
        let name = backing.dyn_name(None).to_owned();
        let cache = ReadOnlyCache::new(backing, Arc::new(Shadow::default()));
        assert_eq!(utopia_cache::Adapter::name(&cache, None), name);
        let inside =
            DryRun::current(false).scope(async { utopia_cache::Adapter::name(&cache, Some("k")).to_owned() }).await;
        assert_eq!(inside, "dry-run");
        assert_ne!(inside, name);
    }

    #[utopia_async::test]
    async fn a_replay_reads_its_state_and_never_the_cache_of_it() {
        use utopia_cache::Adapter;
        let cache = ReadOnlyCache::new(Arc::new(Live), Arc::new(Shadow::default()));
        let wrapped = serde_json::json!({ "state": { "users": { "u1": { "$id": "u1" }, "U2": null } } });
        let (run, _, _) = DryRun::replay(wrapped.to_string().as_bytes(), true).unwrap();
        let key = |entry: &str| format!("default-cache-db:appwrite:_1::collection:{entry}");

        run.scope(async {
            for entry in ["users:u1", "users:u2", "users:query"] {
                assert_eq!(cache.load(&key(entry), 60, "h").await.unwrap(), None, "{entry} was read from the cache");
                assert!(cache.load_versioned(&key(entry)).await.unwrap().value.is_none(), "{entry}");
            }
            for entry in ["users:u3", "targets:u1", "users"] {
                assert_eq!(cache.load(&key(entry), 60, "h").await.unwrap(), Some(CacheValue::from("live")), "{entry}");
            }
            let folded = Cache::from_dyn(Arc::new(ReadOnlyCache::new(Arc::new(Live), Arc::new(Shadow::default()))));
            assert_eq!(
                folded.load(&key("users:U2"), 60, "").await.unwrap(),
                None,
                "a state id the cache folded was read live"
            );
            assert_eq!(folded.load(&key("users:U3"), 60, "").await.unwrap(), Some(CacheValue::from("live")));
        })
        .await;
    }

    #[utopia_async::test]
    async fn a_dry_run_reads_a_versioned_entry_until_it_changes_it() {
        let backing: Arc<dyn DynAdapter> = Arc::new(Memory::new());
        let live = Cache::from_dyn(backing.clone());
        let version = live.load_versioned("doc").await.unwrap().version;
        live.compare_and_swap("doc", &CacheValue::from("live"), &version).await.unwrap().unwrap();
        let cache = Cache::from_dyn(Arc::new(ReadOnlyCache::new(backing.clone(), Arc::new(Shadow::default()))));
        let run = DryRun::current(true);

        run.scope(async {
            let read = cache.load_versioned("doc").await.unwrap();
            assert_eq!(read.value, Some(CacheValue::from("live")));
            assert_ne!(read.version, version, "the version is the dry run's own");
            assert_eq!(cache.load_versioned("never").await.unwrap().value, None);

            assert!(cache.purge("doc", "").await.unwrap());
            let purged = cache.load_versioned("doc").await.unwrap();
            assert_eq!(purged.value, None, "a purged entry was read from the cache");
            assert!(cache.compare_and_swap("doc", &CacheValue::from("dry"), &purged.version).await.unwrap().is_some());
            assert_eq!(cache.load_versioned("doc").await.unwrap().value, Some(CacheValue::from("dry")));
        })
        .await;
        assert_eq!(live.load_versioned("doc").await.unwrap().value, Some(CacheValue::from("live")));
    }

    /// A live cache that holds `live` under every key and field, in every form it is read in.
    struct Live;

    impl utopia_cache::Adapter for Live {
        async fn load(&self, _: &str, _: i64, _: &str) -> utopia_cache::Result<Option<CacheValue>> {
            Ok(Some(CacheValue::from("live")))
        }

        async fn save(&self, _: &str, _: &CacheValue, _: &str, _: i64) -> utopia_cache::Result<bool> {
            Ok(true)
        }

        async fn touch(&self, _: &str, _: &str) -> utopia_cache::Result<bool> {
            Ok(true)
        }

        async fn list(&self, _: &str) -> utopia_cache::Result<Vec<String>> {
            Ok(vec!["live".to_owned()])
        }

        async fn purge(&self, _: &str, _: &str) -> utopia_cache::Result<bool> {
            Ok(true)
        }

        async fn flush(&self) -> utopia_cache::Result<bool> {
            Ok(true)
        }

        async fn ping(&self) -> utopia_cache::Result<bool> {
            Ok(true)
        }

        async fn size(&self) -> utopia_cache::Result<i64> {
            Ok(1)
        }

        fn name(&self, _: Option<&str>) -> &str {
            "live"
        }

        async fn load_many(&self, _: &str, _: &[&str], _: i64) -> utopia_cache::Result<Fields> {
            Ok(Fields::from([("f".to_owned(), CacheValue::from("live"))]))
        }

        async fn load_bytes(&self, _: &str, _: &str) -> utopia_cache::Result<Option<Vec<u8>>> {
            Ok(Some(b"live".to_vec()))
        }
    }

    #[utopia_async::test]
    async fn a_dry_run_lists_and_loads_many_and_bytes_live_until_it_changes_the_key() {
        use utopia_cache::Adapter;
        let cache = ReadOnlyCache::new(Arc::new(Live), Arc::new(Shadow::default()));
        let run = DryRun::current(true);

        run.scope(async {
            assert_eq!(cache.list("k").await.unwrap(), ["live"]);
            assert_eq!(
                cache.load_many("k", &["f"], 60).await.unwrap(),
                Fields::from([("f".to_owned(), CacheValue::from("live"))])
            );
            assert_eq!(cache.load_bytes("k", "f").await.unwrap(), Some(b"live".to_vec()));

            assert!(cache.purge("k", "").await.unwrap());
            assert!(cache.list("k").await.unwrap().is_empty(), "a purged key was listed from the cache");
            assert!(
                cache.load_many("k", &["f"], 60).await.unwrap().is_empty(),
                "a purged key was loaded from the cache"
            );
            assert_eq!(cache.load_bytes("k", "f").await.unwrap(), None, "a purged key's bytes came from the cache");
            assert_eq!(cache.list("other").await.unwrap(), ["live"]);
        })
        .await;
    }

    #[utopia_async::test]
    async fn a_dry_run_reads_the_cache_it_has_not_changed_and_a_task_outside_it_is_refused() {
        let backing: Arc<dyn DynAdapter> = Arc::new(Memory::new());
        Cache::from_dyn(backing.clone()).save("k", &CacheValue::from("v"), "", 0).await.unwrap();
        let shadow = Arc::new(Shadow::default());
        let cache = Arc::new(Cache::from_dyn(Arc::new(ReadOnlyCache::new(backing.clone(), shadow.clone()))));
        let run = DryRun::current(true);

        let spawned = run
            .scope(async {
                // A key the dry run has not changed is read as a live request reads it.
                assert_eq!(cache.load("k", 60, "").await.unwrap(), Some(CacheValue::from("v")));
                assert!(cache.supports_versioning());
                assert!(cache.purge("k", "").await.unwrap());
                assert_eq!(cache.load("k", 60, "").await.unwrap(), None, "a purged key was read from the cache");
                assert!(cache.purge("k", "field").await.unwrap());
                // A save is read back, field by field, and a lease taken before a purge is void.
                assert!(cache.save("k", &CacheValue::from("w"), "", 0).await.unwrap());
                assert!(cache.save("k", &CacheValue::from("x"), "field", 0).await.unwrap());
                assert_eq!(cache.load("k", 60, "").await.unwrap(), Some(CacheValue::from("w")));
                assert_eq!(cache.load("k", 60, "field").await.unwrap(), Some(CacheValue::from("x")));
                // So is a batch.
                let batch =
                    Fields::from([("a".to_owned(), CacheValue::from("1")), ("b".to_owned(), CacheValue::from("2"))]);
                assert!(cache.save_many("many", &batch, 0).await.unwrap());
                assert_eq!(cache.load_many("many", 60, &[]).await.unwrap(), batch);
                assert_eq!(cache.load_many("many", 60, &["b", "none"]).await.unwrap().len(), 1);
                let lease = cache.lease("other").await.unwrap();
                assert!(!lease.is_empty());
                assert!(cache.purge("other", "").await.unwrap());
                assert!(!cache.save_with_lease("other", &CacheValue::from("stale"), "", &lease).await.unwrap());
                let lease = cache.lease("other").await.unwrap();
                assert!(cache.save_with_lease("other", &CacheValue::from("fresh"), "f", &lease).await.unwrap());
                let cache = cache.clone();
                // A task the dry run spawns is not part of it, even awaited inside it.
                utopia_async::spawn(async move { cache.purge("spawned", "").await }).await
            })
            .await;
        assert!(!spawned.unwrap().unwrap(), "a task outside the dry run purged");
        assert_eq!(shadow.blocked(Blocked::Cache), 1);
        let effects = run.effects();
        assert_eq!(effects["cache"]["purged"], serde_json::json!(["k", "k field", "other"]));
        assert_eq!(effects["cache"]["saved"], serde_json::json!(["k", "k field", "many a", "many b", "other f"]));
        assert!(!effects.to_string().contains("fresh"), "the effects carry a cached value");

        assert!(!cache.purge("k", "").await.unwrap());
        assert_eq!(shadow.blocked(Blocked::Cache), 2);
        assert_eq!(cache.load("k", 60, "").await.unwrap(), Some(CacheValue::from("v")), "the entry was purged");
        assert_eq!(cache.load("other", 60, "f").await.unwrap(), None, "a dry run's save reached the cache");
        assert_eq!(run.effects()["cache"], effects["cache"]);
        // Another dry run has changed nothing yet.
        let other = DryRun::current(false);
        assert_eq!(other.scope(cache.load("k", 60, "")).await.unwrap(), Some(CacheValue::from("v")));
    }
}
