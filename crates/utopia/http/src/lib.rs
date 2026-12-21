//! Utopia HTTP: a small web framework on hyper, with routes, hooks,
//! validated parameters, dependency injection, requests, responses and a
//! server.
//!
//! An [`Http`] application holds routes (methods, path templates with
//! `:params`, aliases, `*` wildcards, a catch-all wildcard), hooks by group
//! (init, shutdown, options, error, start, request) and static files. A
//! request is matched, its params are resolved (path, query or body, aliases,
//! defaults, validators) together with the injected resources, and the
//! route's action runs between its hooks. [`Request`] parses headers,
//! cookies, query strings, form and multipart bodies, and JSON bodies (an
//! empty JSON object stays an object); [`Response`] sends status, headers,
//! cookies and the body once, compressed when the client accepts it, or in
//! chunks. [`serve`] runs an application on a TCP socket.
//!
//! Response compression is `utopia-compression`'s ([`compression`] adds the
//! levels and content types [`Response::send`] uses). [`telemetry`] holds
//! the server metrics [`Http::run`] records and the instrument traits an
//! exporter implements to receive them.
//!
//! Everything but the routing table is behind the `server` feature, on by
//! default. Without it the crate is [`Router`] and [`Error`] alone (no hyper,
//! no Tokio).
//!
//! # PHP
//!
//! This crate replaces `utopia-php/http`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `Utopia\Http\Http` (static routes, hooks, mode) | [`Http`] (one value per application) |
//! | `Http::get/post/put/patch/delete/routes/addRoute/wildcard()` | [`Http::get`], ..., [`Http::routes`], [`Http::add_route`], [`Http::wildcard`] → [`RouteBuilder`] |
//! | `Http::init/shutdown/options/error/onStart/onRequest()` | [`Http::init`], ..., [`Http::on_request`] → [`Hook`] |
//! | `Http::match/execute/run/start()` | [`Http::find`], [`Http::execute`], [`Http::run`], [`Http::start`] |
//! | `Http::getMode/setMode/isProduction/...`, `getAllowOverride/setAllowOverride` | [`Http::mode`], ..., [`Http::allow_override`] |
//! | `Http::setCompression*()` | [`Http::set_compression`] with [`Compression`] |
//! | `Http::loadFiles()`, `Utopia\Http\Files` | [`Http::load_files`], [`Files`] |
//! | `Http::resources()/context()`, `Utopia\DI\Container` | [`Http::resources`], [`Http::context`], [`Resources`] |
//! | `Http::getEnv()` | [`Http::env`] |
//! | `Utopia\Servers\Hook`, `Utopia\Http\Route` | [`Hook`], [`Route`] (params: [`Param`]) |
//! | `Utopia\Http\Router`, `RouteMatch` | [`Router`], [`Match`] / [`RouteMatch`] |
//! | `Utopia\Http\Request` + `Adapter\Swoole\Request` | [`Request`] |
//! | `Utopia\Http\Response` + adapter `Response`s | [`Response`], what it sends: [`Wire`], cookies: [`Cookie`] |
//! | `Utopia\Http\TrustedHeaders` | [`TrustedHeaders`] |
//! | `Utopia\Http\View` | none (nothing uses it) |
//! | `Utopia\Http\Exception` (and the other classes raised) | [`Error`] |
//! | `Adapter\Swoole\Server`, `Adapter\SwooleCoroutine\Server`, `Adapter\FPM\Server` | [`serve`] with [`App`] or any [`tower::Service`] |
//! | `Adapter\Swoole\Mode` | [`Mode`], [`Settings`], [`ServerOptions`] |
//! | `Utopia\Compression\Compression::fromAcceptEncoding()` | [`compression::from_accept_encoding`] |
//! | `Http::setTelemetry()`, `Utopia\Telemetry\Adapter` | [`Http::set_telemetry`], [`telemetry::Telemetry`] |
//!
//! Requests are parsed with the semantics of the Swoole adapter Appwrite
//! serves with. Where Rust departs from PHP (types that make an input
//! unrepresentable, the request model being UTF-8, hyper's parser) is
//! recorded under `deviations` in `tests/compat/http/spec.json`; PHP
//! behaviour kept on purpose is under `quirks` there.
//!
//! `utopia-php/telemetry` has no crate yet: [`telemetry`] holds the part of
//! it this crate uses. `Utopia\Servers\Hook` (from `utopia-php/servers`) is
//! [`Hook`].
//!
//! Without the `server` feature, the crate is what the `utopia` PHP extension
//! serves `Utopia\Http\Router` with.

