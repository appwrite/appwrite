//! [`Transport`] trait, structured delivery outcomes, and [`Mailer`] combining any transport
//! with mandatory [`Unsubscribe`] enforcement and optional OpenTelemetry metrics.

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
#[cfg(feature = "telemetry")]
use opentelemetry::KeyValue;
#[cfg(feature = "telemetry")]
use opentelemetry::metrics::Counter;

use crate::mail::{Mail, ValidationError};
use crate::unsubscribe::{NoUnsubscribe, Unsubscribe, UnsubscribeError};

/// Delivery status for one recipient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryStatus {
    /// Recipient accepted by the transport.
    Success,
    /// Recipient rejected by the transport.
    Failed,
    /// The provider may have accepted this recipient. Do not retry automatically.
    Unconfirmed,
}

/// Per-recipient delivery result returned by a [`Transport`].
#[derive(Clone, PartialEq, Eq)]
pub struct RecipientOutcome {
    /// Recipient email address.
    pub recipient: String,
    /// Delivery status for this recipient.
    pub status: DeliveryStatus,
    /// Transport diagnostic for a failed or unconfirmed recipient.
    pub error: Option<String>,
    /// Protocol status code (e.g. SMTP `550` or `451`) when [`DeliveryStatus::Failed`], if known.
    pub code: Option<u16>,
    /// True when the recipient failure is permanent (e.g. SMTP `5xx`), so retrying cannot succeed.
    pub permanent: bool,
}

impl fmt::Debug for RecipientOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecipientOutcome")
            .field("status", &self.status)
            .field("code", &self.code)
            .field("permanent", &self.permanent)
            .finish_non_exhaustive()
    }
}

/// Summary returned when a transport finishes a send attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendOutcome {
    /// Count of accepted recipients.
    pub delivered: usize,
    /// Per-recipient outcomes.
    pub results: Vec<RecipientOutcome>,
}

impl SendOutcome {
    /// Build a [`SendOutcome`] marking every `to`/`cc`/`bcc` recipient on `mail` as succeeded.
    pub fn success_for(mail: &Mail) -> Self {
        let results: Vec<RecipientOutcome> = mail
            .to
            .iter()
            .chain(mail.cc.iter())
            .chain(mail.bcc.iter())
            .map(|r| RecipientOutcome {
                recipient: r.email.clone(),
                status: DeliveryStatus::Success,
                error: None,
                code: None,
                permanent: false,
            })
            .collect();
        Self { delivered: results.len(), results }
    }
}

/// Transport or upstream failure returned by a [`Transport`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct DeliveryFailure {
    /// Diagnostic message.
    pub message: String,
    /// True when retrying the exact same message cannot succeed (e.g. SMTP 5xx, HTTP 401/403).
    pub permanent: bool,
    /// Protocol status code (SMTP reply code or HTTP status), or `0` if none.
    pub code: u16,
}

impl DeliveryFailure {
    /// Construct a new [`DeliveryFailure`].
    pub fn new(message: impl Into<String>, permanent: bool, code: u16) -> Self {
        Self { message: message.into(), permanent, code }
    }
}

/// Errors returned by a [`Transport::send`] implementation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    /// The transport permanently rejected the request payload (e.g. HTTP 422, attachment too large).
    #[error("{0}")]
    Rejected(String),
    /// The message reached the transport terminator (`<CRLF>.<CRLF>`) before the connection
    /// dropped or timed out; the server may have accepted it, so callers should not blindly retry.
    #[error("{0}")]
    Unconfirmed(String),
    /// Delivery or transport failure.
    #[error(transparent)]
    Delivery(#[from] DeliveryFailure),
}

/// End-to-end error returned by [`Mailer::send`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    /// Message failed validation before policy enforcement or sending.
    #[error(transparent)]
    Validation(#[from] ValidationError),
    /// Message violated the configured [`Unsubscribe`] policy before any transport was called.
    #[error(transparent)]
    Unsubscribe(#[from] UnsubscribeError),
    /// Transport permanently rejected the request payload.
    #[error("{0}")]
    Rejected(String),
    /// Delivery outcome is unknown after the terminating wire boundary; do not blindly retry.
    #[error("{0}")]
    Unconfirmed(String),
    /// Transport or upstream delivery failure.
    #[error(transparent)]
    Delivery(#[from] DeliveryFailure),
}

impl From<TransportError> for SendError {
    fn from(value: TransportError) -> Self {
        match value {
            TransportError::Rejected(msg) => Self::Rejected(msg),
            TransportError::Unconfirmed(msg) => Self::Unconfirmed(msg),
            TransportError::Delivery(err) => Self::Delivery(err),
        }
    }
}

/// Email delivery backend (`SmtpTransport`, `ResendTransport`, `MailgunTransport`,
/// `SendGridTransport`, `MockTransport`).
#[async_trait]
pub trait Transport: Send + Sync {
    /// Short transport identifier (e.g. `"smtp"`, `"resend"`, `"mailgun"`, `"sendgrid"`, `"mock"`).
    fn name(&self) -> &'static str;

    /// Deliver an already-validated, unsubscribe-enforced [`Mail`].
    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError>;
}

#[async_trait]
impl<T: Transport + ?Sized> Transport for Arc<T> {
    fn name(&self) -> &'static str {
        (**self).name()
    }

    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        (**self).send(mail).await
    }
}

