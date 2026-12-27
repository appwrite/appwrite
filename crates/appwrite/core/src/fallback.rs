//! The PHP API serves what this process declines (`_APP_RUST_FALLBACK_ENDPOINT`): a route
//! switched off ([`crate::unported::Disabled`]), a request it has no port of
//! ([`crate::unported`]) or a path it has no route for ([`crate::unported::NotFound`]), all
//! answered with the [`HEADER`]. A request of any method is sent on, as a route declines before
//! anything of it is written ([`crate::unported::refuse`]); the abuse hits its `api` hooks
//! counted are given back first, so PHP counts the request once. A request whose action has committed
//! ([`crate::platform::Context::commit`]) is never forwarded. With an endpoint set (the PHP API,
//! `http://appwrite` in the stack), [`Fallback::forward`] sends PHP the request as it arrived and
//! answers with PHP's response, so a router sends Rust the routes it serves and needs no retry of
//! its own.
//!
//! What PHP gets: the method, target, headers (the `Cookie` lines included) and body as received,
//! without hop-by-hop headers, and with the [`MARKER`] header. `Host` stays the client's, and the
//! socket address is appended to `X-Forwarded-For`, whose leftmost entry PHP reads as the
//! client's address, as behind Traefik. What the client gets: PHP's status, headers and body,
//! buffered (the routes Rust serves answer JSON), with `X-Debug-Speed` measured here.
//!
//! When no answer comes, the failure is logged. A request no connection came up for, so that
//! nothing of it was sent, is tried once more, and then answered with a 503 that says it was not
//! applied. One PHP may have received is never sent again: a read is answered with the same 503,
//! and an edition may name the error of a write
//! ([`crate::platform::Hooks::handover_unconfirmed`]). Otherwise the refusal is the answer, as it
//! is when the request already carries the [`MARKER`] header (an endpoint that routes back to Rust).
//!
//! The `api` hooks a declined request ran are run again by PHP: a session's or key's access
//! time, which only the first of them writes. A switched-off route is refused before any hook
//! runs.
//!
//! A route `_APP_RUST_FALLBACK_RETIRED` names (a module, or `METHOD path`) is past its fallback's
//! expiry: what it declines is never sent on, and the refusal is the answer, as without an
//! endpoint. The rest of the process still falls back, as does a request declined for its host
//! ([`HostDeclined`]): a customer's site may have a page at that path, which is not the route.
//!
//! `fallback.requests` {`outcome` (`forwarded`, `failed`, `looped` or `retired`), `reason`,
//! `http.route`} counts the declined requests sent on, or that could not be or were not, with
//! why this process declined them (the [`HEADER`] a [`crate::unported::Reason`] names: `projectLists`,
//! `poolWait`, `join`, ...). One that took a second try has `retried` too: what kept the first
//! connection from coming up (`lookup`, `refused`, `reset`, `timeout` or `other`). One PHP answered
//! has `http.response.status_code`, so an error PHP gave is told from one of this process.
//!
//! A shadow process never falls back: it must not write.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use utopia_client::{Client, Error, SendError};
use utopia_http::{Request, Response};
use utopia_telemetry::{Counter, Value};

use crate::platform::HostDeclined;
use crate::telemetry::{ErrorKind, Matched};

pub use crate::unported::HEADER;

/// Marks a request this process sent PHP: one that arrives with it is never sent on again.
pub const MARKER: &str = "x-appwrite-fallback";

/// How long PHP may take: far longer than any request of a route Rust serves, so a PHP that
/// stopped answering holds requests, of the in-flight ones the server allows, a minute at most.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(60);

/// The system resolver can retransmit a lost query after five seconds. Leave time
/// for its reply and the TCP handshake without retrying the HTTP request.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(7);

/// The shortest and longest wait before the second try, in milliseconds. What stopped one request
/// may have stopped others at the same moment, so each waits a time of its own.
const RETRY_WAIT: (u32, u32) = (200, 1_000);

/// Headers of one connection, which a proxy does not pass on (RFC 9110, 7.6.1), and those the
/// hop recomputes: the body's length, and the time this process took.
const HOP: [&str; 12] = [
    "connection",
    "keep-alive",
    "proxy-connection",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "expect",
    "content-length",
    "x-debug-speed",
];

