//! The default HTTP/1.1 + TLS transport over `hyper`, `hyper-rustls` and
//! `utopia-async`.

use std::error::Error as StdError;
use std::fmt;
use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::header::{CONTENT_LENGTH, TRANSFER_ENCODING};
use http::{HeaderValue, Method, Request, Response, Uri};
use http_body_util::{BodyExt, Full};
use hyper_rustls::HttpsConnector;
use hyper_util::client::legacy::Client as LegacyClient;
use hyper_util::client::legacy::connect::Connected;
use utopia_async::hyper::{Executor, Io, Timer};
use utopia_async::net::TcpStream;

use crate::adapter::{Adapter, BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use crate::destinations::Destinations;
use crate::redirect;
use crate::{Error, SendError};

type InnerClient = LegacyClient<HttpsConnector<SafeConnector>, Full<Bytes>>;

#[cfg(feature = "http2")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Protocol {
    Http1,
    Http2,
    Negotiated,
}

/// An async HTTP/1.1 client adapter backed by `hyper` and `utopia-async`.
///
/// - Enforces [`Destinations`] on the exact [`IpAddr`] right before dialing
///   every TCP connection (including every redirect hop), preventing DNS
///   rebinding and IP-literal SSRF.
/// - Builds `rustls` with an explicit `aws-lc-rs` crypto provider and either
///   `webpki-roots` or a caller-supplied CA bundle, without touching global
///   provider state.
/// - Pools idle keep-alive connections via `hyper-util` and `utopia-async`'s
///   timer and executor when `reuse_connections` is enabled.
#[derive(Clone)]
pub struct HyperAdapter {
    #[cfg(feature = "http2")]
    protocol: Protocol,
    replay: Option<fn(&Request<Bytes>) -> bool>,
    config: TransportConfig,
    /// Shared across clones that keep the same `TransportConfig` so cloned
    /// clients reuse the same connection pool; re-allocated on `with_config`.
    inner: Arc<OnceLock<Result<InnerClient, Error>>>,
}

impl fmt::Debug for HyperAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HyperAdapter").field("config", &self.config).finish()
    }
}

impl Default for HyperAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl HyperAdapter {
    /// Creates a new adapter with the default [`TransportConfig`].
    pub fn new() -> Self {
        Self::from_config(TransportConfig::default())
    }

    /// Creates a new adapter with an explicit [`TransportConfig`].
    pub fn from_config(config: TransportConfig) -> Self {
        Self {
            #[cfg(feature = "http2")]
            protocol: Protocol::Http1,
            replay: None,
            config,
            inner: Arc::new(OnceLock::new()),
        }
    }

    /// Retry a buffered, idempotent request once if a previously used socket is reset or
    /// closed before response headers. Both attempts share the request deadline.
    pub fn retry_reused(idempotent: fn(&Request<Bytes>) -> bool) -> Self {
        Self { replay: Some(idempotent), ..Self::new() }
    }

    /// Deprecated name of [`HyperAdapter::retry_reused`].
    #[deprecated(note = "renamed to `retry_reused`")]
    pub fn retry_reused_reset(idempotent: fn(&Request<Bytes>) -> bool) -> Self {
        Self::retry_reused(idempotent)
    }

    /// Create a dedicated HTTP/2 pool for services that require it, such as APNS.
    #[cfg(feature = "http2")]
    pub fn http2() -> Self {
        Self { protocol: Protocol::Http2, ..Self::new() }
    }

    /// Speak HTTP/2 to the servers that offer it during the TLS handshake, and HTTP/1.1 to the
    /// rest. Concurrent requests to an HTTP/2 server share one connection, and servers tend to
    /// keep an idle one open for longer.
    #[cfg(feature = "http2")]
    pub fn negotiated() -> Self {
        Self { protocol: Protocol::Negotiated, ..Self::new() }
    }

    fn client(&self) -> Result<&InnerClient, Error> {
        let initialized = self.inner.get_or_init(|| self.build_client());
        match initialized {
            Ok(client) => Ok(client),
            Err(error) => Err(error.clone()),
        }
    }