#[async_trait]
impl<T: Transport + ?Sized> Transport for Box<T> {
    fn name(&self) -> &'static str {
        (**self).name()
    }

    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        (**self).send(mail).await
    }
}

/// High-level mailer that pairs a [`Transport`] with an [`Unsubscribe`] policy and (when the
/// `telemetry` feature is enabled) records OpenTelemetry `messaging.send` metrics.
///
/// Unsubscribe enforcement always runs before the transport is called, so every backend
/// (`Smtp`, `Resend`, `Mailgun`, `SendGrid`, `Mock`, or custom) obeys the same policy.
pub struct Mailer<T, U = NoUnsubscribe> {
    transport: T,
    unsubscribe: U,
    #[cfg(feature = "telemetry")]
    sends: Counter<u64>,
}

impl<T: Transport, U: fmt::Debug> fmt::Debug for Mailer<T, U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mailer")
            .field("transport", &self.transport.name())
            .field("unsubscribe", &self.unsubscribe)
            .finish()
    }
}

impl<T: Transport> Mailer<T, NoUnsubscribe> {
    /// Build a mailer with no unsubscribe enforcement ([`NoUnsubscribe`]).
    pub fn without_unsubscribe(transport: T) -> Self {
        Self::new(transport, NoUnsubscribe)
    }
}

impl<T: Transport, U: Unsubscribe> Mailer<T, U> {
    /// Build a mailer enforcing `unsubscribe` in front of `transport`.
    pub fn new(transport: T, unsubscribe: U) -> Self {
        #[cfg(feature = "telemetry")]
        let sends = opentelemetry::global::meter("utopia.emails")
            .u64_counter("messaging.send")
            .with_description("Total email send attempts by result, provider, origin, and template")
            .build();
        Self {
            transport,
            unsubscribe,
            #[cfg(feature = "telemetry")]
            sends,
        }
    }

    /// Borrow the underlying [`Transport`].
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Borrow the configured [`Unsubscribe`] policy.
    pub fn unsubscribe(&self) -> &U {
        &self.unsubscribe
    }

    /// Validate `mail`, enforce the configured [`Unsubscribe`] policy, and send through the
    /// configured [`Transport`].
    pub async fn send(&self, mail: &Mail) -> Result<SendOutcome, SendError> {
        if let Err(err) = mail.validate() {
            self.record(mail, "skipped");
            return Err(SendError::Validation(err));
        }

        let headers = match self.unsubscribe.enforce(mail) {
            Ok(headers) => headers,
            Err(err) => {
                self.record(mail, "refused");
                return Err(SendError::Unsubscribe(err));
            }
        };

        // Attachment content is `bytes::Bytes`, so cloning `Mail` here is O(1) per attachment.
        let mut prepared = mail.clone();
        prepared.headers = headers;
        if let Err(err) = prepared.validate_headers() {
            self.record(&prepared, "skipped");
            return Err(SendError::Validation(err));
        }

        match self.transport.send(&prepared).await {
            Ok(outcome) => {
                self.record(&prepared, "success");
                Ok(outcome)
            }
            Err(TransportError::Rejected(msg)) => {
                self.record(&prepared, "skipped");
                Err(SendError::Rejected(msg))
            }
            Err(TransportError::Unconfirmed(msg)) => {
                self.record(&prepared, "unconfirmed");
                Err(SendError::Unconfirmed(msg))
            }
            Err(TransportError::Delivery(err)) => {
                self.record(&prepared, "failure");
                Err(SendError::Delivery(err))
            }
        }
    }

    #[cfg(feature = "telemetry")]
    fn record(&self, mail: &Mail, result: &'static str) {
        let mut attrs = Vec::with_capacity(5);
        attrs.push(KeyValue::new("result", result));
        attrs.push(KeyValue::new("type", "email"));
        attrs.push(KeyValue::new("provider", self.transport.name()));
        if let Some(origin) = &mail.origin {
            attrs.push(KeyValue::new("origin", origin.clone()));
        }
        if let Some(template) = &mail.template {
            attrs.push(KeyValue::new("template", template.clone()));
        }
        self.sends.add(1, &attrs);
    }

    #[cfg(not(feature = "telemetry"))]
    fn record(&self, _mail: &Mail, _result: &'static str) {}
}