/// Whether PHP serves `request` when this process declines it: a live process with an
/// endpoint, and a request that did not come from a fallback.
pub fn serves(state: &crate::platform::State, request: &Request) -> bool {
    !state.is_shadow() && state.config.fallback.is_some() && !request.has_header(MARKER)
}

/// Carries the action's decision past the lifetime of its context, out of band from HTTP headers.
#[derive(Clone, Copy)]
pub(crate) struct Committed;

/// Left in the extensions of PHP's answer to a declined request: the reason it was declined, so
/// the slow-request log tells the time PHP took from this process's own.
#[derive(Debug, Clone)]
pub struct Forwarded(pub String);

/// Left in the extensions of the answer to a declined request PHP never answered, for the
/// slow-request log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undelivered {
    /// Why this process declined it.
    pub reason: String,
    /// What kept PHP's answer away: what stopped the connection ([`kind`]), or `unconfirmed`.
    pub kind: &'static str,
}

/// What became of a declined request (`fallback.requests`'s `outcome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// PHP answered it.
    Forwarded,
    /// PHP could not be reached in time.
    Failed,
    /// It came from a fallback, so it was not sent on again.
    Looped,
    /// Its route's fallback is retired (`_APP_RUST_FALLBACK_RETIRED`), so the refusal answered it.
    Retired,
}

impl Outcome {
    fn name(self) -> &'static str {
        match self {
            Outcome::Forwarded => "forwarded",
            Outcome::Failed => "failed",
            Outcome::Looped => "looped",
            Outcome::Retired => "retired",
        }
    }
}

/// How a request sent on ended without PHP's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    /// No connection came up, on the second try either.
    NotSent,
    /// PHP may have received it.
    Unconfirmed,
}

/// The answer to a request of this method and route that ended so, in place of the refusal.
type Answer = Box<dyn Fn(Lost, &str, &str) -> Option<Response> + Send + Sync>;

/// Why PHP's answer is missing.
enum Failure {
    /// Nothing of the request was sent.
    NotSent(&'static str),
    /// PHP may have received the request, and served it.
    Unconfirmed,
}

/// The PHP API this process falls back to.
pub struct Fallback {
    client: Client,
    endpoint: String,
    /// `fallback.requests`.
    requests: Counter,
    /// The routes, by method and path, whose fallback is retired.
    retired: HashSet<(String, &'static str)>,
    answer: Option<Answer>,
}

impl Fallback {
    /// Falls back to the PHP API at `endpoint` (`http://appwrite`), counting in `requests`.
    pub fn new(endpoint: &str, requests: Counter) -> Self {
        // A connection of its own for each request.
        let client = Client::new()
            .with_connect_timeout(CONNECT_TIMEOUT)
            .with_timeout(TIMEOUT)
            .with_trace_propagation(false)
            .with_connection_reuse(false);
        let endpoint = endpoint.trim_end_matches('/').to_owned();
        Self { client, endpoint, requests, retired: HashSet::new(), answer: None }
    }

    /// Answers a request that ended without PHP's answer with `answer`, where it has one, in place
    /// of the refusal, whose [`HEADER`] says that nothing serves the route.
    pub fn answering(mut self, answer: impl Fn(Lost, &str, &str) -> Option<Response> + Send + Sync + 'static) -> Self {
        self.answer = Some(Box::new(answer));
        self
    }

    #[cfg(test)]
    pub(crate) fn waiting(mut self, timeout: Duration) -> Self {
        self.client = self.client.with_timeout(timeout);
        self
    }