    fn build_client(&self) -> Result<InnerClient, Error> {
        let tls_config = self.config.tls.build()?;
        let connector = SafeConnector {
            destinations: self.config.destinations.clone(),
            connect_timeout: Some(self.config.connect_timeout),
            nodelay: true,
            track_reuse: self.replay.is_some(),
            keepalive: if self.config.reuse_connections { Some(Duration::from_secs(60)) } else { None },
        };
        let https = hyper_rustls::HttpsConnectorBuilder::new().with_tls_config(tls_config).https_or_http();
        #[cfg(feature = "http2")]
        let https = match self.protocol {
            Protocol::Http1 => https.enable_http1().wrap_connector(connector),
            Protocol::Http2 => https.enable_http2().wrap_connector(connector),
            Protocol::Negotiated => https.enable_http1().enable_http2().wrap_connector(connector),
        };
        #[cfg(not(feature = "http2"))]
        let https = https.enable_http1().wrap_connector(connector);

        let mut builder = LegacyClient::builder(Executor);
        builder.timer(Timer);
        #[cfg(feature = "http2")]
        if self.protocol == Protocol::Http2 {
            builder.http2_only(true);
        }
        if self.config.reuse_connections {
            builder.pool_idle_timeout(self.config.pool_idle_timeout);
        } else {
            builder.pool_max_idle_per_host(0);
        }
        Ok(builder.build(https))
    }

    async fn execute_buffered(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
        replay: bool,
    ) -> Result<Response<Bytes>, SendError> {
        let deadline = timeout.unwrap_or(self.config.timeout);
        utopia_async::timeout(deadline, self.perform_buffered(request, replay))
            .await
            .map_err(|_| Error::Timeout(format!("Operation timed out after {} ms.", deadline.as_millis())))?
    }

    async fn perform_buffered(&self, request: Request<Bytes>, replay: bool) -> Result<Response<Bytes>, SendError> {
        let client = self.client().map_err(SendError::NotSent)?;
        let mut current = request;
        let max_hops = if self.config.follow_redirects { self.config.max_redirects } else { 0 };

        for hops in 0..=max_hops {
            let response = dispatch(client, &current, replay && hops == 0).await.map_err(|error| {
                // A failed connector after a redirect says nothing about the initial send.
                if hops == 0 { error } else { SendError::Unconfirmed(error.into_error()) }
            })?;
            let (parts, body) = response.into_parts();

            if self.config.follow_redirects && redirect::is_redirect(parts.status, &parts.headers) {
                drop(body);
                if hops == max_hops {
                    return Err(Error::Protocol("Too many redirects.".to_owned()).into());
                }
                current = redirect::follow(&current, parts.status, &parts.headers)?;
                continue;
            }

            let bytes = body.collect().await.map_err(|e| classify_hyper_body_error(&e))?.to_bytes();
            return Ok(Response::from_parts(parts, bytes));
        }

        Err(Error::Protocol("Too many redirects.".to_owned()).into())
    }

    async fn execute_stream<'a, 'b>(
        &'a self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
        on_response: Option<ResponseHook<'b>>,
        sink: ChunkSink<'b>,
    ) -> Result<Response<Bytes>, Error>
    where
        'a: 'b,
    {
        let deadline = timeout.unwrap_or(self.config.timeout);
        utopia_async::timeout(deadline, self.perform_stream(request, on_response, sink))
            .await
            .map_err(|_| Error::Timeout(format!("Operation timed out after {} ms.", deadline.as_millis())))?
    }

