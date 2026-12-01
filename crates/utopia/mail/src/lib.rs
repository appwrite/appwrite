//! High-level email sending library with mandatory unsubscribe policy enforcement and
//! pluggable providers (`Smtp`, `Resend`, `Mailgun`, `SendGrid`, `Mock`).
//!
//! Every [`Mailer`] combines a [`Provider`] with an [`Unsubscribe`] policy so unsubscribe
//! rules are enforced uniformly before an email reaches any transport or API provider.

#![warn(missing_docs)]

pub mod message;
pub mod provider;
pub mod providers;
pub mod unsubscribe;

pub use crate::message::{
    ATTACHMENT_MALFORMED, Attachment, Email, HEADER_MALFORMED, NAME_MALFORMED, RECIPIENT_DOMAIN_INVALID,
    RECIPIENT_EMPTY, RECIPIENT_MALFORMED, Recipient, SENDER_MALFORMED, SUBJECT_MALFORMED, ValidationError,
    format_address, html_to_text,
};
pub use crate::provider::{
    DeliveryFailure, DeliveryStatus, Mailer, Provider, ProviderError, RecipientOutcome, SendError, SendOutcome,
};
pub use crate::providers::{
    MailgunConfig, MailgunProvider, MockProvider, ResendConfig, ResendProvider, SendGridConfig, SendGridProvider,
    SmtpConfig, SmtpProvider, parse_smtp_hosts,
};
pub use crate::unsubscribe::{
    Classification, ConditionalUnsubscribe, NoUnsubscribe, OneClickConfig, OneClickPolicy, TemplateClassifier,
    Unsubscribe, UnsubscribeError,
};

/// The README, compiled and verified with doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadMe;