    /// Never sends on what the routes `retired` (method and path, as registered) decline.
    pub fn retiring(mut self, retired: impl IntoIterator<Item = (String, &'static str)>) -> Self {
        self.retired = retired.into_iter().map(|(method, path)| (method.to_ascii_uppercase(), path)).collect();
        self
    }

    /// Whether this process declined `response`'s request.
    pub fn declined(response: &Response) -> bool {
        response.has_header(HEADER)
    }

    /// PHP's answer to `request`, which this process `declined`, started at `start`; `declined`
    /// itself after commit, on retirement, on a loop or when PHP cannot be reached.
    pub async fn forward(&self, request: &Request, mut declined: Response, start: Instant) -> Response {
        // A layer can add a refusal header after the action committed. Never replay that write.
        if declined.extensions().get::<Committed>().is_some() {
            declined.remove_header(HEADER);
            return declined;
        }
        let reason = declined.header_line(HEADER).unwrap_or_default();
        let matched = declined.extensions().get::<Matched>().and_then(|matched| matched.route);
        let route = matched.unwrap_or("/*");
        if let Some(path) = matched
            && !HostDeclined::names(&reason)
            && self.retires(request.method(), path)
        {
            self.count(Outcome::Retired, &reason, route, None, None);
            return declined;
        }
        if request.has_header(MARKER) {
            tracing::error!(reason, route, "fallback endpoint routes back to Rust");
            self.count(Outcome::Looped, &reason, route, None, None);
            return declined;
        }
        let cache_update = reason == crate::unported::Reason::name(crate::cache_health::Unavailable);
        let update = if cache_update {
            let Some(slot) = crate::cache_health::Update::admit().await else {
                self.count(Outcome::Failed, &reason, route, None, None);
                declined.remove_header(HEADER);
                if let Some(response) =
                    self.answer.as_ref().and_then(|answer| answer(Lost::NotSent, request.method(), route))
                {
                    return replaced(declined, response, start);
                }
                return declined;
            };
            Some(slot)
        } else {
            None
        };
        let mut retried = None;
        match self.send(request, start, &reason, route, &mut retried).await {
            Ok(mut response) => {
                if let Some(slot) = update {
                    slot.complete();
                }
                self.count(Outcome::Forwarded, &reason, route, retried, Some(response.status_code()));
                let forwarded = Forwarded(reason.to_owned());
                // The route and project the metrics name stay this process's.
                *response.extensions_mut() = std::mem::take(declined.extensions_mut());
                response.extensions_mut().insert(forwarded);
                response
            }
            Err(failure) => {
                let kind = match failure {
                    Failure::NotSent(kind) => {
                        if let Some(slot) = update {
                            slot.complete();
                        }
                        kind
                    }
                    Failure::Unconfirmed => "unconfirmed",
                };
                tracing::error!(kind, reason, route, "fallback to PHP failed");
                self.count(Outcome::Failed, &reason, route, retried, None);
                declined.extensions_mut().insert(Undelivered { reason: reason.to_owned(), kind });
                let lost = match failure {
                    Failure::Unconfirmed => Some(Lost::Unconfirmed),
                    Failure::NotSent(_) if cache_update => Some(Lost::NotSent),
                    // What had no second try (a request that cannot be built) fails the same way again.
                    Failure::NotSent(_) => retried.map(|_| Lost::NotSent),
                };
                let answer = lost.zip(self.answer.as_ref());
                match answer.and_then(|(lost, answer)| answer(lost, request.method(), route)) {
                    Some(answer) => replaced(declined, answer, start),
                    None => declined,
                }
            }
        }
    }

    /// Whether `path` (the matched route's) is retired for `method`: a `HEAD` is answered by its
    /// `GET` route, as the router serves it, so it is retired with that route.
    fn retires(&self, method: &str, path: &'static str) -> bool {
        let method = method.to_ascii_uppercase();
        let method = if method == "HEAD" { "GET".to_owned() } else { method };
        self.retired.contains(&(method, path))
    }

    /// Counts a declined request; `reason` is a [`crate::unported::Reason`]'s name, which only this process sets.
    /// `status` is PHP's, where it answered.
    fn count(&self, outcome: Outcome, reason: &str, route: &str, retried: Option<&'static str>, status: Option<u16>) {
        let mut attributes = vec![
            ("outcome", Value::from(outcome.name())),
            ("reason", Value::from(reason)),
            ("http.route", Value::from(route)),
        ];
        attributes.extend(retried.map(|kind| ("retried", Value::from(kind))));
        attributes.extend(status.map(|status| ("http.response.status_code", Value::Int(i64::from(status)))));
        self.requests.add(1, &attributes);
    }

    /// Sends `request` to PHP; `retried` is set to what stopped the first try when there was a second.
    async fn send(
        &self,
        request: &Request,
        start: Instant,
        reason: &str,
        route: &str,
        retried: &mut Option<&'static str>,
    ) -> Result<Response, Failure> {
        let target = match request.query_string() {
            Some(query) => format!("{}{}?{query}", self.endpoint, request.uri()),
            None => format!("{}{}", self.endpoint, request.uri()),
        };
        let mut forwarded = http::Request::builder().method(request.method()).uri(target);
        // The headers `Connection` names are of this connection too.
        let connection = request.header_line("connection").unwrap_or_default().to_ascii_lowercase();
        let named: Vec<&str> = connection.split(',').map(str::trim).collect();
        for (name, values) in request.headers().iter() {
            if HOP.contains(&name) || named.contains(&name) || name == "x-forwarded-for" {
                continue;
            }
            for value in values {
                forwarded = forwarded.header(name, header_value(value)?);
            }
        }
        for line in request.cookie_lines() {
            forwarded = forwarded.header(http::header::COOKIE, header_value(line)?);
        }
        let client = request.header_line("x-forwarded-for");
        let socket = request.remote_addr().map(|address| address.to_string());
        let chain = match (client, socket) {
            (Some(client), Some(socket)) => Some(format!("{client}, {socket}")),
            (client, socket) => client.or(socket),
        };
        if let Some(chain) = chain {
            forwarded = forwarded.header("x-forwarded-for", header_value(&chain)?);
        }
        forwarded = forwarded.header(MARKER, "1");
        let forwarded = forwarded.body(request.body().clone()).map_err(|_| Failure::NotSent("request"))?;
        let begun = Instant::now();
        let mut sent = self.client.send_tracked(forwarded.clone()).await;
        // Whether anything was sent decides, not the kind: a reset can come after PHP got the request.
        if reason != crate::unported::Reason::name(crate::cache_health::Unavailable)
            && let Err(SendError::NotSent(error)) = &sent
            && matches!(error, Error::Dns(_) | Error::Timeout(_) | Error::Connection(_))
        {
            let kind = kind(error);
            tracing::warn!(kind, reason, route, "no connection to PHP, trying once more");
            *retried = Some(kind);
            let (shortest, longest) = RETRY_WAIT;
            let wait = shortest + getrandom::u32().unwrap_or_default() % (longest - shortest + 1);
            utopia_async::sleep(Duration::from_millis(wait.into())).await;
            let left = TIMEOUT.saturating_sub(begun.elapsed());
            sent = self.client.with_timeout(left).send_tracked(forwarded).await;
        }
        let (parts, body) = match sent {
            Ok(response) => response.into_parts(),
            Err(SendError::NotSent(error)) => return Err(Failure::NotSent(kind(&error))),
            // A timeout too: it does not say how far the request got.
            Err(SendError::Unconfirmed(_)) => return Err(Failure::Unconfirmed),
        };
        let mut response = Response::with_body(parts.status, "", body);
        response.set_started(start);
        for (name, value) in &parts.headers {
            if !HOP.contains(&name.as_str()) {
                response.add_header(name.as_str(), String::from_utf8_lossy(value.as_bytes()));
            }
        }
        // Sent here, so the metrics count its size.
        response.flush();
        Ok(response)
    }
}

/// What kept a connection from coming up, for the log and the metrics: the error's own text names
/// the address.
fn kind(error: &Error) -> &'static str {
    match error {
        Error::Dns(_) => "lookup",
        Error::Timeout(_) => "timeout",
        Error::Connection(text) if text.contains("Connection refused") => "refused",
        Error::Connection(text) if text.contains("Connection reset") => "reset",
        _ => "other",
    }
}

/// `answer` with the headers the refusal had for the client (CORS, caching), without what
/// describes the refusal itself.
fn replaced(mut declined: Response, mut answer: Response, start: Instant) -> Response {
    for (name, values) in declined.headers().iter() {
        let name = name.to_ascii_lowercase();
        if HOP.contains(&name.as_str()) || [HEADER, "content-type", "content-encoding"].contains(&name.as_str()) {
            continue;
        }
        answer.remove_header(&name);
        for value in values {
            answer.add_header(&name, value.as_str());
        }
    }
    let error = answer.extensions_mut().remove::<ErrorKind>();
    *answer.extensions_mut() = std::mem::take(declined.extensions_mut());
    if let Some(error) = error {
        answer.extensions_mut().insert(error);
    }
    answer.set_started(start);
    // Sent here, so the metrics count its size.
    answer.flush();
    answer
}

/// `value` as a header value, its bytes as they came: http 1.6 refuses non-ASCII text from a
/// `&str`, but a header may carry it (obs-text), and PHP takes it as sent.
fn header_value(value: &str) -> Result<http::HeaderValue, Failure> {
    http::HeaderValue::from_bytes(value.as_bytes()).map_err(|_| Failure::NotSent("request"))
}
