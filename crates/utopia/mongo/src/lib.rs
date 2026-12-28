//! A MongoDB client: commands, documents, indexes, sessions and
//! transactions, on the official driver (`mongodb`, BSON from `bson`).
//!
//! [`Client`] connects to one server with SCRAM-SHA-256 and runs
//! commands on it: the generic [`Client::query`], and helpers over it for
//! the common commands (insert, find, update, upsert, delete, count,
//! aggregate, indexes, collections). Results are the server's replies as
//! BSON documents. Writes and reads join a [`Session`]'s transaction when
//! [`Options::session`] names one; outside transactions, reads are causally
//! consistent with the client's last reply.
//!
//! [`Auth`] is the SCRAM-SHA-256 conversation as a value; the client
//! itself authenticates through the driver.
//!
//! The driver keeps its own connection pool and session pool: there is no
//! socket to manage, and server sessions are pooled client side
//! ([`Client::start_session`] and [`Client::end_sessions`] are not round
//! trips).
//!
//! # PHP
//!
//! This crate replaces `utopia-php/mongo`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `Utopia\Mongo\Client` | [`Client`] ([`Config`] holds the constructor's parameters) |
//! | `Client::query()` | [`Client::query`], [`Client::query_in`] (the `session` command field), returning [`Reply`] |
//! | `$options` arrays (`session`, `writeConcern`, `limit`, ...) | [`Options`] (`session` and the other fields) |
//! | `startSession()`'s array | [`Session`] |
//! | `getSessionState()`, `getConnectionInfo()` | [`SessionState`], [`ConnectionInfo`] |
//! | `Client::TRANSACTION_*`, `READ_CONCERN_*`, `COMMAND_*` | [`TransactionState`], [`client::READ_CONCERNS`], [`client::command`] |
//! | `upsert()`'s operations | [`Upsert`] |
//! | `Utopia\Mongo\Auth` | [`Auth`] ([`Credentials`] are its options) |
//! | `Utopia\Mongo\Exception` and subclasses | [`Error`] (one variant per class), [`Failure`] (the details) |
//!
//! The commands, the replies and the errors are the ones PHP's client sends
//! and reports, so a PHP service and a Rust service can share a deployment.
//!
//! [`Client`] keeps the state PHP's client keeps per connection: reads
//! outside a transaction are causally consistent as PHP's are, and with no
//! automatic retries it behaves as PHP's single socket. Its session
//! bookkeeping (`txnNumber`, `state`, `lastUse`) and the rules on it are
//! PHP's: a transaction started twice, or committed or aborted when none is
//! in progress, fails as PHP's does.
//!
//! [`Auth`] is the conversation PHP's client runs by hand.
//! [`Error::php_class`] names each error's PHP exception class.
//! [`Client::create_uuid`] makes UUIDv7 ids as `ramsey/uuid` makes them for
//! PHP.
//!
//! With the driver's pools there is no Swoole coroutine switch
//! (`$useCoroutine`) to choose, and `startSession` and `endSessions` are not
//! round trips. PHP's `toObject()` and `toArray()` convert between PHP's two
//! shapes of one BSON document (array and `stdClass`); a [`bson::Document`]
//! is both.
//!
//! In PHP, the guide's first example is
//! `$client->insert('movies', ['name' => 'Inception', 'year' => 2010])` and
//! `$client->find('movies', ['name' => 'Inception'])->cursor->firstBatch`,
//! and its transaction is `startSession()`, `startTransaction($session)`,
//! `insert('orders', [...], ['session' => $session])`,
//! `commitTransaction($session)`, `getSessionState($session)['state']` and
//! `endSessions([$session])`.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod auth;
pub mod client;
mod error;
mod uuid;

pub use auth::{Auth, Credentials};
pub use bson;
pub use client::{
    Client, Config, ConnectionInfo, Options, ReadConcern, Reply, Session, SessionState, TransactionState, Upsert,
    WriteConcern,
};
pub use error::{Error, Failure, Result};
pub use mongodb;

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;