    async fn perform_stream<'a, 'b>(
        &'a self,
        request: Request<Bytes>,
        mut on_response: Option<ResponseHook<'b>>,
        sink: ChunkSink<'b>,
    ) -> Result<Response<Bytes>, Error>
    where
        'a: 'b,
    {
        let client = self.client()?;
        let mut current = request;
        let max_hops = if self.config.follow_redirects { self.config.max_redirects } else { 0 };

        for hops in 0..=max_hops {
            let response = dispatch(client, &current, false).await.map_err(SendError::into_error)?;
            let (parts, mut body) = response.into_parts();

            if self.config.follow_redirects && redirect::is_redirect(parts.status, &parts.headers) {
                drop(body);
                if hops == max_hops {
                    return Err(Error::Protocol("Too many redirects.".to_owned()));
                }
                current = redirect::follow(&current, parts.status, &parts.headers)?;
                continue;
            }

            if let Some(hook) = on_response.take() {
                hook(&parts).map_err(|e| Error::Stream(e.to_string()))?;
            }

            while let Some(frame) = body.frame().await {
                let frame = frame.map_err(|e| classify_hyper_body_error(&e))?;
                if let Ok(data) = frame.into_data()
                    && !data.is_empty()
                {
                    sink(data).map_err(|e| Error::Stream(e.to_string()))?;
                }
            }

            return Ok(Response::from_parts(parts, Bytes::new()));
        }

        Err(Error::Protocol("Too many redirects.".to_owned()))
    }
}

impl Adapter for HyperAdapter {
    fn send(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, Error>> {
        let replay = self.replay.is_some_and(|check| check(&request));
        Box::pin(async move { self.execute_buffered(request, timeout, replay).await.map_err(SendError::into_error) })
    }

    fn send_tracked(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, SendError>> {
        Box::pin(self.execute_buffered(request, timeout, false))
    }

    fn stream<'a, 'b>(
        &'a self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
        on_response: Option<ResponseHook<'b>>,
        sink: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, Error>>
    where
        'a: 'b,
    {
        Box::pin(self.execute_stream(request, timeout, on_response, sink))
    }

    fn config(&self) -> TransportConfig {
        self.config.clone()
    }

    fn with_config(&self, config: TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(Self {
            #[cfg(feature = "http2")]
            protocol: self.protocol,
            replay: self.replay,
            config,
            inner: Arc::new(OnceLock::new()),
        })
    }
}

fn validate_uri(uri: &Uri) -> Result<(), Error> {
    let scheme = uri.scheme_str().ok_or_else(|| Error::InvalidUri("Requests must use an absolute URI.".to_owned()))?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(Error::InvalidUri(format!("Unsupported URI scheme: '{scheme}'.")));
    }
    if uri.host().unwrap_or_default().is_empty() {
        return Err(Error::InvalidUri("Requests must use an absolute URI with a host.".to_owned()));
    }
    Ok(())
}

// Hyper carries the same extra on a connection's responses and send errors.
#[derive(Clone, Default)]
struct Used(Arc<AtomicBool>);

fn reused_closed(error: &hyper_util::client::legacy::Error) -> bool {
    let Some(connection) = error.connect_info() else { return false };
    let mut extras = http::Extensions::new();
    connection.get_extras(&mut extras);
    if !extras.get::<Used>().is_some_and(|used| used.0.load(Ordering::Relaxed)) {
        return false;
    }
    let mut cause = error.source();
    while let Some(err) = cause {
        if let Some(io) = err.downcast_ref::<io::Error>() {
            return io.kind() == io::ErrorKind::ConnectionReset;
        }
        // A clean close, such as a server ending an idle connection as the request arrives.
        if err.downcast_ref::<hyper::Error>().is_some_and(hyper::Error::is_incomplete_message) {
            return true;
        }
        cause = err.source();
    }
    false
}

async fn dispatch(
    client: &InnerClient,
    request: &Request<Bytes>,
    replay: bool,
) -> Result<Response<hyper::body::Incoming>, SendError> {
    validate_uri(request.uri()).map_err(SendError::NotSent)?;
    let build = || {
        let mut builder = Request::builder().method(request.method().clone()).uri(request.uri().clone());
        if let Some(headers) = builder.headers_mut() {
            *headers = request.headers().clone();
            // Hyper leaves the length of an empty body out, and some servers (Google's token
            // endpoint) answer 411 without it. RFC 9110 8.6 asks for it where a body is expected.
            if request.body().is_empty()
                && matches!(*request.method(), Method::POST | Method::PUT | Method::PATCH)
                && !headers.contains_key(TRANSFER_ENCODING)
            {
                headers.entry(CONTENT_LENGTH).or_insert(HeaderValue::from_static("0"));
            }
        }
        builder
            .body(Full::new(request.body().clone()))
            .map_err(|e| SendError::NotSent(Error::InvalidRequest(e.to_string())))
    };
    let response = match client.request(build()?).await {
        Err(error) if replay && reused_closed(&error) => client.request(build()?).await,
        result => result,
    };
    if let Ok(response) = &response
        && let Some(used) = response.extensions().get::<Used>()
    {
        used.0.store(true, Ordering::Relaxed);
    }
    response.map_err(|e| {
        // Hyper marks connector failures (including TLS negotiation) before
        // handing a connection to the HTTP sender. Preserve that distinction.
        let error = classify_legacy_error(&e);
        if e.is_connect() { SendError::NotSent(error) } else { SendError::Unconfirmed(error) }
    })
}

/// TCP connector for `hyper` that validates every resolved [`IpAddr`] against
/// [`Destinations`] right before dialing a socket.
#[derive(Debug, Clone)]
struct SafeConnector {
    destinations: Arc<dyn Destinations>,
    connect_timeout: Option<Duration>,
    nodelay: bool,
    track_reuse: bool,
    keepalive: Option<Duration>,
}

#[derive(Debug)]
enum ConnectError {
    InvalidUri(String),
    Dns(String),
    Destination(String),
    Timeout(String),
    Connection(String),
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectError::InvalidUri(m)
            | ConnectError::Dns(m)
            | ConnectError::Destination(m)
            | ConnectError::Timeout(m)
            | ConnectError::Connection(m) => f.write_str(m),
        }
    }
}