#![warn(missing_docs)]

#[cfg(feature = "server")]
pub mod compression;
#[cfg(feature = "server")]
mod encode;
mod error;
#[cfg(feature = "server")]
mod files;
#[cfg(feature = "server")]
mod headers;
#[cfg(feature = "server")]
mod hook;
#[cfg(feature = "server")]
mod http;
#[cfg(feature = "server")]
mod multipart;
#[cfg(feature = "server")]
mod params;
#[cfg(feature = "server")]
mod request;
#[cfg(feature = "server")]
mod resources;
#[cfg(feature = "server")]
mod response;
#[cfg(feature = "server")]
mod route;
mod router;
#[cfg(feature = "server")]
mod server;
#[cfg(feature = "server")]
pub mod telemetry;
#[cfg(feature = "server")]
mod trusted_headers;

#[cfg(feature = "server")]
pub use compression::{Algorithm, Compression};
pub use error::{Error, Result};
#[cfg(feature = "server")]
pub use files::{EXTENSIONS, File, Files};
#[cfg(feature = "server")]
pub use headers::Headers;
#[cfg(feature = "server")]
pub use hook::{
    Action, BoxFuture, Callback, Check, Default as ParamDefault, DefaultFactory, Hook, IntoResult, Param, Scope,
    ValidatorFactory, action,
};
#[cfg(feature = "server")]
pub use http::{Http, RouteBuilder, RouteMatch, coerce, mode};
#[cfg(feature = "server")]
pub use params::{
    Params, array_to_params, decode_payload, params_value, parse_query, parse_query_bytes, value_to_json,
};
#[cfg(feature = "server")]
pub use request::{Range, Request, SCHEMES};
#[cfg(feature = "server")]
pub use resources::{Resource, Resources};
#[cfg(feature = "server")]
pub use response::{Aborted, Body, CHARSET_UTF8, CHUNK_SIZE, Cookie, Response, Wire, content_type, reason, same_site};
#[cfg(feature = "server")]
pub use route::Route;
pub use router::{Checked, Located, MAX_POSITIONS, METHODS, Match, PLACEHOLDER, PathParams, Router, WILDCARD};
#[cfg(feature = "server")]
pub use server::{App, Compressed, CompressionLayer, Mode, ServerOptions, Settings, serve, serve_listener};
#[cfg(feature = "server")]
pub use trusted_headers::TrustedHeaders;

pub use ::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
#[cfg(feature = "server")]
pub use bytes::Bytes;

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(feature = "server")]
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

/// The lifecycle guide (`lifecycle.md`), compiled and run with the doctests.
#[cfg(feature = "server")]
#[cfg(doctest)]
#[doc = include_str!("../lifecycle.md")]
pub struct Lifecycle;

/// The default minimum body size for compression, in bytes: only larger
/// bodies are compressed.
///
/// PHP: `Http::COMPRESSION_MIN_SIZE_DEFAULT`.
#[cfg(feature = "server")]
pub const COMPRESSION_MIN_SIZE_DEFAULT: usize = 1024;
/// The Brotli quality responses are compressed with.
///
/// PHP: `Http::COMPRESSION_BROTLI_LEVEL_DEFAULT`.
#[cfg(feature = "server")]
pub const COMPRESSION_BROTLI_LEVEL_DEFAULT: i32 = 4;
/// The Zstandard level responses are compressed with.
///
/// PHP: `Http::COMPRESSION_ZSTD_LEVEL_DEFAULT`.
#[cfg(feature = "server")]
pub const COMPRESSION_ZSTD_LEVEL_DEFAULT: i32 = 3;
