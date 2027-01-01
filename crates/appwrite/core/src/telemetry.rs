//! The API's metrics, under PHP's instrument names, and its slow-request log.

use std::collections::VecDeque;
use std::fmt::{self, Write as _};
use std::future::Future;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use utopia_cache::redis;
use utopia_cache::redis::aio::ConnectionLike;
use utopia_telemetry::{Counter, Histogram, NoTelemetry, Telemetry, UpDownCounter, Value};

use crate::cache_health::{Health, ServingConnection};
use crate::cache_socket::CacheSocket;
use crate::config::Config;
use crate::database::documents::User;

mod security;
pub use security::SecurityInstruments;

/// utopia-php/http's `http.server.request.duration` buckets, in seconds.
const DURATION_BUCKETS: [f64; 14] = [0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0];

/// OTLP to `telemetry_endpoint`, or [`NoTelemetry`] without one.
pub fn from_config(config: &Config) -> Arc<dyn Telemetry> {
    let Some(endpoint) = config.telemetry_endpoint.as_deref() else {
        return Arc::new(NoTelemetry);
    };
    let instance = utopia_system::env("HOSTNAME").unwrap_or_else(|| "localhost".to_owned());
    match utopia_telemetry::OpenTelemetry::new(endpoint, &config.edition, &config.telemetry_service, &instance) {
        Ok(telemetry) => {
            telemetry.install();
            tracing::info!(
                endpoint,
                namespace = config.edition,
                service = config.telemetry_service,
                "exporting metrics"
            );
            Arc::new(telemetry)
        }
        Err(e) => {
            tracing::error!(endpoint, error = %e, "metrics endpoint refused: no metrics are exported");
            Arc::new(NoTelemetry)
        }
    }
}

/// The operation whose timeout was returned to the list caller.
#[derive(Clone, Copy)]
pub enum ListTimeoutStage {
    Parent,
    Tenant,
    Graph,
    Cursor,
    Page,
    Count,
    Refusal,
}

/// utopia-php/http's server instruments.
#[derive(Clone)]
pub struct HttpInstruments {
    request_duration: Histogram,
    /// `http.server.request.pool_wait`: how long a request waited for database connections,
    /// all its pops together. Not in PHP.
    pool_wait: Histogram,
    active_requests: UpDownCounter,
    request_body_size: Histogram,
    response_body_size: Histogram,
    /// 401s by route and the kinds of credential the request carried ([`auth_scheme`]), so the
    /// share a credential kind is refused can be compared with PHP's. Not in PHP.
    unauthorized: Counter,
    /// Where a write's time went ([`WritePart`]), by method and route. Not in PHP.
    write_parts: Histogram,
    /// Credentials, refusals, sign-in attempts and abuse limits, under PHP's names.
    security: SecurityInstruments,
    pub(crate) list_timeouts: Option<utopia_telemetry::Counter>,
}

/// The error type an error response answered (`ErrorType::name`), left in the response's
/// extensions for the metrics layer.
#[derive(Clone, Copy)]
pub struct ErrorKind(pub &'static str);

/// The credential headers by kind, in the order and with the names PHP's shadow transport logs
/// them (`Transport::CREDENTIALS`): the kinds name the header present, never its value.
const CREDENTIALS: [(&str, &[&str]); 4] = [
    ("key", &["x-appwrite-key"]),
    ("jwt", &["x-appwrite-jwt"]),
    ("session", &["x-appwrite-session", "cookie", "x-fallback-cookies"]),
    ("bearer", &["authorization"]),
];

/// The kinds of credential a request carries, by header presence, joined with `+`
/// (`bearer`, `key+session`, ...), or `none`. At most 15 values.
pub fn auth_scheme(header: impl Fn(&str) -> bool) -> String {
    let kinds: Vec<&str> =
        CREDENTIALS.iter().filter(|(_, names)| names.iter().any(|name| header(name))).map(|(kind, _)| *kind).collect();
    if kinds.is_empty() { "none".to_owned() } else { kinds.join("+") }
}

/// Left in the response's extensions by the lifecycle for the metrics layer.
#[derive(Clone, Default)]
pub struct Matched {
    /// `None` when no route matched: utopia-php/http then records no `http.route`.
    pub route: Option<&'static str>,
    pub project: String,
    /// The request's user, for the slow-request log.
    pub user: UserSize,
    /// `default` or `admin` (`X-Appwrite-Mode`); empty before the mode is resolved.
    pub mode: &'static str,
    /// The route logs the refusals it answers ([`log_refused`]).
    pub log_refusals: bool,
    /// The stored password, on a password sign-in that looked for one.
    pub password: Option<PasswordCheck>,
    /// The credential the request resolved to, for the access log.
    pub auth: Authenticated,
    /// The containers its path names, for the access log.
    pub resources: Resources,
}

/// The credential a request's context resolved to ([`crate::platform::Context::authenticated`]),
/// as the access log ([`log_access`]) names it: what authenticated it, not which headers it
/// carried ([`auth_scheme`]). Whether the credential was accepted is the answer's status.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Authenticated {
    /// `none` (a guest), `session`, `jwt`, `key`, or `bearer` and `other` for a user an edition's
    /// own credential resolved. Empty when the request's credentials were never resolved.
    pub scheme: &'static str,
    /// A key's type ([`crate::auth::KeyType::name`]).
    pub key_type: Option<&'static str>,
    /// A stored key's `$id` (standard, organization and account keys); never its secret.
    pub key_id: Option<String>,
    /// The ID of the user the request acts as: the impersonated user while impersonating, as
    /// audits record it. Empty for a guest and for a key that names no user.
    pub user: String,
    /// The ID of the user impersonating [`Self::user`], while impersonating.
    pub impersonator: Option<String>,
}

/// The containers a request's path names, for the access log ([`log_access`]): its database,
/// collection (or table) and bucket IDs. Never a document's, row's, file's or user's ID.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Resources {
    /// `databaseId`.
    pub database: Option<String>,
    /// `collectionId`, or `tableId`: the same container under the TablesDB API.
    pub collection: Option<String>,
    /// `bucketId`.
    pub bucket: Option<String>,
}

impl Resources {
    /// The containers of a matched route's path parameters, as `path` reads each by name. Only
    /// path parameters: never the query's or the body's.
    pub fn of<'a>(path: impl Fn(&str) -> Option<&'a str>) -> Self {
        let param = |names: &[&str]| {
            names.iter().find_map(|name| path(name)).filter(|value| !value.is_empty()).map(str::to_owned)
        };
        Self {
            database: param(&["databaseId"]),
            collection: param(&["collectionId", "tableId"]),
            bucket: param(&["bucketId"]),
        }
    }
}

/// Left in the request context's extensions by the `user` resource: the CE credential that
/// resolved its user, `session`, `jwt` or an account `key`.
#[derive(Clone, Copy)]
pub struct UserCredential(pub &'static str);

/// What a password sign-in logs of the stored password it checked.
#[derive(Clone, Copy)]
pub struct PasswordCheck {
    /// A name of [`crate::auth::proofs::hash_kind`], never the row's own text.
    pub kind: &'static str,
    /// Why the password was refused without being compared: `missing` for a row that stores
    /// none, `unreadable` for one that does not decrypt, `failed` for a check that failed.
    pub check: Option<&'static str>,
}

/// A request's user as the slow-request log names it: its ID and how many
/// sub-query documents its cached document holds. Never their values.
#[derive(Clone, Default)]
pub struct UserSize {
    pub id: String,
    pub sessions: usize,
    pub targets: usize,
    pub memberships: usize,
}

impl From<&User> for UserSize {
    /// Counted without typing the user's sessions or targets.
    fn from(user: &User) -> Self {
        Self {
            id: user.id.clone(),
            sessions: user.sessions.count(),
            targets: user.targets.count(),
            memberships: user.memberships.len(),
        }
    }
}

pub struct Served<'a> {
    pub method: &'a str,
    pub scheme: &'a str,
    pub route: Option<&'static str>,
    pub status: u16,
    pub request_size: usize,
    pub response_size: usize,
    pub duration: Duration,
    /// How long it waited for database connections.
    pub pool_wait: Duration,
    /// Why this process declined it, when PHP answered it ([`crate::fallback::Forwarded`]).
    pub forwarded: Option<&'a str>,
    /// Why this process declined it, when PHP never answered it.
    pub undelivered: Option<&'a crate::fallback::Undelivered>,
    /// The kinds of credential it carried ([`auth_scheme`]).
    pub auth: &'a str,
}

impl HttpInstruments {
    pub fn new(telemetry: &dyn Telemetry) -> Self {
        Self {
            list_timeouts: None,
            request_duration: telemetry.histogram(
                "http.server.request.duration",
                Some("s"),
                None,
                Some(&DURATION_BUCKETS),
            ),
            pool_wait: telemetry.histogram("http.server.request.pool_wait", Some("s"), None, Some(&DURATION_BUCKETS)),
            active_requests: telemetry.up_down_counter("http.server.active_requests", Some("{request}"), None),
            request_body_size: telemetry.histogram("http.server.request.body.size", Some("By"), None, None),
            response_body_size: telemetry.histogram("http.server.response.body.size", Some("By"), None, None),
            unauthorized: telemetry.counter("http.server.unauthorized", Some("{request}"), None),
            write_parts: telemetry.histogram("http.server.write.part.duration", Some("s"), None, Some(&PART_BUCKETS)),
            security: SecurityInstruments::new(telemetry),
        }
    }

    pub fn list_timeouts_enabled(&self) -> bool {
        self.list_timeouts.is_some()
    }

    pub(crate) fn list_timeout(&self, served: &Served<'_>, stage: Option<ListTimeoutStage>) {
        let Some(counter) = &self.list_timeouts else { return };
        if served.method != "GET"
            || served.route != Some("/v1/databases/:databaseId/collections/:collectionId/documents")
        {
            return;
        }
        let source = if served.forwarded.is_some() {
            "forwarded"
        } else {
            match stage {
                Some(ListTimeoutStage::Parent) => "parent",
                Some(ListTimeoutStage::Tenant) => "tenant",
                Some(ListTimeoutStage::Graph) => "graph",
                Some(ListTimeoutStage::Cursor) => "cursor",
                Some(ListTimeoutStage::Page) => "page",
                Some(ListTimeoutStage::Count) => "count",
                Some(ListTimeoutStage::Refusal) => "refusal",
                None => "unknown",
            }
        };
        counter.add(1, &[("source", Value::from(source))]);
    }

