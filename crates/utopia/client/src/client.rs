//! The [`Client`] facade over any [`Adapter`].

use std::path::PathBuf;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use base64::Engine;
use bytes::Bytes;
use http::header::{AUTHORIZATION, HeaderName, HeaderValue};
use http::response::Parts as ResponseParts;
use http::{HeaderMap, Method, Request, Response, Uri};

use crate::adapter::{Adapter, BoxError, BoxFuture, ResponseHook, TransportConfig};
use crate::destinations::Destinations;
use crate::hyper::HyperAdapter;
use crate::redirect;
use crate::request::RequestBuilder;
use crate::tls::Tls;
use crate::{Error, SendError};

/// An immutable, cheaply cloneable async HTTP client.
///
/// Wraps any [`Adapter`] (by default [`HyperAdapter`]) and adds default
/// headers, base URI resolution, authentication helpers, and optional W3C
/// `traceparent` propagation. Every `with_*` method returns a configured clone
/// without mutating the original client.
///
/// PHP: `Utopia\Client\Client`.
#[derive(Debug, Clone)]
pub struct Client {
    adapter: Arc<dyn Adapter>,
    headers: HeaderMap,
    base_uri: Option<Uri>,
    trace_propagation: bool,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    /// Creates a client backed by [`HyperAdapter`] with its default settings
    /// (5 s connect timeout, 30 s total timeout, TLS verification enabled via
    /// `webpki-roots`, connection reuse enabled, redirects off, `Anywhere`
    /// destinations).
    pub fn new() -> Self {
        Self::with_adapter(HyperAdapter::new())
    }

    /// Creates a client backed by a custom [`Adapter`] (for example
    /// [`crate::Retry`] or a test double).
    pub fn with_adapter(adapter: impl Adapter + 'static) -> Self {
        Self { adapter: Arc::new(adapter), headers: HeaderMap::new(), base_uri: None, trace_propagation: false }
    }

    /// Creates a client backed by an already-boxed [`Adapter`].
    pub fn from_arc(adapter: Arc<dyn Adapter>) -> Self {
        Self { adapter, headers: HeaderMap::new(), base_uri: None, trace_propagation: false }
    }

    fn update_transport(&self, f: impl FnOnce(&mut TransportConfig)) -> Self {
        let mut config = self.adapter.config();
        f(&mut config);
        let mut clone = self.clone();
        clone.adapter = self.adapter.with_config(config);
        clone
    }

    /// Restricts which IP addresses the client may connect to (checked right
    /// before dialing every socket, including every redirect hop).
    ///
    /// PHP: `Client::withDestinations()`.
    pub fn with_destinations(&self, destinations: Arc<dyn Destinations>) -> Self {
        self.update_transport(|c| c.destinations = destinations)
    }

    /// Sets the total timeout covering connect, redirects and body transfer.
    ///
    /// PHP: `Client::withTimeout()`.
    pub fn with_timeout(&self, timeout: Duration) -> Self {
        self.update_transport(|c| c.timeout = timeout)
    }

    /// Sets the connect timeout covering DNS resolution and TCP dial.
    ///
    /// PHP: `Client::withConnectTimeout()`.
    pub fn with_connect_timeout(&self, timeout: Duration) -> Self {
        self.update_transport(|c| c.connect_timeout = timeout)
    }

    /// Enables or disables TLS certificate verification.
    ///
    /// Disabling verification is insecure and intended only when a caller
    /// explicitly permits self-signed endpoints (such as user-configured
    /// webhooks). Prefer [`Client::with_custom_ca`] to trust a specific CA.
    ///
    /// PHP: `Client::withSslVerification()`.
    pub fn with_ssl_verification(&self, enabled: bool) -> Self {
        self.update_transport(|c| c.set_ssl_verification(enabled))
    }

    /// Trusts the PEM certificate bundle at `path` instead of the default
    /// `webpki-roots`.
    ///
    /// PHP: `Client::withCustomCA()`.
    pub fn with_custom_ca(&self, path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        self.update_transport(|c| c.set_custom_ca(path))
    }

    /// Trusts the PEM-encoded certificates in `pem` instead of the default
    /// `webpki-roots`.
    pub fn with_custom_ca_pem(&self, pem: impl Into<Vec<u8>>) -> Self {
        let pem = pem.into();
        self.update_transport(|c| c.set_custom_ca_pem(pem))
    }

    /// Configures a PEM client certificate chain and private key file for
    /// mutual TLS (mTLS).
    ///
    /// PHP: `Client::withCertificate()`.
    pub fn with_certificate(&self, cert_path: impl Into<PathBuf>, key_path: impl Into<PathBuf>) -> Self {
        let cert = cert_path.into();
        let key = key_path.into();
        self.update_transport(|c| c.set_certificate(cert, key))
    }

