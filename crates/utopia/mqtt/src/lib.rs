//! MQTT 3.1.1 and 5 broker primitives: packets, subscriptions and transport-independent dispatch.
//! Borrow packet fields from one complete frame. Keep the unconsumed tail for the next read.
//!
//! # PHP
//!
//! This crate replaces `utopia-php/mqtt`, and its broker primitives match that package's.
mod wire;
pub use wire::*;

/// The default per-packet limit in PHP's TCP and WebSocket adapters.
pub const MAX_PACKET_SIZE: usize = 64_000;
pub const QOS_1: u8 = 1;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum Error {
    #[error("incomplete MQTT packet")]
    Incomplete,
    #[error("malformed MQTT packet")]
    Malformed,
    #[error("MQTT size limit exceeded")]
    TooLarge,
    #[error("unsupported MQTT protocol or packet")]
    Unsupported,
    #[error("unexpected MQTT state")]
    State,
    #[error("no free MQTT packet identifiers")]
    Exhausted,
}
pub type Result<T> = std::result::Result<T, Error>;
mod connection;
mod store;
pub use connection::{Connection, Delivery};
pub use store::{Store, Subscribers};

mod server;
pub use server::{Decision, Handler, Output, Server};
