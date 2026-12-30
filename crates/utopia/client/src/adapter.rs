//! The pluggable transport [`Adapter`] contract and shared transport settings.

use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::response::Parts as ResponseParts;
use http::{Request, Response};

use crate::destinations::{Anywhere, Destinations};
use crate::redirect;
use crate::tls::{ClientCertificate, Tls, TlsSettings};
use crate::{Error, SendError};

/// Default TCP + DNS connect timeout (5 seconds).
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Default total request timeout (30 seconds).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Default idle lifetime of pooled keep-alive connections (90 seconds).
pub const DEFAULT_POOL_IDLE_TIMEOUT: Duration = Duration::from_secs(90);

/// A boxed, `Send` future returned by [`Adapter`] methods.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Type-erased error accepted from streaming callbacks.
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Streaming response body callback invoked for each non-empty chunk as it arrives.
pub type ChunkSink<'a> = &'a mut (dyn FnMut(Bytes) -> Result<(), BoxError> + Send);

/// Callback invoked with the final response's [`http::response::Parts`] before
/// body chunks stream.
pub type ResponseHook<'a> = &'a mut (dyn FnMut(&ResponseParts) -> Result<(), BoxError> + Send);

/// Transport-level configuration shared by [`Adapter`] implementations.
#[derive(Debug, Clone)]
pub struct TransportConfig {
    /// Where the transport may connect (enforced on every connection and redirect hop).
    pub destinations: Arc<dyn Destinations>,
    /// Total request timeout (connect + send + redirects + reading the body).
    pub timeout: Duration,
    /// Connect timeout covering DNS resolution and TCP dial.
    pub connect_timeout: Duration,
    /// TLS verification, root certificates, mTLS identity and minimum protocol version.
    pub(crate) tls: TlsSettings,
    /// Whether idle keep-alive connections are pooled for reuse across requests.
    pub reuse_connections: bool,
    /// How long an idle pooled connection is kept before closing.
    pub pool_idle_timeout: Duration,
    /// Whether `3xx` responses with a `Location` header are followed automatically.
    pub follow_redirects: bool,
    /// Maximum number of redirects followed when `follow_redirects` is enabled.
    pub max_redirects: usize,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            destinations: Arc::new(Anywhere),
            timeout: DEFAULT_TIMEOUT,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            tls: TlsSettings::default(),
            reuse_connections: true,
            pool_idle_timeout: DEFAULT_POOL_IDLE_TIMEOUT,
            follow_redirects: false,
            max_redirects: redirect::MAX_HOPS,
        }
    }
}

impl TransportConfig {
    pub(crate) fn set_ssl_verification(&mut self, enabled: bool) {
        self.tls.verify = enabled;
    }

    pub(crate) fn set_custom_ca(&mut self, path: PathBuf) {
        self.tls.custom_ca_path = Some(path);
        self.tls.custom_ca_pem = None;
    }

    pub(crate) fn set_custom_ca_pem(&mut self, pem: Vec<u8>) {
        self.tls.custom_ca_pem = Some(pem);
        self.tls.custom_ca_path = None;
    }

    pub(crate) fn set_certificate(&mut self, cert: PathBuf, key: PathBuf) {
        self.tls.client_cert = Some(ClientCertificate::Files { cert, key });
    }

    pub(crate) fn set_certificate_pem(&mut self, cert: Vec<u8>, key: Vec<u8>) {
        self.tls.client_cert = Some(ClientCertificate::Pem { cert, key });
    }

    pub(crate) fn set_min_tls_version(&mut self, version: Tls) {
        self.tls.min_version = version;
    }
}

/// An HTTP transport capable of buffered and streaming exchanges.
///
/// Decorators such as [`crate::Retry`] implement this trait too, so they
/// compose transparently under [`crate::Client`].
///
/// PHP: `Utopia\Client\Adapter` and `Utopia\Client\Psr18\ResponseStreamingClientInterface`.
pub trait Adapter: Send + Sync + fmt::Debug {
    /// Sends `request` and returns the complete buffered response.
    ///
    /// When `timeout` is `Some`, it overrides the transport's default total
    /// timeout for this request only.
    fn send(&self, request: Request<Bytes>, timeout: Option<Duration>)
    -> BoxFuture<'_, Result<Response<Bytes>, Error>>;

    /// Like [Adapter::send], but mark a failure as [SendError::NotSent] only
    /// when the adapter knows no request bytes were sent on any attempt.
    /// Adapters without that guarantee conservatively report an unknown outcome.
    /// Decorators that retry must override this method to dispatch only once.
    fn send_tracked(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, SendError>> {
        Box::pin(async move { self.send(request, timeout).await.map_err(SendError::Unconfirmed) })
    }

    /// Sends `request`, optionally invoking `on_response` once the final
    /// response headers arrive, and forwarding each body chunk to `sink`.
    ///
    /// The returned response carries the final status, version and headers with
    /// an empty body.
    fn stream<'a, 'b>(
        &'a self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
        on_response: Option<ResponseHook<'b>>,
        sink: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, Error>>
    where
        'a: 'b;

    /// Returns a copy of this adapter's current transport configuration.
    fn config(&self) -> TransportConfig {
        TransportConfig::default()
    }

    /// Returns a new adapter instance with `config` applied.
    fn with_config(&self, config: TransportConfig) -> Arc<dyn Adapter>;
}