impl StdError for ConnectError {}

impl SafeConnector {
    async fn connect(self, uri: Uri) -> Result<Io<TcpStream>, ConnectError> {
        let scheme = uri
            .scheme_str()
            .ok_or_else(|| ConnectError::InvalidUri("Requests must use an absolute URI.".to_owned()))?;
        if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
            return Err(ConnectError::InvalidUri(format!("Unsupported URI scheme: '{scheme}'.")));
        }
        let raw_host = uri
            .host()
            .filter(|h| !h.is_empty())
            .ok_or_else(|| ConnectError::InvalidUri("URI is missing a host.".to_owned()))?;
        let host = raw_host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(raw_host);
        let port = uri.port_u16().unwrap_or(if scheme.eq_ignore_ascii_case("https") { 443 } else { 80 });

        let deadline = self.connect_timeout.map(|t| Instant::now() + t);

        // Resolve literal IP or DNS within the connect timeout budget.
        let resolved: Vec<SocketAddr> = if let Ok(ip) = host.parse::<IpAddr>() {
            vec![SocketAddr::new(ip, port)]
        } else {
            let lookup = utopia_async::net::lookup_host((host, port));
            let result = match remaining(deadline) {
                Some(budget) => utopia_async::timeout(budget, lookup)
                    .await
                    .map_err(|_| ConnectError::Timeout(format!("DNS lookup timed out for '{host}'.")))?,
                None => lookup.await,
            };
            let addrs: Vec<SocketAddr> =
                result.map_err(|e| ConnectError::Dns(format!("Could not resolve host '{host}': {e}")))?.collect();
            if addrs.is_empty() {
                return Err(ConnectError::Dns(format!("Could not resolve host '{host}': no addresses returned.")));
            }
            addrs
        };

        // Enforce Destinations against every resolved IP before opening a socket.
        let allowed: Vec<SocketAddr> =
            resolved.iter().copied().filter(|addr| self.destinations.allows(addr.ip())).collect();
        if allowed.is_empty() {
            let refused = resolved[0].ip();
            return Err(ConnectError::Destination(format!(
                "Connection to {refused} refused: not an allowed destination."
            )));
        }