    /// The request stays active until the guard drops, completed or cancelled.
    pub fn started(&self, method: &str, scheme: &str) -> Active {
        self.active_requests.add(1, &active(method, scheme));
        Active { counter: self.active_requests.clone(), method: method.to_owned(), scheme: scheme.to_owned() }
    }

    pub fn ended(&self, served: &Served<'_>) {
        let mut attributes =
            vec![("url.scheme", Value::from(served.scheme)), ("http.request.method", Value::from(served.method))];
        if let Some(route) = served.route {
            attributes.push(("http.route", Value::from(route)));
        }
        attributes.push(("http.response.status_code", Value::Int(i64::from(served.status))));
        self.request_duration.record(served.duration.as_secs_f64(), &attributes);
        self.pool_wait.record(served.pool_wait.as_secs_f64(), &attributes);
        self.request_body_size.record(served.request_size as f64, &attributes);
        self.response_body_size.record(served.response_size as f64, &attributes);
        if served.status == 401 {
            let mut attributes = vec![("http.request.method", Value::from(served.method))];
            if let Some(route) = served.route {
                attributes.push(("http.route", Value::from(route)));
            }
            attributes.push(("auth.scheme", Value::from(served.auth)));
            self.unauthorized.add(1, &attributes);
        }
    }

    /// Records the security counters of a request this process answered, with the error type it
    /// was answered with ([`SecurityInstruments::answered`]).
    pub fn security(&self, served: &Served<'_>, error: Option<ErrorKind>) {
        self.security.answered(served, error);
    }

    /// Records where a write's time went ([`write_parts`]): a `POST`, `PUT`, `PATCH` or
    /// `DELETE` this process answered (not one PHP answered).
    pub fn write_ended(&self, served: &Served<'_>, pools: &utopia_pools::Timings) {
        if !matches!(served.method, "POST" | "PUT" | "PATCH" | "DELETE") || served.forwarded.is_some() {
            return;
        }
        let Some(route) = served.route else { return };
        for (part, took) in write_parts(served.duration, pools) {
            let attributes = [
                ("http.request.method", Value::from(served.method)),
                ("http.route", Value::from(route)),
                ("part", Value::from(part.name())),
            ];
            self.write_parts.record(took.as_secs_f64(), &attributes);
        }
    }
}

/// `http.server.write.part.duration`'s buckets: finer than [`DURATION_BUCKETS`] under 250 ms,
/// where a write's parts fall.
const PART_BUCKETS: [f64; 12] = [0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.15, 0.25, 0.5, 1.0];

/// The console's pool: the platform's documents (projects, keys, platforms, ...).
const CONSOLE_POOL: &str = "console";

/// A part of a write's time ([`write_parts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WritePart {
    /// Waiting for a connection, any pool.
    PoolWait,
    /// Holding a console connection: the platform's documents.
    Console,
    /// The project's database calls (`createDocuments`, `getSequences`, ...), each until it ends.
    Queries,
    /// `BEGIN` and `COMMIT`, which no call times.
    Commit,
    /// Holding a project database connection outside its calls and the commit: the work done
    /// between statements of a transaction.
    Held,
    /// The rest: holding no connection.
    Other,
}

impl WritePart {
    pub fn name(self) -> &'static str {
        match self {
            WritePart::PoolWait => "pool_wait",
            WritePart::Console => "console",
            WritePart::Queries => "queries",
            WritePart::Commit => "commit",
            WritePart::Held => "held",
            WritePart::Other => "other",
        }
    }
}

/// How long `commit_ms` on the slow line names: `BEGIN` and `COMMIT`.
fn commit(pools: &utopia_pools::Timings) -> Duration {
    pools
        .phases()
        .iter()
        .filter(|p| matches!(p.phase(), utopia_database::phase::SQL_BEGIN | utopia_database::phase::SQL_COMMIT))
        .map(|p| p.took())
        .sum()
}

/// A request's `total` time in [`WritePart`]s. Connections held at once (a console read beside
/// a project's) overlap, so the parts can add up to more than `total`; `other` is what no
/// connection was held for.
pub fn write_parts(total: Duration, pools: &utopia_pools::Timings) -> [(WritePart, Duration); 6] {
    let (mut console, mut project, mut wait, mut covered) =
        (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    for pool in pools.pools() {
        wait += pool.wait();
        // `held` counts the wait of the pops that took a connection only: a failed pop's wait
        // is in `wait` alone.
        covered += pool.held() + pool.failed_wait();
        let held = pool.held().saturating_sub(pool.wait().saturating_sub(pool.failed_wait()));
        if pool.name() == CONSOLE_POOL { console += held } else { project += held }
    }
    let queries: Duration = pools.calls().iter().filter(|c| c.pool() != CONSOLE_POOL).map(|c| c.took()).sum();
    let commit = commit(pools);
    let queries = queries.min(project);
    let commit = commit.min(project - queries);
    let held = project - queries - commit;
    [
        (WritePart::PoolWait, wait),
        (WritePart::Console, console),
        (WritePart::Queries, queries),
        (WritePart::Commit, commit),
        (WritePart::Held, held),
        (WritePart::Other, total.saturating_sub(covered)),
    ]
}

/// How many [`log_unauthorized`] lines a process writes a second at most: any client can send
/// a credential header, so the lines are bounded; the counter still counts every 401.
const UNAUTHORIZED_LOGS: u64 = 10;

/// The second [`log_unauthorized`] last wrote in (high 44 bits, since [`EPOCH`]) and how many
/// lines it wrote in it (low 20).
static UNAUTHORIZED_LOGGED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static EPOCH: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

/// Whether a line may be written in the second `now` (seconds since [`EPOCH`]): at most
/// `most` a second.
fn within_budget(logged: &std::sync::atomic::AtomicU64, now: u64, most: u64) -> bool {
    use std::sync::atomic::Ordering;
    let mut current = logged.load(Ordering::Relaxed);
    loop {
        let (second, count) = (current >> 20, current & 0xF_FFFF);
        // A caller that read the clock before another wrote a later second counts against that
        // second: the stored second never goes back.
        let (second, next) = if now > second { (now, 1) } else { (second, count + 1) };
        if next > most {
            return false;
        }
        match logged.compare_exchange_weak(current, (second << 20) | next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return true,
            Err(actual) => current = actual,
        }
    }
}

/// Logs a 401 answered to a request that carried a credential (a guest's are only counted),
/// with the kinds it carried and the error type: never a credential's value. At most
/// [`UNAUTHORIZED_LOGS`] a second.
pub fn log_unauthorized(served: &Served<'_>, project: &str, request_mode: &str, error: Option<ErrorKind>) {
    if served.status != 401 || served.auth == "none" {
        return;
    }
    if !within_budget(&UNAUTHORIZED_LOGGED, EPOCH.elapsed().as_secs(), UNAUTHORIZED_LOGS) {
        return;
    }
    tracing::info!(
        method = served.method,
        route = served.route.unwrap_or(""),
        project,
        request_mode,
        auth = served.auth,
        error = error.map_or("", |e| e.0),
        "unauthorized"
    );
}

pub struct Active {
    counter: UpDownCounter,
    method: String,
    scheme: String,
}

impl Drop for Active {
    fn drop(&mut self) {
        self.counter.add(-1, &active(&self.method, &self.scheme));
    }
}

fn active<'a>(method: &'a str, scheme: &'a str) -> [(&'static str, Value<'a>); 2] {
    [("http.request.method", Value::from(method)), ("url.scheme", Value::from(scheme))]
}

/// How many [`log_refused`] lines a process writes a second at most for each error type: any
/// client can cause refusals, and a flood of one type must not hide another. The dropped ones are
/// counted, and `rust.writes.results` still counts every refused write.
const REFUSED_LOGS: u64 = 10;

static REFUSED_LOGGED: std::sync::Mutex<Refusals> =
    std::sync::Mutex::new(Refusals { second: 0, seen: std::collections::BTreeMap::new() });

/// The refusals seen in one second (since [`EPOCH`]), by error type.
struct Refusals {
    second: u64,
    seen: std::collections::BTreeMap<&'static str, u64>,
}

impl Refusals {
    /// Counts a refusal with `error` in the second `now`: whether its line may be written, and
    /// the types the last counted second dropped lines of, with how many and how many seconds ago
    /// that was. A stale `now` counts against the current second, as in [`within_budget`].
    fn admit(&mut self, error: &'static str, now: u64) -> (bool, Vec<(&'static str, u64, u64)>) {
        let mut dropped = Vec::new();
        if now > self.second {
            let ago = now - self.second;
            self.second = now;
            dropped = std::mem::take(&mut self.seen)
                .into_iter()
                .filter(|(_, seen)| *seen > REFUSED_LOGS)
                .map(|(error, seen)| (error, seen - REFUSED_LOGS, ago))
                .collect();
        }
        let seen = self.seen.entry(error).or_default();
        *seen += 1;
        (*seen <= REFUSED_LOGS, dropped)
    }
}

/// Logs a 4xx or 5xx this process answered itself, by its error type (`unknown` for a response
/// that carries none): never the error's message or anything of the request but its project. A
/// password sign-in adds the kind of the stored password, and whether its check failed. At most [`REFUSED_LOGS`] a second for
/// each type; the next refusal in a later second logs how many were dropped, and how long ago.
pub fn log_refused(
    served: &Served<'_>,
    project: &str,
    request_mode: &str,
    error: Option<ErrorKind>,
    password: Option<PasswordCheck>,
) {
    if served.status < 400 || served.forwarded.is_some() {
        return;
    }
    let error = error.map_or("unknown", |e| e.0);
    let (admitted, dropped) = REFUSED_LOGGED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .admit(error, EPOCH.elapsed().as_secs());
    for (error, count, seconds_ago) in dropped {
        tracing::info!(error, count, seconds_ago, "refusal lines dropped");
    }
    if !admitted {
        return;
    }
    tracing::info!(
        method = served.method,
        route = served.route.unwrap_or(""),
        project,
        request_mode,
        status = served.status,
        error,
        password_kind = password.map(|check| check.kind),
        password_check = password.and_then(|check| check.check),
        "request refused"
    );
}

/// How many [`log_signed_in`] lines a process writes a second at most.
const SIGNED_IN_LOGS: u64 = 10;

