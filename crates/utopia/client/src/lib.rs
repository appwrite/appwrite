//! An async HTTP/1.1 + TLS client over `hyper`, `hyper-rustls` and
//! `utopia-async`.
//!
//! [`Client`] wraps any pluggable [`Adapter`] (by default [`HyperAdapter`])
//! and adds default headers, base URI resolution, authentication helpers,
//! streaming response hooks and optional W3C `traceparent` propagation.
//! [`Destinations`] (such as [`PublicInternet`]) are enforced right before
//! every TCP socket dials an IP address — including every redirect hop — so
//! IP literals, DNS rebinding and redirects cannot reach private or reserved
//! networks.
//!
//! TLS always uses `rustls` with an explicit `aws-lc-rs` provider (no process-wide
//! default provider installation) and trusts Mozilla's `webpki-roots` unless
//! overridden via [`Client::with_custom_ca`] or [`Client::with_custom_ca_pem`].
//!
//! ```
//! use std::sync::Arc;
//! use std::time::Duration;
//!
//! use utopia_client::{Client, PublicInternet};
//!
//! let client = Client::new()
//!     .with_destinations(Arc::new(PublicInternet::new()))
//!     .with_timeout(Duration::from_secs(15))
//!     .with_follow_redirects(true);
//!
//! let request = client
//!     .post("https://example.com/webhooks")
//!     .header("content-type", "application/json")
//!     .body(r#"{"event":"created"}"#)
//!     .build()?;
//! assert_eq!(request.uri(), "https://example.com/webhooks");
//! # Ok::<(), utopia_client::Error>(())
//! ```
//!
//! # PHP
//!
//! This crate replaces `utopia-php/client`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `Utopia\Client\Client` | [`Client`] |
//! | `Utopia\Client\Adapter` | [`Adapter`] |
//! | `Adapter\Curl\Client`, `Adapter\SwooleCoroutine\Client` | [`HyperAdapter`] (on `utopia-async`) |
//! | `Client::sendRequest()`, `Client::stream()` | [`Client::send`], [`Client::stream`], [`Client::stream_with`], plus [`RequestBuilder`] (`get`, `post`, ...) |
//! | `withBaseUri()`, `withHeaders()`, `withBasicAuth()`, `withBearerAuth()` | [`Client::with_base_uri`], [`Client::with_header`], [`Client::with_headers`], [`Client::with_basic_auth`], [`Client::with_bearer_auth`] |
//! | `withTimeout()`, `withConnectTimeout()` | [`Client::with_timeout`], [`Client::with_connect_timeout`] |
//! | `withSslVerification()`, `withCustomCA()`, `withCertificate()`, `withMinTlsVersion()` | [`Client::with_ssl_verification`], [`Client::with_custom_ca`], [`Client::with_certificate`], [`Client::with_min_tls_version`] |
//! | `withConnectionReuse()` (off by default in PHP) | [`Client::with_connection_reuse`] (on by default in Rust, with [`Client::with_pool_idle_timeout`]) |
//! | `withFollowRedirects()` (off by default) | [`Client::with_follow_redirects`], [`Client::with_max_redirects`] |
//! | `withTracePropagation()` | [`Client::with_trace_propagation`] (feature `span`, on by default) |
//! | `Destinations`, `Anywhere`, `PublicInternet`, `IPRange` | [`Destinations`], [`Anywhere`], [`PublicInternet`], [`IpRange`] |
//! | `Decorator\Retry`, `Retry\Strategy`, `Retry\Backoff` | [`Retry`], [`Strategy`], [`Backoff`] |
//! | `Redirect` | [`redirect`] |
//! | `Tls` | [`Tls`] (`V1_2`, `V1_3`) |
//! | `Exception\*` | [`Error`] (`is_network`, `is_request`, `is_retryable`, `php_class`) |

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod adapter;
pub mod destinations;
pub mod redirect;
pub mod retry;

mod client;
mod error;
mod hyper;
mod request;
mod tls;

pub use adapter::{
    Adapter, BoxError, BoxFuture, ChunkSink, DEFAULT_CONNECT_TIMEOUT, DEFAULT_POOL_IDLE_TIMEOUT, DEFAULT_TIMEOUT,
    ResponseHook, TransportConfig,
};
pub use bytes::Bytes;
pub use client::Client;
pub use destinations::{Anywhere, Destinations, IpRange, PublicInternet};
pub use error::{Error, SendError};
pub use http::response::Parts as ResponseParts;
pub use http::{HeaderMap, Method, Request, Response, StatusCode, Uri, Version};
pub use hyper::HyperAdapter;
pub use request::RequestBuilder;
pub use retry::{Backoff, Retry, Strategy};
pub use tls::Tls;

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;