        // Dial allowed addresses in turn, sharing the remaining connect budget.
        let mut last_error: Option<ConnectError> = None;
        let count = allowed.len();
        for (index, addr) in allowed.into_iter().enumerate() {
            let attempt = match remaining(deadline) {
                Some(left) => {
                    let share = left / ((count - index) as u32).max(1);
                    match utopia_async::timeout(share, TcpStream::connect(addr)).await {
                        Ok(Ok(stream)) => Ok(stream),
                        Ok(Err(e)) => Err(ConnectError::Connection(format!("Failed to connect to {addr}: {e}"))),
                        Err(_) => Err(ConnectError::Timeout(format!("Connect timed out dialing {addr}."))),
                    }
                }
                None => TcpStream::connect(addr)
                    .await
                    .map_err(|e| ConnectError::Connection(format!("Failed to connect to {addr}: {e}"))),
            };

            match attempt {
                Ok(stream) => {
                    if self.nodelay {
                        let _ = stream.set_nodelay(true);
                    }
                    if self.keepalive.is_some() {
                        let _ = stream.set_keepalive(self.keepalive);
                    }
                    let io = Io::new(stream);
                    return Ok(if self.track_reuse {
                        io.with_metadata(|| Connected::new().extra(Used::default()))
                    } else {
                        io
                    });
                }
                Err(err) => last_error = Some(err),
            }
        }

        Err(last_error
            .unwrap_or_else(|| ConnectError::Connection("Failed to connect to any resolved address.".to_owned())))
    }
}

fn remaining(deadline: Option<Instant>) -> Option<Duration> {
    deadline.map(|end| end.saturating_duration_since(Instant::now()).max(Duration::from_millis(1)))
}

impl tower_service::Service<Uri> for SafeConnector {
    type Response = Io<TcpStream>;
    type Error = ConnectError;
    type Future = Pin<Box<dyn Future<Output = Result<Io<TcpStream>, ConnectError>> + Send>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        Box::pin(self.clone().connect(uri))
    }
}

fn cause_chain(error: &dyn StdError) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let text = cause.to_string();
        if !text.is_empty() && !message.contains(&text) {
            message.push_str(": ");
            message.push_str(&text);
        }
        source = cause.source();
    }
    message
}

fn classify_legacy_error(error: &hyper_util::client::legacy::Error) -> Error {
    if let Some(classified) = inspect_error(error, error) {
        return classified;
    }
    Error::Connection(cause_chain(error))
}

fn inspect_error(err: &(dyn StdError + 'static), root: &dyn StdError) -> Option<Error> {
    if let Some(connect) = err.downcast_ref::<ConnectError>() {
        return Some(match connect {
            ConnectError::InvalidUri(m) => Error::InvalidUri(m.clone()),
            ConnectError::Dns(m) => Error::Dns(m.clone()),
            ConnectError::Destination(m) => Error::Destination(m.clone()),
            ConnectError::Timeout(m) => Error::Timeout(m.clone()),
            ConnectError::Connection(m) => Error::Connection(m.clone()),
        });
    }
    if err.downcast_ref::<rustls::Error>().is_some() {
        return Some(Error::Tls(cause_chain(root)));
    }
    if let Some(io_err) = err.downcast_ref::<io::Error>() {
        if let Some(inner) = io_err.get_ref()
            && let Some(found) = inspect_error(inner, root)
        {
            return Some(found);
        }
        if io_err.kind() == io::ErrorKind::TimedOut {
            return Some(Error::Timeout(cause_chain(root)));
        }
    }
    if let Some(hyper_err) = err.downcast_ref::<hyper::Error>() {
        if let Some(found) = hyper_err.source().and_then(|src| inspect_error(src, root)) {
            return Some(found);
        }
        return Some(classify_hyper_error(hyper_err, root));
    }
    err.source().and_then(|src| inspect_error(src, root))
}

fn classify_hyper_body_error(error: &hyper::Error) -> Error {
    classify_hyper_error(error, error)
}

fn classify_hyper_error(hyper_err: &hyper::Error, root: &dyn StdError) -> Error {
    if hyper_err.is_timeout() {
        return Error::Timeout(cause_chain(root));
    }
    if hyper_err.is_parse() || hyper_err.is_parse_status() || hyper_err.is_parse_too_large() {
        return Error::InvalidResponse(cause_chain(root));
    }
    if hyper_err.is_closed() || hyper_err.is_canceled() || hyper_err.is_incomplete_message() {
        return Error::Connection(cause_chain(root));
    }
    Error::Protocol(cause_chain(root))
}