/// The second [`log_signed_in`] last wrote in, as [`UNAUTHORIZED_LOGGED`].
static SIGNED_IN_LOGGED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Logs a password sign-in this process completed, by its project: nothing of the user. At most
/// [`SIGNED_IN_LOGS`] a second; `rust.writes.results` counts them all.
pub fn log_signed_in(served: &Served<'_>, project: &str) {
    if served.status >= 400 || served.forwarded.is_some() {
        return;
    }
    if within_budget(&SIGNED_IN_LOGGED, EPOCH.elapsed().as_secs(), SIGNED_IN_LOGS) {
        tracing::info!(route = served.route.unwrap_or(""), project, "password sign-in completed");
    }
}

/// The longest `User-Agent` the access log writes, in bytes: a longer one is cut.
const USER_AGENT_LOGGED: usize = 512;

/// What the access log ([`log_access`]) writes of a request besides what [`Served`] holds.
/// Never a credential, a cookie, a header's value other than the user agent, or the query string.
pub struct Access<'a> {
    /// `X-Request-Id` ([`crate::request_id`]).
    pub id: &'a str,
    /// The trace ID of a valid incoming `traceparent` ([`crate::request_id::trace_id`]).
    pub trace_id: Option<&'a str>,
    /// The client's address, as the request context reads it ([`crate::network::client_ip`]).
    pub ip: &'a str,
    pub user_agent: &'a str,
    /// The host the request was sent to.
    pub host: &'a str,
    pub project: &'a str,
    /// The credential the request resolved to, and the user it acts as.
    pub auth: &'a Authenticated,
    /// The containers its path names.
    pub resources: &'a Resources,
    /// The error type of the error answered (`ErrorType::name`), if any.
    pub error: Option<&'static str>,
    /// The request's body, in bytes.
    pub request_body_size: usize,
    /// The response's body as sent (after compression), in bytes.
    pub response_body_size: usize,
    /// `default` or `admin`; empty before the mode was resolved.
    pub mode: &'a str,
}

/// The credential the access line names for `served`, which resolved to `resolved`
/// ([`Authenticated::scheme`]): `none` when it was never resolved, unless PHP answered a request
/// that carried credentials this process never resolved, which is `unknown` (PHP's own line
/// names it).
pub fn access_scheme(served: &Served<'_>, resolved: &'static str) -> &'static str {
    match resolved {
        "" | "none" if served.forwarded.is_some() && served.auth != "none" => "unknown",
        "" => "none",
        resolved => resolved,
    }
}

/// Whether the access log writes `served`, whose credential is `scheme` ([`access_scheme`]):
/// every request but a successful `GET` a credential authenticated, of which the share `sample`
/// (0 to 1) is, as `draw` (a uniform `u32`) falls. A guest's request is always written.
pub fn access_logged(served: &Served<'_>, scheme: &str, sample: f64, draw: impl FnOnce() -> u32) -> bool {
    let authenticated = !matches!(scheme, "none" | "unknown");
    let authenticated_read = served.method == "GET" && (200..300).contains(&served.status) && authenticated;
    !authenticated_read || sample >= 1.0 || (sample > 0.0 && f64::from(draw()) < sample * 4_294_967_296.0)
}

/// `value` cut to at most `most` bytes, on a character boundary.
fn cut(value: &str, most: usize) -> &str {
    if value.len() <= most {
        return value;
    }
    let mut end = most;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

/// Writes one line for a request answered (`_APP_RUST_ACCESS_LOG`), whatever its status, with
/// OpenTelemetry's field names: its route's template (`http.route`), never its path or query.
/// One PHP answered ([`crate::fallback`]) is `forwarded`, so it can be told from PHP's own line.
/// `auth.scheme` names the credential that authenticated it ([`access_scheme`]), `key.id` the
/// stored key's ID, `impersonator.id` the user impersonating `user.id`; `auth.credentials` the
/// credential headers it carried. `error.type` names an error this process answered, never PHP's.
/// The path's containers are `database.id`, `collection.id` and `bucket.id`. A field without a
/// value is left out. A successful `GET` a credential authenticated is written at the rate
/// `sample` ([`access_logged`]).
pub fn log_access(served: &Served<'_>, access: &Access<'_>, sample: f64) {
    let auth = access.auth;
    let scheme = access_scheme(served, auth.scheme);
    if !access_logged(served, scheme, sample, || getrandom::u32().unwrap_or(0)) {
        return;
    }
    let duration_ms = (served.duration.as_secs_f64() * 1_000_000.0).round() / 1_000.0;
    // PHP's answer keeps the error type of the refusal it was sent on for, not PHP's own.
    let error = access.error.filter(|_| served.status >= 400 && served.forwarded.is_none());
    let resources = access.resources;
    // The line has the request span's fields of its own: written without the span.
    outside_current_span(|| {
        tracing::info!(
            request.id = access.id,
            trace_id = access.trace_id,
            client.ip = access.ip,
            user_agent.original = cut(access.user_agent, USER_AGENT_LOGGED),
            http.host = access.host,
            http.request.method = served.method,
            http.route = served.route.unwrap_or(""),
            http.response.status_code = served.status,
            "error.type" = error,
            http.request.body.size = access.request_body_size,
            http.response.body.size = access.response_body_size,
            project.id = access.project,
            database.id = resources.database.as_deref(),
            collection.id = resources.collection.as_deref(),
            bucket.id = resources.bucket.as_deref(),
            user.id = auth.user,
            impersonator.id = auth.impersonator.as_deref(),
            auth.scheme = scheme,
            "key.type" = auth.key_type,
            key.id = auth.key_id.as_deref(),
            auth.credentials = served.auth,
            request.mode = access.mode,
            duration_ms,
            forwarded = served.forwarded.is_some(),
            "access"
        );
    });
}

/// Runs `write` with the current span exited, so the lines it writes carry no `span`; the span
/// is entered again after, even if `write` panics.
fn outside_current_span(write: impl FnOnce()) {
    struct Reenter(Option<tracing::Id>);
    impl Drop for Reenter {
        fn drop(&mut self) {
            if let Some(id) = &self.0 {
                tracing::dispatcher::get_default(|dispatch| dispatch.enter(id));
            }
        }
    }
    let current = tracing::Span::current().id();
    if let Some(id) = &current {
        tracing::dispatcher::get_default(|dispatch| dispatch.exit(id));
    }
    let _reenter = Reenter(current);
    write();
}

/// What makes an answer slow ([`slow`]). PHP: `SLOW_REQUEST_THRESHOLD`.
pub const SLOW_ANSWER: Duration = Duration::from_secs(15);

/// How long the request held database connections, without its waits for them: added up over
/// those held at once.
pub fn connected(pools: &utopia_pools::Timings) -> Duration {
    pools.held().saturating_sub(pools.wait())
}

/// The longest call the request made on a database connection.
pub fn longest_call(pools: &utopia_pools::Timings) -> Duration {
    pools.calls().iter().map(|call| call.longest()).max().unwrap_or_default()
}

/// Whether an answer after `total` was slow: it took over [`SLOW_ANSWER`] and `worked` for as
/// long, or (`timed_out`) the database stopped it at `limit`, the limit every statement has. A
/// request that only waited for a connection is not, nor one a shorter limit of its own stopped:
/// its [`longest_call`] ended before `limit`, of which 1 % is left for the clocks.
///
/// `worked` is the time on database connections ([`connected`]), or `total` after a synchronous
/// execution returned ([`crate::platform::ExecutionStatus`]).
pub fn slow(total: Duration, worked: Duration, longest: Duration, timed_out: bool, limit: Duration) -> bool {
    (total > SLOW_ANSWER && worked > SLOW_ANSWER) || (timed_out && !limit.is_zero() && longest >= limit * 99 / 100)
}

pub fn log_if_slow(
    threshold: Duration,
    served: &Served<'_>,
    project: &str,
    request_mode: &str,
    user: &UserSize,
    pools: &utopia_pools::Timings,
) {
    if threshold.is_zero() || served.duration <= threshold {
        return;
    }
    let total = served.duration;
    let wait = pools.wait();
    // `held` includes `wait`.
    let database = pools.held().saturating_sub(wait);
    let other = total.saturating_sub(pools.held());
    tracing::warn!(
        method = served.method,
        route = served.route.unwrap_or(""),
        project,
        request_mode,
        user = user.id,
        user_sessions = user.sessions,
        user_targets = user.targets,
        user_memberships = user.memberships,
        status = served.status,
        forwarded = served.forwarded.unwrap_or(""),
        undelivered = served.undelivered.map(|undelivered| undelivered.reason.as_str()),
        undelivered_kind = served.undelivered.map(|undelivered| undelivered.kind),
        total_ms = millis(total),
        pool_wait_ms = millis(wait),
        database_ms = millis(database),
        other_ms = millis(other),
        commit_ms = millis(commit(pools)),
        connections = pools.pops(),
        pools = %ByPool(&pools.pools()),
        calls = %ByCall(&pools.calls()),
        phases = %ByPhase(&pools.phases()),
        "slow request"
    );
}

/// Logs a request dropped before it finished (the client gave up) once it ran past `threshold`,
/// with the same split of its time as [`log_if_slow`].
pub fn log_unfinished(
    threshold: Duration,
    total: Duration,
    method: &str,
    path: &str,
    project: &str,
    pools: &utopia_pools::Timings,
) {
    if threshold.is_zero() || total <= threshold {
        return;
    }
    let wait = pools.wait();
    tracing::warn!(
        method,
        path,
        project,
        total_ms = millis(total),
        pool_wait_ms = millis(wait),
        database_ms = millis(pools.held().saturating_sub(wait)),
        other_ms = millis(total.saturating_sub(pools.held())),
        connections = pools.pops(),
        pools = %ByPool(&pools.pools()),
        calls = %ByCall(&pools.calls()),
        phases = %ByPhase(&pools.phases()),
        "slow request dropped unfinished"
    );
}

/// Each pool's share of a request's `connections`, `database_ms` and `pool_wait_ms`, as
/// `console{connections:1,database_ms:2,pool_wait_ms:0},database_db_main{...}`, in the order
/// the request first reached them: one value to a log parser, with no field of its own. A byte of a name
/// other than a letter, a digit, `_`, `-` or `.` is percent-encoded. A
/// share in milliseconds is the running total's growth, so the shares add up to the request's
/// own field.
struct ByPool<'a>(&'a [utopia_pools::PoolTimings]);

impl fmt::Display for ByPool<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (mut database, mut wait) = (Duration::ZERO, Duration::ZERO);
        for (i, pool) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            let (database_before, wait_before) = (millis(database), millis(wait));
            database += pool.held().saturating_sub(pool.wait());
            wait += pool.wait();
            name(f, pool.name())?;
            write!(
                f,
                "{{connections:{},database_ms:{},pool_wait_ms:{}}}",
                pool.pops(),
                millis(database) - database_before,
                millis(wait) - wait_before,
            )?;
        }
        Ok(())
    }
}

