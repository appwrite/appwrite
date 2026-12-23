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
//! buffered (the routes Rust serves answer JSON), with `X-Debug-Speed` measured here. When PHP
//! cannot be reached in [`TIMEOUT`], or the request already carries the [`MARKER`] header (an
//! endpoint that routes back to Rust), the refusal is the answer and the failure is logged.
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
//! `poolWait`, `join`, ...).
//!
//! A shadow process never falls back: it must not write.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use utopia_client::Client;
use utopia_http::{Request, Response};
use utopia_telemetry::{Counter, Value};

use crate::platform::HostDeclined;
use crate::telemetry::Matched;

pub use crate::unported::HEADER;

/// Marks a request this process sent PHP: one that arrives with it is never sent on again.
pub const MARKER: &str = "x-appwrite-fallback";

/// How long PHP may take: far longer than any request of a route Rust serves, so a PHP that
/// stopped answering holds requests, of the in-flight ones the server allows, a minute at most.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(60);

/// The system resolver can retransmit a lost query after five seconds. Leave time
/// for its reply and the TCP handshake without retrying the HTTP request.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(7);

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

/// The PHP API this process falls back to.
pub struct Fallback {
    client: Client,
    endpoint: String,
    /// `fallback.requests`.
    requests: Counter,
    /// The routes, by method and path, whose fallback is retired.
    retired: HashSet<(String, &'static str)>,
}

impl Fallback {
    /// Falls back to the PHP API at `endpoint` (`http://appwrite`), counting in `requests`.
    pub fn new(endpoint: &str, requests: Counter) -> Self {
        let client =
            Client::new().with_connect_timeout(CONNECT_TIMEOUT).with_timeout(TIMEOUT).with_trace_propagation(false);
        Self { client, endpoint: endpoint.trim_end_matches('/').to_owned(), requests, retired: HashSet::new() }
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
            self.count(Outcome::Retired, &reason, route);
            return declined;
        }
        if request.has_header(MARKER) {
            tracing::error!(reason, route, "fallback endpoint routes back to Rust");
            self.count(Outcome::Looped, &reason, route);
            return declined;
        }
        match self.send(request, start).await {
            Ok(mut response) => {
                self.count(Outcome::Forwarded, &reason, route);
                let forwarded = Forwarded(reason.to_owned());
                // The route and project the metrics name stay this process's.
                *response.extensions_mut() = std::mem::take(declined.extensions_mut());
                response.extensions_mut().insert(forwarded);
                response
            }
            Err(kind) => {
                tracing::error!(kind, reason, route, "fallback to PHP failed");
                self.count(Outcome::Failed, &reason, route);
                declined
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
    fn count(&self, outcome: Outcome, reason: &str, route: &str) {
        self.requests.add(
            1,
            &[
                ("outcome", Value::from(outcome.name())),
                ("reason", Value::from(reason)),
                ("http.route", Value::from(route)),
            ],
        );
    }

    async fn send(&self, request: &Request, start: Instant) -> Result<Response, &'static str> {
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
        let forwarded = forwarded.body(request.body().clone()).map_err(|_| "request")?;
        let (parts, body) = self.client.send(forwarded).await.map_err(|_| "transport")?.into_parts();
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

/// `value` as a header value, its bytes as they came: http 1.6 refuses non-ASCII text from a
/// `&str`, but a header may carry it (obs-text), and PHP takes it as sent.
fn header_value(value: &str) -> Result<http::HeaderValue, &'static str> {
    http::HeaderValue::from_bytes(value.as_bytes()).map_err(|_| "request")
}