    /// Configures a PEM-encoded client certificate chain and private key in
    /// memory for mutual TLS (mTLS).
    pub fn with_certificate_pem(&self, cert_pem: impl Into<Vec<u8>>, key_pem: impl Into<Vec<u8>>) -> Self {
        let cert = cert_pem.into();
        let key = key_pem.into();
        self.update_transport(|c| c.set_certificate_pem(cert, key))
    }

    /// Sets the minimum TLS protocol version accepted by the client.
    ///
    /// PHP: `Client::withMinTlsVersion()`.
    pub fn with_min_tls_version(&self, version: Tls) -> Self {
        self.update_transport(|c| c.set_min_tls_version(version))
    }

    /// Enables or disables keep-alive connection pooling across requests.
    ///
    /// PHP: `Client::withConnectionReuse()`.
    pub fn with_connection_reuse(&self, enabled: bool) -> Self {
        self.update_transport(|c| c.reuse_connections = enabled)
    }

    /// Sets how long an idle keep-alive connection stays in the pool before
    /// being closed.
    pub fn with_pool_idle_timeout(&self, timeout: Duration) -> Self {
        self.update_transport(|c| c.pool_idle_timeout = timeout)
    }

    /// Enables or disables following `3xx` `Location` redirects (off by
    /// default). When enabled, uses [`redirect::MAX_HOPS`] (50) unless
    /// [`Client::with_max_redirects`] is also set.
    ///
    /// PHP: `Client::withFollowRedirects()`.
    pub fn with_follow_redirects(&self, enabled: bool) -> Self {
        self.update_transport(|c| c.follow_redirects = enabled)
    }

    /// Enables following `3xx` `Location` redirects up to `max_hops` hops.
    /// `0` fails on the first redirect with [`Error::Protocol`].
    ///
    /// PHP: `Client::withFollowRedirects(true, $maxHops)`.
    pub fn with_max_redirects(&self, max_hops: usize) -> Self {
        self.update_transport(|c| {
            c.follow_redirects = true;
            c.max_redirects = max_hops;
        })
    }

    /// Sets the base URI against which relative request URIs are resolved.
    ///
    /// Fails with [`Error::InvalidUri`] if `uri` is not an absolute `http` or
    /// `https` URI with a host.
    ///
    /// PHP: `Client::withBaseUri()`.
    pub fn with_base_uri(&self, uri: impl AsRef<str>) -> Result<Self, Error> {
        let parsed: Uri =
            uri.as_ref().parse().map_err(|e| Error::InvalidUri(format!("Invalid base URI '{}': {e}", uri.as_ref())))?;
        let scheme = parsed.scheme_str().unwrap_or_default();
        if (!scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https"))
            || parsed.host().unwrap_or_default().is_empty()
        {
            return Err(Error::InvalidUri("Base URI must be an absolute HTTP or HTTPS URI.".to_owned()));
        }
        let mut clone = self.clone();
        clone.base_uri = Some(parsed);
        Ok(clone)
    }

    /// Adds a default header sent on every request unless the request already
    /// sets it.
    ///
    /// PHP: `Client::withHeaders()`.
    pub fn with_header<K, V>(&self, name: K, value: V) -> Result<Self, Error>
    where
        K: TryInto<HeaderName>,
        K::Error: std::fmt::Display,
        V: TryInto<HeaderValue>,
        V::Error: std::fmt::Display,
    {
        let name = name.try_into().map_err(|e| Error::InvalidRequest(format!("Invalid header name: {e}")))?;
        let value = value.try_into().map_err(|e| Error::InvalidRequest(format!("Invalid header value: {e}")))?;
        let mut clone = self.clone();
        clone.headers.insert(name, value);
        Ok(clone)
    }

    /// Adds multiple default headers sent on every request unless the request
    /// already sets them.
    ///
    /// PHP: `Client::withHeaders()`.
    pub fn with_headers(&self, headers: HeaderMap) -> Self {
        let mut clone = self.clone();
        for name in headers.keys() {
            clone.headers.remove(name);
            for value in headers.get_all(name) {
                clone.headers.append(name.clone(), value.clone());
            }
        }
        clone
    }

    /// Adds a default HTTP Basic `Authorization` header.
    ///
    /// PHP: `Client::withBasicAuth()`.
    pub fn with_basic_auth(&self, username: &str, password: &str) -> Self {
        let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"));
        let value = HeaderValue::from_str(&format!("Basic {encoded}")).expect("base64 is valid header value");
        let mut clone = self.clone();
        clone.headers.insert(AUTHORIZATION, value);
        clone
    }

    /// Adds a default HTTP Bearer `Authorization` header.
    ///
    /// PHP: `Client::withBearerAuth()`.
    pub fn with_bearer_auth(&self, token: &str) -> Result<Self, Error> {
        self.with_header(AUTHORIZATION, format!("Bearer {token}"))
    }

    /// Propagates the active `utopia-span` trace downstream as a W3C
    /// `traceparent` header. Off by default; skipped when no span is active or
    /// the request already carries a `traceparent` header.
    ///
    /// PHP: `Client::withTracePropagation()`.
    pub fn with_trace_propagation(&self, enabled: bool) -> Self {
        let mut clone = self.clone();
        clone.trace_propagation = enabled;
        clone
    }

    /// Starts building a request with an explicit HTTP `method` and `uri`.
    pub fn request(&self, method: Method, uri: impl Into<String>) -> RequestBuilder<'_> {
        RequestBuilder::new(self, method, uri)
    }