/// Each kind of database call a request made on each pool, as
/// `find@database_db_main{calls:2,ms:80,max_ms:50},getDocument@console{...}`, in the order the
/// request first made them: the call's name (`find`, `count`, `getDocument`...), the pool, how
/// many, their total time and the longest, each without the wait for its connection. Names only:
/// never a value, a query or SQL.
struct ByCall<'a>(&'a [utopia_pools::CallTimings]);

impl fmt::Display for ByCall<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, call) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            name(f, call.event())?;
            f.write_str("@")?;
            name(f, call.pool())?;
            write!(f, "{{calls:{},ms:{},max_ms:{}}}", call.calls(), millis(call.took()), millis(call.longest()))?;
        }
        Ok(())
    }
}

/// The steps of the request's reads, as `sql_bind{count:1,ms:2,max_ms:2},sql_decode{...}`, in the
/// order first run: writing statements' values in, waiting for their rows, turning rows into
/// documents, resolving relationship filters, populating relationships, and casting and decoding
/// documents (the last three include the reads they make). A step holding the thread shows here
/// with the time it held it.
struct ByPhase<'a>(&'a [utopia_pools::PhaseTimings]);

impl fmt::Display for ByPhase<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, phase) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            name(f, phase.phase())?;
            write!(f, "{{count:{},ms:{},max_ms:{}}}", phase.count(), millis(phase.took()), millis(phase.longest()))?;
        }
        Ok(())
    }
}

/// A name, with each byte other than a letter, a digit, `_`, `-` or `.` percent-encoded.
fn name(f: &mut fmt::Formatter<'_>, name: &str) -> fmt::Result {
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.') {
            f.write_char(char::from(byte))?;
        } else {
            write!(f, "%{byte:02X}")?;
        }
    }
    Ok(())
}

/// How often [`RuntimeDelay`] measures the runtime.
const DELAY_INTERVAL: Duration = Duration::from_millis(100);

/// `runtime.task.delay` buckets, in seconds: a millisecond is the timer's resolution, seconds
/// are a stalled runtime.
const DELAY_BUCKETS: [f64; 12] = [0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0];

/// A delay from which a stall is also logged.
const DELAY_LOGGED: Duration = Duration::from_secs(1);

/// A delay from which the stall's log names the requests whose polls held a thread during it.
const DELAY_ATTRIBUTED: Duration = Duration::from_secs(2);

/// A poll of a request from which it is kept for [`RuntimeDelay`]'s log ([`HeldPolls`]).
const POLL_KEPT: Duration = Duration::from_millis(250);

/// How many of the latest long polls are kept.
const POLLS_KEPT: usize = 16;

/// One poll of a request that held its runtime thread for [`POLL_KEPT`] or longer.
struct HeldPoll {
    method: String,
    path: String,
    /// A hash of the project's ID: enough to tell two stalls' projects apart.
    project: u64,
    /// `first` (the request's first poll: routing, reads started before any wait), `running`,
    /// or `finishing` (the poll that completed it: whatever ran after its last wait, building
    /// and serialising the response included).
    phase: &'static str,
    held: Duration,
    ended: Instant,
}

/// The latest long polls, newest last.
static HELD_POLLS: Mutex<VecDeque<HeldPoll>> = Mutex::new(VecDeque::new());

/// A request's future, timing each of its polls: a poll of [`POLL_KEPT`] or longer is kept
/// for [`RuntimeDelay`] to name the request that held a thread. Two clock reads a poll.
pub struct HeldPolls<F> {
    inner: Pin<Box<F>>,
    method: String,
    path: String,
    project: u64,
    polls: u32,
}

impl<F> HeldPolls<F> {
    pub fn new(inner: F, method: &str, path: &str, project: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        project.hash(&mut hasher);
        Self {
            inner: Box::pin(inner),
            method: method.to_owned(),
            path: path.to_owned(),
            project: hasher.finish(),
            polls: 0,
        }
    }
}

impl<F: Future> Future for HeldPolls<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        let this = self.get_mut();
        let started = Instant::now();
        let polled = this.inner.as_mut().poll(context);
        let held = started.elapsed();
        this.polls = this.polls.saturating_add(1);
        if held >= POLL_KEPT {
            let phase = match (&polled, this.polls) {
                (Poll::Ready(_), _) => "finishing",
                (Poll::Pending, 1) => "first",
                (Poll::Pending, _) => "running",
            };
            let poll = HeldPoll {
                method: this.method.clone(),
                path: this.path.clone(),
                project: this.project,
                phase,
                held,
                ended: Instant::now(),
            };
            let mut polls = HELD_POLLS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            if polls.len() == POLLS_KEPT {
                polls.pop_front();
            }
            polls.push_back(poll);
        }
        polled
    }
}

/// The long polls that ended within `window` of now, as
/// `GET /v1/x{project:1a2b...,phase:finishing,held_ms:2100}`, separated by `; `.
fn held_during(window: Duration) -> String {
    let now = Instant::now();
    let polls = HELD_POLLS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut out = String::new();
    for poll in polls.iter().filter(|poll| now.saturating_duration_since(poll.ended) <= window) {
        if !out.is_empty() {
            out.push_str("; ");
        }
        let _ = write!(
            out,
            "{} {}{{project:{:016x},phase:{},held_ms:{}}}",
            poll.method,
            poll.path,
            poll.project,
            poll.phase,
            millis(poll.held)
        );
    }
    out
}

/// Measures how long a woken task waits for a runtime thread: every [`DELAY_INTERVAL`], how much
/// later than due a timer's task runs, as the `runtime.task.delay` histogram (seconds), and a
/// warning from [`DELAY_LOGGED`]. A task waits when every runtime thread is busy, or one ran
/// a long stretch without yielding: every request ready then waits as long. Dropping it stops
/// the measurement.
pub struct RuntimeDelay {
    task: utopia_async::JoinHandle<()>,
}

impl RuntimeDelay {
    /// Starts measuring on the current runtime.
    pub fn start(telemetry: &dyn Telemetry) -> Self {
        let delays = telemetry.histogram(
            "runtime.task.delay",
            Some("s"),
            Some("How much later than due a timer's task ran"),
            Some(&DELAY_BUCKETS),
        );
        let task = utopia_async::spawn(async move {
            loop {
                let due = std::time::Instant::now() + DELAY_INTERVAL;
                utopia_async::sleep(DELAY_INTERVAL).await;
                let delay = std::time::Instant::now().saturating_duration_since(due);
                delays.record(delay.as_secs_f64(), &[]);
                if delay >= DELAY_ATTRIBUTED {
                    let held = held_during(delay + DELAY_INTERVAL * 2);
                    tracing::warn!(delay_ms = millis(delay), held = %held, "runtime stalled: a ready task waited");
                } else if delay >= DELAY_LOGGED {
                    tracing::warn!(delay_ms = millis(delay), "runtime stalled: a ready task waited");
                }
            }
        });
        Self { task }
    }
}

impl Drop for RuntimeDelay {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The `reason` a cache command failed: no reply or no new connection in time, any other failure
/// of its connection, or anything else, such as an error the server answered with.
const TIMEOUT: &str = "timeout";
const CONNECTION: &str = "connection";
const OTHER: &str = "other";

/// The cache's connection, whose failed commands count in `cache.command.failures` by `reason`,
/// each command of a pipeline on its own. Every reason starts at 0, so that its first failure is
/// seen as a change. `NOSCRIPT` is none: the cache answers it by sending the script. Nor is a
/// command whose request was given up while it waited. Not in PHP.
#[derive(Clone)]
pub struct CountedConnection<C> {
    connection: C,
    failures: Counter,
    socket: Option<Arc<CacheSocket>>,
    pub(crate) health: Arc<Health>,
}

impl<C> CountedConnection<C> {
    pub fn new(connection: C, telemetry: &dyn Telemetry) -> Self {
        Self::with_health(connection, telemetry, Health::new("cache.socket".into(), None))
    }

    fn with_health(connection: C, telemetry: &dyn Telemetry, health: Arc<Health>) -> Self {
        let failures =
            telemetry.counter("cache.command.failures", Some("{command}"), Some("Cache commands that failed"));
        for reason in [TIMEOUT, CONNECTION, OTHER] {
            failures.add(0, &[("reason", reason.into())]);
        }
        Self { connection, failures, socket: None, health }
    }

    /// Also logs the state of the connection to `host` and `port` when its commands time out.
    pub fn with_socket(mut self, host: &str, port: u16) -> Self {
        self.socket = Some(CacheSocket::start(host, port));
        self
    }

    /// Counts `commands` that failed with `error` after `waited`.
    fn failed(&self, error: &redis::RedisError, commands: usize, waited: Duration) {
        if !error.is_io_error() {
            return self.refused(error.code(), commands);
        }
        let reason = if error.is_timeout() { TIMEOUT } else { CONNECTION };
        self.failures.add(commands, &[("reason", reason.into())]);
        if let (TIMEOUT, Some(socket)) = (reason, &self.socket) {
            socket.timed_out(commands, waited);
        }
    }

