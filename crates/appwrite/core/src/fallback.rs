//! The PHP API serves the reads this process declines (`_APP_RUST_FALLBACK_ENDPOINT`): a route
//! switched off ([`crate::unported::Disabled`]), a request it has no port of
//! ([`crate::unported`]) or a path it has no route for ([`crate::unported::NotFound`]), all
//! answered with the [`HEADER`]. Only a `GET` or `HEAD` is sent on
//! ([`Fallback::forwards`]): a declined write may already have run Rust's `api` hooks, or more,
//! and PHP would run them again, so its refusal is the answer. With an endpoint set (the PHP API, `http://appwrite` in the
//! stack), [`Fallback::forward`] sends PHP the request as it arrived and answers with PHP's
//! response, so a router sends Rust the routes it serves and needs no retry of its own.
//!
//! What PHP gets: the method, target, headers (the `Cookie` lines included) and body as received,
//! without hop-by-hop headers. `Host` stays the client's, and the socket address is appended to
//! `X-Forwarded-For`, whose leftmost entry PHP reads as the client's address, as behind Traefik.
//! What the client gets: PHP's status, headers and body, buffered (the routes Rust serves answer
//! JSON), with `X-Debug-Speed` measured here. When PHP cannot be reached, the refusal is the
//! answer and the failure is logged.
//!
//! A request refused by its action already ran Rust's `api` hooks, so PHP repeats them: an abuse
//! hit, a session's or key's access time. The routes that refuse today are reads without abuse
//! limits. A switched-off route is refused before any hook runs.
//!
//! A shadow process never falls back: it must not write.

use std::time::{Duration, Instant};

use utopia_client::Client;
use utopia_http::{Request, Response};

pub use crate::unported::HEADER;

/// How long PHP may take: longer than any API request it serves, so only a PHP that stopped
/// answering holds a request this long.
const TIMEOUT: Duration = Duration::from_secs(15 * 60);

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

/// The PHP API this process falls back to.
pub struct Fallback {
    client: Client,
    endpoint: String,
}

impl Fallback {
    /// Falls back to the PHP API at `endpoint` (`http://appwrite`).
    pub fn new(endpoint: &str) -> Self {
        let client = Client::new().with_timeout(TIMEOUT).with_trace_propagation(false);
        Self { client, endpoint: endpoint.trim_end_matches('/').to_owned() }
    }

    /// Whether PHP is sent `request` once this process declines it: only a read.
    pub fn forwards(request: &Request) -> bool {
        matches!(request.method(), "GET" | "HEAD")
    }

    /// Whether this process declined `response`'s request.
    pub fn declined(response: &Response) -> bool {
        response.has_header(HEADER)
    }

    /// PHP's answer to `request`, which this process `declined`, started at `start`; `declined`
    /// itself when PHP cannot be reached.
    pub async fn forward(&self, request: &Request, mut declined: Response, start: Instant) -> Response {
        match self.send(request, start).await {
            Ok(mut response) => {
                // The route and project the metrics name stay this process's.
                *response.extensions_mut() = std::mem::take(declined.extensions_mut());
                response
            }
            Err(error) => {
                let reason = declined.header_line(HEADER).unwrap_or_default();
                tracing::error!(error, reason, path = request.uri(), "fallback to PHP failed");
                declined
            }
        }
    }

    async fn send(&self, request: &Request, start: Instant) -> Result<Response, String> {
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
                forwarded = forwarded.header(name, value);
            }
        }
        for line in request.cookie_lines() {
            forwarded = forwarded.header(http::header::COOKIE, line);
        }
        let client = request.header_line("x-forwarded-for");
        let socket = request.remote_addr().map(|address| address.to_string());
        let chain = match (client, socket) {
            (Some(client), Some(socket)) => Some(format!("{client}, {socket}")),
            (client, socket) => client.or(socket),
        };
        if let Some(chain) = chain {
            forwarded = forwarded.header("x-forwarded-for", chain);
        }
        let forwarded = forwarded.body(request.body().clone()).map_err(|error| error.to_string())?;
        let (parts, body) = self.client.send(forwarded).await.map_err(|error| error.to_string())?.into_parts();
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