    /// Starts building a `GET` request.
    pub fn get(&self, uri: impl Into<String>) -> RequestBuilder<'_> {
        self.request(Method::GET, uri)
    }

    /// Starts building a `POST` request.
    pub fn post(&self, uri: impl Into<String>) -> RequestBuilder<'_> {
        self.request(Method::POST, uri)
    }

    /// Starts building a `PUT` request.
    pub fn put(&self, uri: impl Into<String>) -> RequestBuilder<'_> {
        self.request(Method::PUT, uri)
    }

    /// Starts building a `PATCH` request.
    pub fn patch(&self, uri: impl Into<String>) -> RequestBuilder<'_> {
        self.request(Method::PATCH, uri)
    }

    /// Starts building a `DELETE` request.
    pub fn delete(&self, uri: impl Into<String>) -> RequestBuilder<'_> {
        self.request(Method::DELETE, uri)
    }

    /// Starts building a `HEAD` request.
    pub fn head(&self, uri: impl Into<String>) -> RequestBuilder<'_> {
        self.request(Method::HEAD, uri)
    }

    /// Sends `request` and returns the complete buffered response.
    ///
    /// PHP: `Client::sendRequest()`.
    pub async fn send(&self, request: Request<Bytes>) -> Result<Response<Bytes>, Error> {
        self.send_with_timeout(request, None).await
    }

    /// Send a built request once, retaining proof of failure before dispatch.
    /// Use this for signed requests when only [SendError::NotSent] permits a retry.
    pub async fn send_tracked(&self, request: Request<Bytes>) -> Result<Response<Bytes>, SendError> {
        self.send_tracked_with_timeout(request, None).await
    }

    pub(crate) async fn send_tracked_with_timeout(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> Result<Response<Bytes>, SendError> {
        let prepared = self.prepare(request).map_err(SendError::NotSent)?;
        self.adapter.send_tracked(prepared, timeout).await
    }

    pub(crate) async fn send_with_timeout(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> Result<Response<Bytes>, Error> {
        let prepared = self.prepare(request)?;
        self.adapter.send(prepared, timeout).await
    }

    /// Sends `request` and forwards each response body chunk to `sink` as it
    /// arrives. Returning `Err` from `sink` aborts the transfer immediately
    /// with [`Error::Stream`].
    ///
    /// PHP: `Client::stream($request, $sink)`.
    pub async fn stream<F>(&self, request: Request<Bytes>, sink: F) -> Result<Response<Bytes>, Error>
    where
        F: FnMut(Bytes) -> Result<(), BoxError> + Send,
    {
        self.stream_internal(request, None, None, sink).await
    }

    /// Sends `request`, invokes `on_response` once the final response headers
    /// arrive, and then forwards each body chunk to `sink`.
    ///
    /// PHP: `Client::stream($request, $sink, $onResponse)`.
    pub async fn stream_with<H, F>(
        &self,
        request: Request<Bytes>,
        mut on_response: H,
        sink: F,
    ) -> Result<Response<Bytes>, Error>
    where
        H: FnMut(&ResponseParts) -> Result<(), BoxError> + Send,
        F: FnMut(Bytes) -> Result<(), BoxError> + Send,
    {
        self.stream_internal(request, None, Some(&mut on_response), sink).await
    }

    pub(crate) async fn stream_internal<F>(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
        mut on_response: Option<ResponseHook<'_>>,
        mut sink: F,
    ) -> Result<Response<Bytes>, Error>
    where
        F: FnMut(Bytes) -> Result<(), BoxError> + Send,
    {
        let prepared = self.prepare(request)?;
        let mut hook_closure;
        let hook = match on_response.as_mut() {
            Some(cb) => {
                hook_closure = |parts: &ResponseParts| cb(parts);
                Some(&mut hook_closure as ResponseHook<'_>)
            }
            None => None,
        };
        self.adapter.stream(prepared, timeout, hook, &mut sink).await
    }

    fn prepare(&self, mut request: Request<Bytes>) -> Result<Request<Bytes>, Error> {
        if let Some(base) = &self.base_uri {
            let uri = request.uri();
            if uri.scheme().is_none() && uri.authority().is_none() {
                *request.uri_mut() = resolve_against_base(base, uri)?;
            }
        }

        for name in self.headers.keys() {
            if !request.headers().contains_key(name) {
                for value in self.headers.get_all(name) {
                    request.headers_mut().append(name.clone(), value.clone());
                }
            }
        }

        #[cfg(feature = "span")]
        if self.trace_propagation
            && !request.headers().contains_key("traceparent")
            && let Some(traceparent) = utopia_span::Span::current_traceparent()
            && let Ok(value) = HeaderValue::from_str(&traceparent)
        {
            request.headers_mut().insert(HeaderName::from_static("traceparent"), value);
        }

        Ok(request)
    }

    pub(crate) fn resolve_uri_str(&self, raw: &str) -> Result<Uri, Error> {
        if let Some(base) = &self.base_uri
            && !raw.contains("://")
            && !raw.starts_with("//")
        {
            return resolve_str_against_base(base, raw);
        }
        raw.parse::<Uri>().map_err(|e| Error::InvalidUri(format!("Invalid request URI '{raw}': {e}")))
    }
}

impl tower_service::Service<Request<Bytes>> for Client {
    type Response = Response<Bytes>;
    type Error = Error;
    type Future = BoxFuture<'static, Result<Response<Bytes>, Error>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request<Bytes>) -> Self::Future {
        let client = self.clone();
        Box::pin(async move { client.send(request).await })
    }
}

fn resolve_against_base(base: &Uri, relative: &Uri) -> Result<Uri, Error> {
    let mut raw = relative.path().to_owned();
    if let Some(query) = relative.query() {
        raw.push('?');
        raw.push_str(query);
    }
    resolve_str_against_base(base, &raw)
}

fn resolve_str_against_base(base: &Uri, relative: &str) -> Result<Uri, Error> {
    let base_scheme = base.scheme_str().unwrap_or("http");
    let base_authority =
        base.authority().ok_or_else(|| Error::InvalidUri("Base URI is missing an authority.".to_owned()))?;
    let (rel_path, rel_query) = match relative.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (relative, None),
    };
    let base_path = base.path();

    let resolved_path = if rel_path.is_empty() {
        if base_path.is_empty() { "/".to_owned() } else { base_path.to_owned() }
    } else if rel_path.starts_with('/') {
        let cleaned = redirect::remove_dot_segments(rel_path);
        if cleaned.is_empty() { "/".to_owned() } else { cleaned }
    } else {
        let mut combined = base_path.to_owned();
        if combined.is_empty() || !combined.ends_with('/') {
            combined.push('/');
        }
        combined.push_str(rel_path);
        let cleaned = redirect::remove_dot_segments(&combined);
        if cleaned.is_empty() { "/".to_owned() } else { cleaned }
    };

    let mut out = format!("{base_scheme}://{base_authority}{resolved_path}");
    if let Some(query) = rel_query {
        out.push('?');
        out.push_str(query);
    }
    out.parse::<Uri>().map_err(|e| Error::InvalidUri(format!("Invalid resolved URI '{out}': {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_paths_against_base_uri() {
        let client = Client::new().with_base_uri("https://api.example.com/v1").unwrap();

        let rel = client.get("users/42?active=1").build().unwrap();
        assert_eq!(rel.uri(), "https://api.example.com/v1/users/42?active=1");

        let root = Request::builder().uri("/health").body(Bytes::new()).unwrap();
        assert_eq!(client.prepare(root).unwrap().uri(), "https://api.example.com/health");

        let absolute = Request::builder().uri("http://other.test/x").body(Bytes::new()).unwrap();
        assert_eq!(client.prepare(absolute).unwrap().uri(), "http://other.test/x");
    }

    #[test]
    fn default_headers_do_not_overwrite_request_headers() {
        let client = Client::new()
            .with_header("x-default", "from-client")
            .unwrap()
            .with_header("x-override", "from-client")
            .unwrap();
        let req = Request::builder()
            .uri("http://example.com/")
            .header("x-override", "from-request")
            .body(Bytes::new())
            .unwrap();
        let prepared = client.prepare(req).unwrap();

        assert_eq!(prepared.headers().get("x-default").unwrap(), "from-client");
        assert_eq!(prepared.headers().get("x-override").unwrap(), "from-request");
    }
}