    /// Counts `commands` that the server answered with the error `code`.
    fn refused(&self, code: Option<&str>, commands: usize) {
        if code != Some("NOSCRIPT") {
            self.failures.add(commands, &[("reason", OTHER.into())]);
        }
    }
}

impl CountedConnection<ServingConnection> {
    /// Each manager gets its own detector and probe. The failure counter and
    /// socket diagnostics cover the whole pool, as before.
    pub(crate) fn pool(
        connections: &[ServingConnection],
        host: &str,
        port: u16,
        telemetry: Arc<dyn Telemetry>,
    ) -> (utopia_cache::RoundRobin<Self>, crate::cache_health::Connections) {
        let first = connections[0].clone();
        let first = Self::with_health(first.clone(), &*telemetry, Health::new("cache.socket".into(), Some(first)))
            .with_socket(host, port);
        let mut counted = vec![first];
        for (index, connection) in connections.iter().enumerate().skip(1) {
            counted.push(Self {
                connection: connection.clone(),
                health: Health::new(format!("cache.socket.{}", index + 1), Some(connection.clone())),
                failures: counted[0].failures.clone(),
                socket: counted[0].socket.clone(),
            });
        }
        let health = counted
            .iter()
            .map(|c| {
                c.health.breaker.set_telemetry(telemetry.clone());
                c.health.clone()
            })
            .collect();
        (utopia_cache::RoundRobin::new(counted), crate::cache_health::Connections(health))
    }
}

impl<C: ConnectionLike + Clone + Send + Sync + 'static> ConnectionLike for CountedConnection<C> {
    fn req_packed_command<'a>(&'a mut self, cmd: &'a redis::Cmd) -> redis::RedisFuture<'a, redis::Value> {
        Box::pin(async move {
            let sent = Instant::now();
            let _in_flight = self.socket.as_ref().map(|socket| socket.sending(1));
            let read = matches!(
                cmd.args_iter().next(),
                Some(redis::Arg::Simple(
                    b"HGET" | b"HGETALL" | b"HMGET" | b"HKEYS" | b"DBSIZE" | b"GET" | b"PING" | b"EXISTS"
                ))
            );
            let answer = self.health.run(read, self.connection.req_packed_command(cmd)).await;
            self.health.observe(&self.connection, sent, answer.as_ref().is_err_and(|e| e.is_io_error())).await;
            match &answer {
                Ok(redis::Value::ServerError(error)) => self.refused(Some(error.code()), 1),
                Ok(_) => {}
                Err(error) => self.failed(error, 1, sent.elapsed()),
            }
            answer
        })
    }

    fn req_packed_commands<'a>(
        &'a mut self,
        cmd: &'a redis::Pipeline,
        offset: usize,
        count: usize,
    ) -> redis::RedisFuture<'a, Vec<redis::Value>> {
        Box::pin(async move {
            let sent = Instant::now();
            let _in_flight = self.socket.as_ref().map(|socket| socket.sending(cmd.len()));
            let answers = self.health.run(false, self.connection.req_packed_commands(cmd, offset, count)).await;
            self.health.observe(&self.connection, sent, answers.as_ref().is_err_and(|e| e.is_io_error())).await;
            match &answers {
                Ok(answers) => {
                    for answer in answers {
                        if let redis::Value::ServerError(error) = answer {
                            self.refused(Some(error.code()), 1);
                        }
                    }
                }
                Err(error) => self.failed(error, cmd.len(), sent.elapsed()),
            }
            answers
        })
    }

    fn get_db(&self) -> i64 {
        self.connection.get_db()
    }
}

/// How often [`CacheConnections`] times the connections.
const CACHE_PING_INTERVAL: Duration = Duration::from_secs(10);

/// How long one `PING` of [`CacheConnections`], or opening its spare, is waited for.
const CACHE_PING_TIMEOUT: Duration = Duration::from_secs(1);

/// The most intervals the spare of [`CacheConnections`] is left alone after it failed.
const CACHE_PING_REST: u32 = 32;

/// `cache.connection.ping` buckets, in seconds: fine around a fast network's round trip.
const CACHE_PING_BUCKETS: [f64; 12] =
    [0.0001, 0.00025, 0.0005, 0.00075, 0.001, 0.0015, 0.002, 0.003, 0.005, 0.01, 0.05, 0.25];

/// Times the cache's connection against a second one: every [`CACHE_PING_INTERVAL`] a `PING` goes
/// out on both at once, as the `cache.connection.ping` histogram (seconds) by `connection`:
/// `serving` (the one the cache's commands use, the first when there are several) or `spare`,
/// which carries nothing else. Both slow is the process, its network or the server. `serving`
/// alone slow is that connection, or the cache's own commands its `PING` waits behind. One that
/// fails, or takes [`CACHE_PING_TIMEOUT`], counts in `cache.connection.ping.failures` instead.
///
/// Temporary: it goes once the process's number of cache connections is decided.
///
/// Nothing waits for it but its own task, which waits for each step a bounded time. Dropping it
/// stops the measurement and closes the spare.
pub struct CacheConnections {
    task: utopia_async::JoinHandle<()>,
}

impl CacheConnections {
    /// Starts timing `serving` against a connection of `client`'s, opened by the first
    /// measurement. A spare that fails is tried again after twice as many intervals each time,
    /// up to [`CACHE_PING_REST`]; `serving` is timed at every one.
    pub fn start(
        telemetry: &dyn Telemetry,
        serving: impl ConnectionLike + Clone + Send + Sync + 'static,
        client: redis::Client,
    ) -> Self {
        Self::every(CACHE_PING_INTERVAL, telemetry, serving, client)
    }

    pub(crate) fn every(
        interval: Duration,
        telemetry: &dyn Telemetry,
        serving: impl ConnectionLike + Clone + Send + Sync + 'static,
        client: redis::Client,
    ) -> Self {
        let pings = telemetry.histogram(
            "cache.connection.ping",
            Some("s"),
            Some("How long a PING took on the cache's connection and on a spare one"),
            Some(&CACHE_PING_BUCKETS),
        );
        let failures = telemetry.counter(
            "cache.connection.ping.failures",
            Some("{ping}"),
            Some("PINGs that failed or timed out on the cache's connection and on a spare one"),
        );
        let task = utopia_async::spawn(async move {
            let record = |connection: &'static str, took: Option<Duration>| match took {
                Some(took) => pings.record(took.as_secs_f64(), &[("connection", connection.into())]),
                None => failures.add(1, &[("connection", connection.into())]),
            };
            // Opened again after any failure: a `ConnectionManager` would keep a refused login.
            let mut spare = None;
            let (mut rest, mut resting) = (1, 0);
            loop {
                utopia_async::sleep(interval).await;
                if resting > 0 {
                    resting -= 1;
                    record("serving", ping(&serving).await);
                    continue;
                }
                // Connecting is not timed.
                if spare.is_none() {
                    let open = client.get_multiplexed_async_connection();
                    spare = utopia_async::timeout(CACHE_PING_TIMEOUT, open).await.ok().and_then(Result::ok);
                }
                let (on_serving, on_spare) = futures_util::future::join(ping(&serving), async {
                    match &spare {
                        Some(spare) => ping(spare).await,
                        None => None,
                    }
                })
                .await;
                record("serving", on_serving);
                record("spare", on_spare);
                if on_spare.is_some() {
                    rest = 1;
                } else {
                    spare = None;
                    resting = rest;
                    rest = (rest * 2).min(CACHE_PING_REST);
                }
            }
        });
        Self { task }
    }
}

impl Drop for CacheConnections {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// How long a `PING` took on `connection`; `None` when it failed or took [`CACHE_PING_TIMEOUT`].
async fn ping(connection: &(impl ConnectionLike + Clone)) -> Option<Duration> {
    let mut connection = connection.clone();
    let start = Instant::now();
    let ping = redis::cmd("PING");
    let answer = ping.query_async::<redis::Value>(&mut connection);
    utopia_async::timeout(CACHE_PING_TIMEOUT, answer).await.ok()?.ok()?;
    Some(start.elapsed())
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// How far the commit of a transaction got, the `state` of `databases.transactions.commits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitState {
    Claimed,
    Committed,
    Failed,
    Unconfirmed,
}

impl CommitState {
    const ALL: [Self; 4] = [Self::Claimed, Self::Committed, Self::Failed, Self::Unconfirmed];

    fn name(self) -> &'static str {
        match self {
            Self::Claimed => "claimed",
            Self::Committed => "committed",
            Self::Failed => "failed",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}

/// `databases.transactions.commits`. Each commit is counted as claimed, and once more when its end
/// is stored or its result is unknown.
#[derive(Clone)]
pub struct TransactionCommits(Counter);

impl TransactionCommits {
    /// Every state starts at 0.
    pub fn new(telemetry: &dyn Telemetry) -> Self {
        let counter = telemetry.counter("databases.transactions.commits", Some("{commit}"), None);
        for state in CommitState::ALL {
            counter.add(0, &[("state", state.name().into())]);
        }
        Self(counter)
    }

    pub fn add(&self, state: CommitState) {
        self.0.add(1, &[("state", state.name().into())]);
    }
}

/// `databases.transactions.events.duration`'s buckets: past the time an answer waits.
const COMMIT_EVENTS_BUCKETS: [f64; 14] =
    [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 15.0, 30.0, 60.0];

/// `databases.transactions.events.duration`: how long sending a commit's row events takes, by
/// `result`. `sent`, `late` when the answer did not wait for the end, or `failed` when an event
/// could not be sent or the job ended early.
#[derive(Clone)]
pub struct CommitEvents(Histogram);

impl CommitEvents {
    pub fn new(telemetry: &dyn Telemetry) -> Self {
        let boundaries = Some(&COMMIT_EVENTS_BUCKETS[..]);
        Self(telemetry.histogram("databases.transactions.events.duration", Some("s"), None, boundaries))
    }

    /// Measures the `events` of one commit from here until the result is dropped.
    pub(crate) fn start(&self, limit: Duration, project: String, transaction: String, events: usize) -> SendingEvents {
        let duration = self.0.clone();
        SendingEvents { duration, started: Instant::now(), limit, project, transaction, events, sent: 0 }
    }
}

/// The events of one commit being sent. Records its result once, when dropped, and logs how many
/// events were not sent: those that failed, and those a stopping process did not get to.
pub(crate) struct SendingEvents {
    duration: Histogram,
    started: Instant,
    limit: Duration,
    project: String,
    transaction: String,
    events: usize,
    sent: usize,
}

impl SendingEvents {
    /// One event was dealt with; `sent` when all its messages were.
    pub(crate) fn ended(&mut self, sent: bool) {
        self.sent += usize::from(sent);
    }
}

impl Drop for SendingEvents {
    fn drop(&mut self) {
        let elapsed = self.started.elapsed();
        let unsent = self.events - self.sent;
        let result = match unsent {
            0 if elapsed > self.limit => "late",
            0 => "sent",
            _ => "failed",
        };
        if unsent > 0 {
            let (project, transaction, sent) = (&*self.project, &*self.transaction, self.sent);
            tracing::error!(parent: None, project, transaction, unsent, sent, "a commit's events were not all sent");
        }
        self.duration.record(elapsed.as_secs_f64(), &[("result", result.into())]);
    }
}

#[cfg(test)]
mod tests {
    use utopia_telemetry::{Kind, MemoryTelemetry};

    use super::*;

