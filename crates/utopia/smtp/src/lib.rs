//! Async RFC 5321 SMTP client and RFC 5322/MIME message builder.
//!
//! [`Message::builder`] assembles a message: its addresses, subject, text and HTML bodies,
//! headers and [`Attachment`]s, inline or not. [`Message::to_bytes`] writes it out with the
//! MIME tree its parts need, encoding non-ASCII headers and file names on the way.
//!
//! A [`Client`] is one session with a server. It connects in plain text, upgrades with
//! `STARTTLS` or starts with implicit TLS ([`Encryption`]), verifies the certificate against
//! the peer name ([`Tls`]), and authenticates with `AUTH PLAIN` or `AUTH LOGIN`
//! ([`Authenticator`]). [`Client::send`] delivers a [`Message`], and the [`SendResult`] lists
//! the recipients the server accepted and those it refused while taking the others. A failure
//! is an [`Error`] that says whether sending again can succeed ([`Error::is_permanent`]);
//! [`Error::Unconfirmed`] means the server may have queued the message anyway.
//!
//! [`HostValidator`] checks a semicolon-separated list of SMTP hosts, refusing a host that is,
//! or resolves to, an address outside the public internet.
//!
//! # PHP
//!
//! This crate replaces `utopia-php/smtp`.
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
