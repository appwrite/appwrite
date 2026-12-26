//! Email addresses and outgoing mail.
//!
//! [`Email`] parses an address (trimmed, lower-cased, split at its single `@`), validates it, and
//! gives its canonical form with its mail [`Provider`]'s aliases removed (Gmail's `+tags` and
//! dots, for example), so one mailbox counts once. The rest is behind Cargo features: embedded
//! free and disposable domain lists (`lists`), request validators (`service`), and async
//! outgoing `Mail` delivery that enforces an `Unsubscribe` policy before any `Transport` is
//! called (`mail`).
//!
//! ## Naming
//!
//! - [`Email`] — a parsed email address (`local@domain`).
//! - [`Provider`] — a mailbox provider (`Gmail`, `Outlook`, `Yahoo`, …) for canonicalization.
//! - `Mail` *(feature `mail`)* — an outgoing email message (`from`, `to`, `subject`, `html`, `attachments`, `headers`).
//! - `Transport` *(feature `mail`)* — an email delivery backend (`SmtpTransport`, `ResendTransport`, `MailgunTransport`, `SendGridTransport`, `SesTransport`, `BirdTransport`, `MockTransport`).
//! - `Mailer` *(feature `mail`)* — pairs a `Transport` with an `Unsubscribe` policy so unsubscribe rules are enforced before any transport is called.
//!
//! ## Cargo features
//!
//! - `lists` *(default)* — embeds compile-time hash tables (`build.rs`) for free and disposable domains ([`Lists`], [`DomainList`]). Disable via `default-features = false` when you only need parsing or sending.
//! - `service` — enables `Address` (parsed domain via `utopia-domains`) and `utopia-validators` request validators (implies `lists`).
//! - `mail` — enables `Mail`, `Mailer`, `Transport`, `Unsubscribe` / `OneClickPolicy`, and the built-in transports (`SmtpTransport`, `ResendTransport`, `MailgunTransport`, `SendGridTransport`, `SesTransport`, `BirdTransport`, `MockTransport`).
//! - `telemetry` — records OpenTelemetry `messaging.send` counters in `Mailer` (implies `mail`).
//!
//! # PHP
//!
//! This crate replaces `utopia-php/emails`. The `service` feature's validators also back the PHP
//! extension's `Utopia\Emails\Validator\*` classes (`emails-validators`).

#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod canonicals;
mod email;
mod error;
#[cfg(feature = "lists")]
mod lists;

pub use canonicals::{Canonical, PROVIDERS, Provider};
pub use email::{DOMAIN_MAX_LENGTH, Email, LOCAL_MAX_LENGTH};
pub use error::Error;
#[cfg(feature = "lists")]
pub use lists::{DomainList, Lists};

// Address parsing and the email validators as Rust values (`service`), for Appwrite's Rust services
// and the PHP extension's `Utopia\Emails\Validator\*` (`emails-validators`).
#[cfg(feature = "service")]
mod address;
#[cfg(feature = "service")]
mod validator;
#[cfg(feature = "service")]
pub use address::{Address, Format};
#[cfg(feature = "service")]
pub use validator::{EmailCorporate, EmailDomain, EmailLocal, EmailNotDisposable, EmailValidator};

// Outgoing mail sending, unsubscribe enforcement, template rendering, and delivery transports (`mail`).
#[cfg(feature = "mail")]
pub mod mail;
#[cfg(feature = "mail")]
pub mod mailer;
#[cfg(feature = "mail")]
pub mod template;
#[cfg(feature = "mail")]
pub mod transports;
#[cfg(feature = "mail")]
pub mod unsubscribe;

#[cfg(feature = "mail")]
pub use crate::mail::{Attachment, Mail, Recipient, ValidationError, format_address, html_to_text};
#[cfg(feature = "mail")]
pub use crate::mailer::{
    DeliveryFailure, DeliveryStatus, Mailer, RecipientOutcome, SendError, SendOutcome, Transport, TransportError,
};
#[cfg(feature = "mail")]
pub use crate::template::{
    DEFAULT_PREVIEW_MAX_LEN, EmailRenderInput, RenderedMail, TemplateError, TemplateRegistry, Variable, escape_html,
    nl2p, strip_tags, strtr,
};
#[cfg(feature = "mail")]
pub use crate::transports::{
    BirdCategory, BirdTransport, MailgunConfig, MailgunTransport, MockTransport, ResendConfig, ResendTransport,
    SendGridConfig, SendGridTransport, SesTransport, SmtpConfig, SmtpTransport, parse_smtp_hosts,
};
#[cfg(feature = "mail")]
pub use crate::unsubscribe::{
    Classification, ConditionalUnsubscribe, NoUnsubscribe, OneClickConfig, OneClickPolicy, TemplateClassifier,
    Unsubscribe, UnsubscribeError,
};

/// The README, compiled and run with the doctests when both `lists` and `mail` are active.
#[cfg(all(doctest, feature = "lists", feature = "mail"))]
#[doc = include_str!("../README.md")]
pub struct ReadMe;