    #[test]
    fn the_slow_log_counts_a_loaded_users_documents_without_typing_them() {
        use utopia_database::{Document, Value as Stored};

        let nested = |id: &str| {
            let mut d = Document::default();
            d.put("$id", Stored::from(id));
            Stored::from(d)
        };
        let mut document = Document::default();
        document.put("$id", Stored::from("u1"));
        document.put("sessions", utopia_database::value::list(["s1", "s2", "s3"].map(nested)));
        document.put("targets", utopia_database::value::list(["t1", "t2"].map(nested)));
        document.put("memberships", utopia_database::value::list(["m1"].map(nested)));
        let user = User::from(&document);

        let size = UserSize::from(&user);
        assert_eq!((size.id.as_str(), size.sessions, size.targets, size.memberships), ("u1", 3, 2, 1));
        // Typing the sessions changes no count.
        assert_eq!(user.sessions.len(), 3);
        assert_eq!(UserSize::from(&user).sessions, 3);
    }

    fn served(route: Option<&'static str>) -> Served<'static> {
        Served {
            method: "GET",
            scheme: "http",
            route,
            status: 200,
            request_size: 0,
            response_size: 12,
            duration: Duration::from_millis(30),
            pool_wait: Duration::ZERO,
            forwarded: None,
            undelivered: None,
            auth: "none",
        }
    }

    /// Two calls at once add up to more than the answer took, and a wait for a connection is no
    /// time on one: neither makes it slow. A call the statement limit stopped does, whatever the
    /// limit, unless there is none; one stopped earlier, or a refusal without a call, does not.
    #[test]
    fn an_answer_is_slow_by_the_time_on_a_connection_or_the_statement_limit() {
        let seconds = Duration::from_secs;
        let took = |total, connected| slow(seconds(total), seconds(connected), seconds(total), false, seconds(15));
        assert!(took(16, 16));
        assert!(!took(15, 15), "over, not at");
        assert!(!took(8, 16), "page and total at once");
        assert!(!took(30, 1), "waited");

        let low = Duration::from_millis(500);
        let stopped = |longest, limit| slow(seconds(1), seconds(1), Duration::from_millis(longest), true, limit);
        assert!(stopped(495, low));
        assert!(!stopped(494, low), "a shorter limit of its own");
        assert!(!stopped(0, low), "refused at once");
        assert!(!stopped(500, Duration::ZERO), "no limit");
        assert!(!slow(seconds(1), seconds(1), low, false, low), "answered");
    }

    #[test]
    fn unauthorized_lines_are_bounded_a_second() {
        let logged = std::sync::atomic::AtomicU64::new(0);
        assert_eq!((0..15).filter(|_| within_budget(&logged, 7, 10)).count(), 10);
        assert!(within_budget(&logged, 8, 10));
        // A stale second counts against the current one and does not reset it.
        assert_eq!((0..15).filter(|_| within_budget(&logged, 7, 10)).count(), 9);
        assert!(!within_budget(&logged, 8, 10));
    }

    /// What `log` writes.
    fn written(log: impl FnOnce()) -> String {
        #[derive(Clone, Default)]
        struct Log(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for Log {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(data);
                Ok(data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let lines = Log::default();
        let writer = lines.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        tracing::subscriber::with_default(subscriber, log);
        let logged = lines.0.lock().unwrap().clone();
        String::from_utf8(logged).unwrap()
    }

    /// What [`log_refused`] writes for an answer with `status` and `error`.
    fn refusal_line(status: u16, error: Option<&'static str>, forwarded: Option<&str>) -> String {
        written(|| {
            let served = Served { method: "POST", status, forwarded, ..served(Some("/v1/account")) };
            log_refused(&served, "p1", "default", error.map(ErrorKind), None);
        })
    }

    /// `scheme` acting as `user`, as a credential that lives as long as the test.
    fn resolved(scheme: &'static str, user: &str) -> &'static Authenticated {
        Box::leak(Box::new(Authenticated { scheme, user: user.to_owned(), ..Authenticated::default() }))
    }

    /// No container named.
    static NO_RESOURCES: Resources = Resources { database: None, collection: None, bucket: None };

    fn access() -> Access<'static> {
        Access {
            id: "0198f0c2-7a3e-7cde-8f00-1234567890ab",
            trace_id: Some("4bf92f3577b34da6a3ce929d0e0e4736"),
            ip: "203.0.113.7",
            user_agent: "AppwriteSDK/1.0",
            host: "cloud.example",
            project: "p1",
            auth: resolved("session", "u1"),
            resources: &NO_RESOURCES,
            error: None,
            request_body_size: 42,
            response_body_size: 1_234,
            mode: "default",
        }
    }

    /// What `log` writes as `_APP_RUST_LOG_FORMAT=json` does ([`crate::process::init`]), inside
    /// a request span as the telemetry layer writes it.
    fn written_json(log: impl FnOnce()) -> String {
        #[derive(Clone, Default)]
        struct Log(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for Log {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(data);
                Ok(data.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let lines = Log::default();
        let writer = lines.clone();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .flatten_event(true)
            .with_current_span(true)
            .with_span_list(false)
            .with_target(false)
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!("request", request.id = "0198f0c2", project.id = "p1");
            span.in_scope(log);
        });
        let logged = lines.0.lock().unwrap().clone();
        String::from_utf8(logged).unwrap()
    }

    /// The fields of `served` and `access`'s JSON line but the timestamp and level, sorted.
    fn json_line(served: &Served<'_>, access: &Access<'_>) -> serde_json::Map<String, serde_json::Value> {
        let line = written_json(|| log_access(served, access, 1.0));
        assert_eq!(line.lines().count(), 1, "{line}");
        match serde_json::from_str(line.trim_end()).unwrap() {
            serde_json::Value::Object(mut fields) => {
                fields.remove("timestamp");
                fields.remove("level");
                fields
            }
            other => panic!("{other}"),
        }
    }

    fn names(fields: &serde_json::Map<String, serde_json::Value>) -> Vec<&str> {
        let mut names: Vec<&str> = fields.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// The fields every line has, sorted.
    const ALWAYS: [&str; 18] = [
        "auth.credentials",
        "auth.scheme",
        "client.ip",
        "duration_ms",
        "forwarded",
        "http.host",
        "http.request.body.size",
        "http.request.method",
        "http.response.body.size",
        "http.response.status_code",
        "http.route",
        "message",
        "project.id",
        "request.id",
        "request.mode",
        "trace_id",
        "user.id",
        "user_agent.original",
    ];

    /// `ALWAYS` and `more`, sorted.
    fn with(more: &[&'static str]) -> Vec<&'static str> {
        let mut names = [&ALWAYS[..], more].concat();
        names.sort_unstable();
        names
    }

    /// A session's read: the request's fields, written without the request span, `region` or
    /// `service` (the line has the span's fields; the log stream's labels the others).
    #[test]
    fn a_session_s_line_carries_the_request_s_fields() {
        let served = Served { auth: "session", ..served(Some("/v1/users/:userId")) };
        let fields = json_line(&served, &access());
        assert_eq!(names(&fields), ALWAYS);
        for (name, value) in [
            ("message", "access"),
            ("request.id", "0198f0c2-7a3e-7cde-8f00-1234567890ab"),
            ("trace_id", "4bf92f3577b34da6a3ce929d0e0e4736"),
            ("client.ip", "203.0.113.7"),
            ("user_agent.original", "AppwriteSDK/1.0"),
            ("http.host", "cloud.example"),
            ("http.request.method", "GET"),
            ("http.route", "/v1/users/:userId"),
            ("project.id", "p1"),
            ("user.id", "u1"),
            ("auth.scheme", "session"),
            ("auth.credentials", "session"),
            ("request.mode", "default"),
        ] {
            assert_eq!(fields[name], value, "{name}");
        }
        for (name, value) in [
            ("http.response.status_code", 200.0),
            ("http.request.body.size", 42.0),
            ("http.response.body.size", 1_234.0),
            ("duration_ms", 30.0),
        ] {
            assert_eq!(fields[name].as_f64(), Some(value), "{name}");
        }
        assert_eq!(fields["forwarded"], false);
        // No trace, no trace ID.
        let fields = json_line(&served, &Access { trace_id: None, ..access() });
        assert!(!fields.contains_key("trace_id"), "{fields:?}");
    }

    /// A guest names no user, but `user.id` is still written, empty.
    #[test]
    fn a_guest_s_line_has_an_empty_user() {
        let fields = json_line(&served(Some("/v1/locale")), &Access { auth: resolved("none", ""), ..access() });
        assert_eq!(names(&fields), ALWAYS);
        assert!(fields["user.id"] == "" && fields["auth.scheme"] == "none", "{fields:?}");
    }

    /// A key names its type and, for a stored key, its ID; never its secret.
    #[test]
    fn a_key_s_line_names_the_key() {
        let served = Served { auth: "key", ..served(Some("/v1/users")) };
        let key = Authenticated {
            scheme: "key",
            key_type: Some("standard"),
            key_id: Some("key-id-1".to_owned()),
            ..Authenticated::default()
        };
        let fields = json_line(&served, &Access { auth: &key, ..access() });
        assert_eq!(names(&fields), with(&["key.id", "key.type"]));
        for (name, value) in [
            ("auth.scheme", "key"),
            ("key.type", "standard"),
            ("key.id", "key-id-1"),
            ("auth.credentials", "key"),
            ("user.id", ""),
        ] {
            assert_eq!(fields[name], value, "{name}");
        }
        // A minted key has no stored ID.
        let minted = Authenticated { scheme: "key", key_type: Some("ephemeral"), ..Authenticated::default() };
        let fields = json_line(&served, &Access { auth: &minted, ..access() });
        assert!(fields["key.type"] == "ephemeral" && !fields.contains_key("key.id"), "{fields:?}");
    }

    /// While impersonating, the user is the one impersonated, as audits record it, and the
    /// impersonator is named too.
    #[test]
    fn an_impersonated_line_names_both_users() {
        let auth = Authenticated { impersonator: Some("admin-1".to_owned()), ..resolved("session", "u1").clone() };
        let fields = json_line(&served(Some("/v1/account")), &Access { auth: &auth, ..access() });
        assert_eq!(names(&fields), with(&["impersonator.id"]));
        assert!(fields["user.id"] == "u1" && fields["impersonator.id"] == "admin-1", "{fields:?}");
    }

    /// An error answered here names its type; a success, or PHP's answer, names none.
    #[test]
    fn an_error_s_line_names_its_type() {
        let refused = Access { error: Some("user_unauthorized"), ..access() };
        let fields = json_line(&Served { status: 401, ..served(Some("/v1/users")) }, &refused);
        assert_eq!(names(&fields), with(&["error.type"]));
        assert_eq!(fields["error.type"], "user_unauthorized");
        assert!(!json_line(&served(Some("/v1/users")), &refused).contains_key("error.type"), "a success");
        // PHP's answer keeps the type of the refusal it was sent on for: not PHP's own.
        let php = Served { status: 404, forwarded: Some("disabled"), ..served(Some("/v1/users")) };
        let declined = Access { error: Some("general_not_implemented"), ..access() };
        assert!(!json_line(&php, &declined).contains_key("error.type"));
    }

    /// The containers the path names are written; never a document's, row's or file's ID.
    #[test]
    fn the_access_line_names_the_path_s_containers() {
        let params = |pairs: &'static [(&'static str, &'static str)]| {
            Resources::of(|name| pairs.iter().find(|(param, _)| *param == name).map(|(_, value)| *value))
        };
        let documents = params(&[("databaseId", "db1"), ("collectionId", "c1"), ("documentId", "d1")]);
        assert_eq!(documents, Resources { database: Some("db1".into()), collection: Some("c1".into()), bucket: None });
        let rows = params(&[("databaseId", "db1"), ("tableId", "t1"), ("rowId", "r1")]);
        assert_eq!(rows.collection.as_deref(), Some("t1"));
        let files = params(&[("bucketId", "b1"), ("fileId", "f1")]);
        assert_eq!(files, Resources { bucket: Some("b1".into()), ..Resources::default() });
        let users = params(&[("userId", "u2")]);
        assert_eq!(users, Resources::default());

        let served = served(Some("/v1/databases/:databaseId/collections/:collectionId/documents/:documentId"));
        let fields = json_line(&served, &Access { resources: &documents, ..access() });
        assert_eq!(names(&fields), with(&["collection.id", "database.id"]));
        assert!(fields["database.id"] == "db1" && fields["collection.id"] == "c1", "{fields:?}");
        let line = written_json(|| log_access(&served, &Access { resources: &documents, ..access() }, 1.0));
        assert!(!line.contains("d1"), "never a document's ID: {line}");
        let fields = json_line(&served, &Access { resources: &files, ..access() });
        assert_eq!(fields["bucket.id"], "b1");
    }

    /// The JSON line of a typical keyed read of a document: 751 bytes, 675 without the container
    /// IDs. With the request span, `region` and `service`, and without the container IDs, the
    /// same line was 830.
    #[test]
    fn a_typical_keyed_read_s_line_is_short() {
        let auth = Authenticated {
            scheme: "key",
            key_type: Some("standard"),
            key_id: Some("69f6a1b2c3d4e5f60718".to_owned()),
            ..Authenticated::default()
        };
        let resources = Resources {
            database: Some("6a0b1c2d3e4f5a6b7c8d".into()),
            collection: Some("6a0b1c2d3e4f5a6b7c8e".into()),
            bucket: None,
        };
        let served = Served {
            auth: "key",
            duration: Duration::from_micros(16_562),
            ..served(Some("/v1/databases/:databaseId/collections/:collectionId/documents/:documentId"))
        };
        let access = Access {
            id: "01a2c6f4-5b6c-7d8e-9f01-23456789abcd",
            trace_id: None,
            ip: "146.190.250.99",
            user_agent: "AppwriteNodeJSSDK/17.0.0 (Linux; x64)",
            host: "fra.cloud.example.io",
            project: "69f6a1b2c3d4e5f60719",
            auth: &auth,
            resources: &resources,
            error: None,
            request_body_size: 0,
            response_body_size: 1_482,
            mode: "default",
        };
        let line = written_json(|| log_access(&served, &access, 1.0));
        assert!(line.len() <= 770, "{} bytes: {line}", line.len());
    }
    /// The scheme is the credential resolved, not the headers sent: a session header that
    /// resolved no user is a guest. Credentials never resolved here are `none`, or `unknown` when
    /// PHP answered a request that carried some.
    #[test]
    fn the_access_line_names_the_credential_resolved() {
        let read = served(Some("/v1/locale"));
        assert_eq!(access_scheme(&Served { auth: "session", ..read }, "none"), "none");
        assert_eq!(access_scheme(&Served { auth: "key", ..read }, ""), "none");
        assert_eq!(access_scheme(&read, ""), "none");
        assert_eq!(access_scheme(&Served { auth: "key+session", ..read }, "jwt"), "jwt");
        let php = Served { forwarded: Some("disabled"), ..read };
        assert_eq!(access_scheme(&php, ""), "none");
        assert_eq!(access_scheme(&Served { auth: "key", ..php }, ""), "unknown");
        assert_eq!(access_scheme(&Served { auth: "key", ..php }, "none"), "unknown");
        assert_eq!(access_scheme(&Served { auth: "key", ..php }, "key"), "key");
        let guest = written(|| {
            log_access(&Served { auth: "session", ..read }, &Access { auth: resolved("none", ""), ..access() }, 1.0)
        });
        assert!(guest.contains("auth.scheme=\"none\" ") && guest.contains("auth.credentials=\"session\""), "{guest}");
    }

    #[test]
    fn the_access_line_names_the_route_template_and_marks_php_s_answers() {
        let served = Served { forwarded: Some("disabled"), ..served(None) };
        let line = written(|| log_access(&served, &access(), 1.0));
        assert!(line.contains("http.route=\"\" "), "{line}");
        assert!(line.contains("forwarded=true"), "{line}");
    }

    #[test]
    fn the_access_line_cuts_a_long_user_agent() {
        let agent = format!("{}é", "a".repeat(USER_AGENT_LOGGED - 1));
        let line = written(|| log_access(&served(None), &Access { user_agent: &agent, ..access() }, 1.0));
        let logged = line.split("user_agent.original=\"").nth(1).unwrap().split('"').next().unwrap();
        assert_eq!(logged, "a".repeat(USER_AGENT_LOGGED - 1), "on a character boundary");
    }

    /// Only a successful `GET` a credential authenticated is sampled: a guest's, or one whose
    /// credential is unknown, is always written, whatever the rate.
    #[test]
    fn only_authenticated_successful_gets_are_sampled() {
        let read = served(Some("/v1/users"));
        let (never, always) = (|| u32::MAX, || 0);
        for scheme in ["session", "jwt", "key", "bearer", "other"] {
            assert!(access_logged(&read, scheme, 1.0, never), "{scheme}");
            assert!(!access_logged(&read, scheme, 0.0, always), "{scheme}");
            assert!(access_logged(&read, scheme, 0.5, || u32::MAX / 4), "{scheme}");
            assert!(!access_logged(&read, scheme, 0.5, || u32::MAX / 4 * 3), "{scheme}");
        }
        for scheme in ["none", "unknown"] {
            for status in [200, 204, 304, 404, 500] {
                let read = Served { status, ..read };
                assert!(access_logged(&read, scheme, 0.0, never), "{scheme} {status}");
            }
        }
        for kept in [
            Served { status: 404, ..read },
            Served { status: 401, ..read },
            Served { status: 500, ..read },
            Served { method: "POST", status: 201, ..read },
            Served { method: "DELETE", status: 204, ..read },
        ] {
            assert!(access_logged(&kept, "key", 0.0, never), "{} {}", kept.method, kept.status);
        }
        let skipped = written(|| log_access(&read, &access(), 0.0));
        assert!(skipped.is_empty(), "{skipped}");
        let guest = Access { auth: resolved("none", ""), ..access() };
        let written_anyway = written(|| log_access(&read, &guest, 0.0));
        assert_eq!(written_anyway.lines().count(), 1, "{written_anyway}");
    }

    #[test]
    fn a_slow_request_php_never_answered_says_why() {
        let undelivered = crate::fallback::Undelivered { reason: "poolWait".into(), kind: "unconfirmed" };
        let line = |undelivered| {
            let served = Served { status: 503, undelivered, ..served(Some("/v1/account")) };
            let (user, pools) = (UserSize::default(), utopia_pools::Timings::default());
            written(|| log_if_slow(Duration::from_millis(1), &served, "p1", "default", &user, &pools))
        };
        let failed = line(Some(&undelivered));
        let why = " status=503 forwarded=\"\" undelivered=\"poolWait\" undelivered_kind=\"unconfirmed\" total_ms=30 ";
        assert!(failed.contains(why), "{failed}");
        let answered = line(None);
        assert!(answered.contains(" status=503 forwarded=\"\" total_ms=30 "), "{answered}");
    }

    #[test]
    fn only_a_refusal_answered_here_is_logged() {
        let not_implemented = Some("general_not_implemented");
        assert_eq!(refusal_line(501, not_implemented, Some("disabled")), "", "PHP answered");
        assert_eq!(refusal_line(201, None, None), "");
        let line = refusal_line(501, not_implemented, None);
        assert!(line.trim_end().ends_with(
            "request refused method=\"POST\" route=\"/v1/account\" project=\"p1\" request_mode=\"default\" status=501 error=\"general_not_implemented\""
        ), "{line}");
        let line = refusal_line(503, None, None);
        assert!(line.trim_end().ends_with("status=503 error=\"unknown\""), "{line}");
    }

    #[test]
    fn a_flood_of_one_refusal_does_not_hide_another() {
        let mut refusals = Refusals { second: 0, seen: Default::default() };
        let flood = (0..100).filter(|_| refusals.admit("general_rate_limit_exceeded", 7).0).count();
        assert_eq!(flood, 10);
        assert_eq!(refusals.admit("user_already_exists", 7), (true, Vec::new()));
        // A stale second counts against the current one and does not reset it.
        assert_eq!(refusals.admit("general_rate_limit_exceeded", 6), (false, Vec::new()));
        assert_eq!(refusals.admit("user_already_exists", 12), (true, vec![("general_rate_limit_exceeded", 91, 5)]));
        assert_eq!(refusals.admit("user_already_exists", 13), (true, Vec::new()));
    }

    /// A pop that times out waits without holding a connection: its wait is `pool_wait`, and
    /// not `other` as well.
    #[utopia_async::test]
    async fn a_failed_pop_s_wait_is_counted_once() {
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            "database_db_main",
            1,
            || async { Ok::<_, std::io::Error>(()) },
            0.05,
        )
        .unwrap();
        let taken = pool.pop().await.unwrap();
        let timings = Arc::new(utopia_pools::Timings::default());
        let started = Instant::now();
        let refused = timings.clone().scope(async { pool.pop().await.is_err() }).await;
        let total = started.elapsed();
        drop(taken);
        assert!(refused);
        let parts: std::collections::HashMap<&str, Duration> =
            write_parts(total, &timings).into_iter().map(|(part, took)| (part.name(), took)).collect();
        assert!(parts["pool_wait"] >= Duration::from_millis(40), "{parts:?}");
        assert!(parts["other"] < Duration::from_millis(10), "{parts:?}");
        assert_eq!(parts["queries"] + parts["commit"] + parts["held"] + parts["console"], Duration::ZERO, "{parts:?}");
    }

    #[test]
    fn credentials_are_named_by_the_headers_present_and_401s_counted_by_them() {
        let present = |names: &'static [&'static str]| move |name: &str| names.contains(&name);
        assert_eq!(auth_scheme(present(&[])), "none");
        assert_eq!(auth_scheme(present(&["authorization"])), "bearer");
        assert_eq!(auth_scheme(present(&["cookie", "x-appwrite-key"])), "key+session");
        assert_eq!(
            auth_scheme(present(&["x-appwrite-jwt", "authorization", "x-fallback-cookies"])),
            "jwt+session+bearer"
        );

        let telemetry = MemoryTelemetry::new();
        let instruments = HttpInstruments::new(&telemetry);
        instruments.ended(&served(Some("/v1/users")));
        assert!(telemetry.points(Kind::Counter, "http.server.unauthorized").is_none_or(|p| p.is_empty()));
        instruments.ended(&Served { status: 401, auth: "bearer", ..served(Some("/v1/users")) });
        let points = telemetry.points(Kind::Counter, "http.server.unauthorized").unwrap();
        let attributes: Vec<(String, String)> =
            points[0].attributes.iter().map(|(k, v)| (k.clone(), format!("{v:?}"))).collect();
        assert_eq!(
            attributes.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
            ["http.request.method", "http.route", "auth.scheme"]
        );
        assert!(attributes[2].1.contains("bearer"), "{attributes:?}");
    }

    #[test]
    fn a_request_is_recorded_under_utopia_php_http_s_names_and_leaves_no_request_active() {
        let telemetry = MemoryTelemetry::new();
        let instruments = HttpInstruments::new(&telemetry);
        instruments.started("GET", "http");
        instruments.ended(&served(Some("/v1/users/:userId")));
        let durations = telemetry.points(Kind::Histogram, "http.server.request.duration").unwrap();
        assert_eq!(durations.len(), 1);
        assert_eq!(telemetry.points(Kind::Histogram, "http.server.request.pool_wait").unwrap().len(), 1);
        let attributes: Vec<(String, String)> =
            durations[0].attributes.iter().map(|(k, v)| (k.clone(), format!("{v:?}"))).collect();
        let keys: Vec<&str> = attributes.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["url.scheme", "http.request.method", "http.route", "http.response.status_code"]);
        assert!(attributes[2].1.contains("/v1/users/:userId"), "{attributes:?}");
        let active: f64 = telemetry
            .values(Kind::UpDownCounter, "http.server.active_requests")
            .unwrap()
            .into_iter()
            .map(|n| n.as_f64())
            .sum();
        assert_eq!(active, 0.0);
        assert!(telemetry.values(Kind::Histogram, "http.server.response.body.size").is_some());
    }

    /// A request answered with 503 is recorded with that status.
    #[test]
    fn a_503_is_recorded_with_its_status() {
        let telemetry = MemoryTelemetry::new();
        HttpInstruments::new(&telemetry).ended(&Served { status: 503, ..served(Some("/v1/users")) });
        let durations = telemetry.points(Kind::Histogram, "http.server.request.duration").unwrap();
        assert!(durations[0].attributes.contains(&("http.response.status_code".to_owned(), Value::Int(503))));
    }

    /// The delay is measured every interval, and a runtime thread held past it shows.
    #[utopia_async::test]
    async fn the_runtime_delay_shows_a_thread_held_without_yielding() {
        let telemetry = MemoryTelemetry::new();
        let probe = RuntimeDelay::start(&telemetry);
        utopia_async::sleep(DELAY_INTERVAL * 3 + DELAY_INTERVAL / 2).await;
        // On a single-threaded runtime, this holds the one thread the probe runs on.
        std::thread::sleep(DELAY_INTERVAL * 2);
        utopia_async::sleep(DELAY_INTERVAL).await;
        drop(probe);
        let delays: Vec<f64> =
            telemetry.values(Kind::Histogram, "runtime.task.delay").unwrap().into_iter().map(|n| n.as_f64()).collect();
        assert!(delays.len() >= 3, "{delays:?}");
        assert!(delays.iter().any(|&d| d >= DELAY_INTERVAL.as_secs_f64()), "{delays:?}");
        assert!(delays.iter().any(|&d| d < 0.05), "{delays:?}");
    }

    /// A poll held past [`POLL_KEPT`] is kept with its request, its phase and how long it held.
    #[utopia_async::test]
    async fn a_long_poll_names_its_request() {
        let path = "/v1/held-polls-test";
        let held = HeldPolls::new(
            async {
                std::thread::sleep(POLL_KEPT + Duration::from_millis(10));
                utopia_async::sleep(Duration::from_millis(1)).await;
                std::thread::sleep(POLL_KEPT + Duration::from_millis(10));
            },
            "GET",
            path,
            "p1",
        );
        held.await;
        let named = held_during(Duration::from_secs(5));
        let mine: Vec<&str> = named.split("; ").filter(|poll| poll.contains(path)).collect();
        assert_eq!(mine.len(), 2, "{named}");
        assert!(mine[0].starts_with("GET /v1/held-polls-test{project:"), "{named}");
        assert!(mine[0].contains("phase:first,held_ms:2"), "{named}");
        assert!(mine[1].contains("phase:finishing,held_ms:2"), "{named}");
        assert!(held_during(Duration::ZERO).split("; ").all(|poll| !poll.contains(path)), "{named}");
    }

    #[test]
    fn each_phase_is_named_with_its_count_and_times() {
        let ms = Duration::from_millis;
        let phases = [
            utopia_pools::PhaseTimings::new("sql_bind", 3, ms(15210), ms(15100)),
            utopia_pools::PhaseTimings::new("sql_decode", 3, ms(40), ms(30)),
        ];
        assert_eq!(
            ByPhase(&phases).to_string(),
            "sql_bind{count:3,ms:15210,max_ms:15100},sql_decode{count:3,ms:40,max_ms:30}"
        );
        assert_eq!(ByPhase(&[]).to_string(), "");
    }

    #[test]
    fn a_request_no_route_matched_has_no_route_attribute() {
        let telemetry = MemoryTelemetry::new();
        HttpInstruments::new(&telemetry).ended(&served(None));
        let durations = telemetry.points(Kind::Histogram, "http.server.request.duration").unwrap();
        assert!(durations[0].attributes.iter().all(|(k, _)| k != "http.route"));
    }

    #[test]
    fn each_kind_of_call_is_named_with_its_pool_count_and_times() {
        let ms = Duration::from_millis;
        let calls = [
            utopia_pools::CallTimings::new("database_db_main", "find", 2, ms(8213), ms(8100)),
            utopia_pools::CallTimings::new("console db", "getDocument", 1, ms(3), ms(3)),
        ];
        assert_eq!(
            ByCall(&calls).to_string(),
            "find@database_db_main{calls:2,ms:8213,max_ms:8100},getDocument@console%20db{calls:1,ms:3,max_ms:3}"
        );
        assert_eq!(ByCall(&[]).to_string(), "");
    }

    #[test]
    fn a_pool_s_share_splits_the_time_its_connections_were_held_from_the_wait_for_them() {
        let pools = [utopia_pools::PoolTimings::new("console", 3, Duration::from_millis(5), Duration::from_millis(47))];
        assert_eq!(ByPool(&pools).to_string(), "console{connections:3,database_ms:42,pool_wait_ms:5}");
    }

    #[test]
    fn the_pools_shares_add_up_to_the_request_s_milliseconds() {
        let share =
            |name| utopia_pools::PoolTimings::new(name, 1, Duration::from_micros(600), Duration::from_micros(1300));
        let pools = [share("console"), share("database_db_main"), share("database_db_other")];
        assert_eq!(
            ByPool(&pools).to_string(),
            "console{connections:1,database_ms:0,pool_wait_ms:0},\
             database_db_main{connections:1,database_ms:1,pool_wait_ms:1},\
             database_db_other{connections:1,database_ms:1,pool_wait_ms:0}"
        );
        // 3 x 0.6 ms waited and 3 x 0.7 ms held: the request's own fields read 1 and 2.
        assert_eq!(millis(Duration::from_micros(1800)), 1);
        assert_eq!(millis(Duration::from_micros(2100)), 2);
    }

    #[test]
    fn a_pool_s_name_stays_one_word() {
        let share = |name| utopia_pools::PoolTimings::new(name, 1, Duration::ZERO, Duration::ZERO);
        assert_eq!(
            ByPool(&[share("my db={1},é%")]).to_string(),
            "my%20db%3D%7B1%7D%2C%C3%A9%25{connections:1,database_ms:0,pool_wait_ms:0}"
        );
        assert_ne!(ByPool(&[share("db main")]).to_string(), ByPool(&[share("db_main")]).to_string());
    }

    #[utopia_async::test]
    async fn a_request_s_pools_are_listed_in_the_order_it_reached_them() {
        use utopia_pools::{Channel, Error, Pool, Timings};

        let pool = |name| Pool::new(Channel::new(), name, 1, || async { Ok::<_, std::io::Error>(()) }, 1.0).unwrap();
        let (console, project) = (pool("console"), pool("database_db_main"));
        let timings = Arc::new(Timings::default());
        assert_eq!(ByPool(&timings.pools()).to_string(), "");
        timings
            .clone()
            .scope(async {
                console.with(async |_: &()| Ok::<_, Error>(())).await.unwrap();
                for _ in 0..2 {
                    project
                        .with(async |_: &()| {
                            utopia_async::sleep(Duration::from_millis(20)).await;
                            Ok::<_, Error>(())
                        })
                        .await
                        .unwrap();
                }
            })
            .await;

        let listed = ByPool(&timings.pools()).to_string();
        let (first, second) = listed.split_once("},").unwrap();
        assert!(first.starts_with("console{connections:1,database_ms:"), "{listed}");
        assert!(second.starts_with("database_db_main{connections:2,database_ms:"), "{listed}");
        let database = second.split("database_ms:").nth(1).unwrap().split(',').next().unwrap();
        assert!(database.parse::<u64>().unwrap() >= 40, "{listed}");
        assert!(!listed.contains([' ', '=']), "{listed}");
    }
}
