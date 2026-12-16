//! Async RFC 5321 SMTP client and RFC 5322/MIME message builder.
//!
//! Mirrors PHP's `Utopia\SMTP` package:
//!
//! | PHP (`Utopia\SMTP`) | Rust (`utopia_smtp`) |
//! |---|---|
//! | `Client` | [`Client`] |
//! | `Message`, `MessageBuilder` | [`Message`], [`MessageBuilder`] |
//! | `Address`, `Envelope` | [`Address`], [`Envelope`] |
//! | `Attachment` | [`Attachment`] |
//! | `Encryption` | [`Encryption`] |
//! | `Auth\Plain`, `Auth\Login` | [`Authenticator`] |
//! | `Timeouts`, `Tls`, `Target` | [`Timeouts`], [`Tls`], [`Target`] |
//! | `Capabilities`, `Reply`, `Outcome` | [`Capabilities`], [`Reply`], [`Outcome`] |
//! | `Result` | [`SendResult`] |
//! | `Exception\*` | [`Error`] |

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod address;
mod client;
mod error;
mod host;
pub mod mime;
mod reply;

pub use crate::address::{Address, Envelope};
pub use crate::client::{Authenticator, Client, Encryption, SendResult, Target, Timeouts, Tls};
pub use crate::error::{Error, Result};
pub use crate::host::{HostValidator, Lookup, PublicHostname, RecursiveLookup, parse_servers};
pub use crate::mime::{Attachment, Message, MessageBuilder};
pub use crate::reply::{Capabilities, Outcome, Reply};

/// The README, compiled and verified with doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadMe;
