//! CloudEvents v1.0 pull-based event feeds (`http-feeds.org`) over Redis Streams, memory and
//! HTTP.
//!
//! A producer appends CloudEvents v1.0 entries to an [`Appendable`] store ([`RedisStore`] over
//! Redis Streams or [`MemoryStore`]). A [`Server`] serves batches over `http-feeds.org` query
//! parameters (`lastEventId`, `limit`, `timeout`), returning [`Batch`] responses with immutable
//! `Cache-Control` headers for full historical pages. A [`Consumer`] reads from any [`Readable`]
//! feed — local store or [`Remote`] HTTP endpoint — and tracks its position in a [`Cursor`]
//! ([`RedisCursor`], [`MemoryCursor`], or [`NoneCursor`]).
//!
//! In Redis, a feed's events live in a stream under `feed:<name>` and a consumer's position under
//! `feed:<name>:cursor:<consumer>` ([`key`]).
//!
//! # PHP
//!
//! This crate replaces `utopia-php/feed`. It is wire-compatible with it, down to the Redis Stream
//! layout (`feed:<name>`) and the cursor keys (`feed:<name>:cursor:<consumer>`), so Rust and PHP
//! services share a feed.
//!
//! | PHP (`utopia-php/feed`) | Rust (`utopia-feed`) |
//! |---|---|
//! | `Utopia\CloudEvents\CloudEvent` | [`CloudEvent`] |
//! | `Utopia\Feed\Producer` | [`Producer`] |
//! | `Utopia\Feed\Server` | [`Server`] |
//! | `Utopia\Feed\Consumer` | [`Consumer`] |
//! | `Utopia\Feed\Batch` | [`Batch`] |
//! | `Utopia\Feed\Readable`, `Appendable` | [`Readable`], [`Appendable`] |
//! | `Utopia\Feed\Store\{Redis, Memory, None}` | [`RedisStore`], [`MemoryStore`], [`NoneStore`] |
//! | `Utopia\Feed\Cursor\{Redis, Memory, None}` | [`RedisCursor`], [`MemoryCursor`], [`NoneCursor`] |
//! | `Utopia\Feed\Remote` | [`Remote`] |
//! | `Utopia\Feed\Id`, `Key`, `Extensions` | [`id`], [`key`], [`filter_extensions`] |

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod batch;
mod consumer;
mod cursor;
mod error;
mod event;
pub mod id;
pub mod key;
mod producer;
#[cfg(feature = "http")]
mod remote;
mod server;
mod store;

/// The `lastEventId` sentinel meaning "start from the current tip of the feed" (`Readable::TIP`).
pub const TIP: &str = "$";

/// The CloudEvents batch media type (`Readable::MEDIA_TYPE`).
pub const MEDIA_TYPE: &str = "application/cloudevents-batch+json";

/// Maximum events returned in one batch (`Readable::MAX_BATCH`).
pub const MAX_BATCH: usize = 1_000;

/// Longest a long poll may hold a connection, in milliseconds (`Readable::MAX_TIMEOUT`).
pub const MAX_TIMEOUT_MS: u64 = 30_000;

pub use batch::Batch;
pub use consumer::{Consumer, DEFAULT_BATCH, Start};
#[cfg(feature = "redis")]
pub use cursor::RedisCursor;
pub use cursor::{Cursor, MemoryCursor, NoneCursor};
pub use error::{Error, Result};
pub use event::{
    CloudEvent, ExtensionValue, filter_extensions, format_rfc3339_millis, is_valid_extension_name, now_rfc3339,
};
pub use producer::Producer;
#[cfg(feature = "http")]
pub use remote::Remote;
pub use server::Server;
#[cfg(feature = "redis")]
pub use store::RedisStore;
pub use store::{Appendable, DEFAULT_MAX_SIZE, DEFAULT_POLL_INTERVAL, MemoryStore, NoneStore, Readable};

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;
