//! Provider trait, structured delivery outcomes, and [`Mailer`] combining any provider with
//! mandatory [`Unsubscribe`] enforcement and OpenTelemetry metrics.

use std::sync::Arc;

use async_trait::async_trait;
use opentelemetry::KeyValue;
use opentelemetry::metrics::Counter;

use crate::message::{Email, ValidationError};
use crate::unsubscribe::{NoUnsubscribe, Unsubscribe, UnsubscribeError};

/// Delivery status for one recipient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryStatus {
    Success,
    Failed,
}

/// Per-recipient delivery result returned by a [`Provider`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipientOutcome {
    pub recipient: String,
    pub status: DeliveryStatus,
    pub error: Option<String>,
}

/// Summary returned when a provider finishes a send attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendOutcome {
    pub delivered: usize,
    pub results: Vec<RecipientOutcome>,
}

impl SendOutcome {
    pub fn success_for(email: &Email) -> Self {
        let results: Vec<RecipientOutcome> = email
            .to
            .iter()
            .chain(email.cc.iter())
            .chain(email.bcc.iter())
            .map(|r| RecipientOutcome { recipient: r.email.clone(), status: DeliveryStatus::Success, error: None })
            .collect();
        Self { delivered: results.len(), results }
    }
}

/// Transport or upstream failure returned by a [`Provider`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct DeliveryFailure {
    pub message: String,
    /// True when the upstream indicated retrying the same message cannot succeed (e.g. SMTP 5xx).
    pub permanent: bool,
    /// Protocol status code (SMTP reply code or HTTP status), or `0` if none.
    pub code: u16,
}

impl DeliveryFailure {
    pub fn new(message: impl Into<String>, permanent: bool, code: u16) -> Self {
        Self { message: message.into(), permanent, code }
    }
}

/// Errors returned by a [`Provider::send`] implementation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    /// The provider permanently rejected the request payload (e.g. Resend HTTP 422).
    #[error("{0}")]
    ProviderRejected(String),
    /// Delivery or transport failure.
    #[error(transparent)]
    Delivery(#[from] DeliveryFailure),
}

/// End-to-end error returned by [`Mailer::send`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    #[error(transparent)]
    Validation(#[from] ValidationError),
    #[error(transparent)]
    Unsubscribe(#[from] UnsubscribeError),
    #[error("{0}")]
    ProviderRejected(String),
    #[error(transparent)]
    Delivery(#[from] DeliveryFailure),
}

impl From<ProviderError> for SendError {
    fn from(value: ProviderError) -> Self {
        match value {
            ProviderError::ProviderRejected(msg) => Self::ProviderRejected(msg),
            ProviderError::Delivery(err) => Self::Delivery(err),
        }
    }
}

/// Email delivery backend (`SmtpProvider`, `ResendProvider`, `MailgunProvider`, `SendGridProvider`, `MockProvider`).
#[async_trait]
pub trait Provider: Send + Sync {
    /// Short provider identifier (e.g. `"smtp"`, `"resend"`, `"mailgun"`, `"sendgrid"`, `"mock"`).
    fn name(&self) -> &'static str;

    /// Deliver an already-validated, unsubscribe-enforced [`Email`].
    async fn send(&self, email: &Email) -> Result<SendOutcome, ProviderError>;
}

#[async_trait]
impl<P: Provider + ?Sized> Provider for Arc<P> {
    fn name(&self) -> &'static str {
        (**self).name()
    }

    async fn send(&self, email: &Email) -> Result<SendOutcome, ProviderError> {
        (**self).send(email).await
    }
}

#[async_trait]
impl<P: Provider + ?Sized> Provider for Box<P> {
    fn name(&self) -> &'static str {
        (**self).name()
    }

    async fn send(&self, email: &Email) -> Result<SendOutcome, ProviderError> {
        (**self).send(email).await
    }
}

/// High-level mailer that pairs a [`Provider`] with an [`Unsubscribe`] policy and records
/// OpenTelemetry `messaging.send` metrics.
///
/// Unsubscribe enforcement always runs before the provider is called, so every backend
/// (`Smtp`, `Resend`, `Mailgun`, `SendGrid`, `Mock`, or custom) obeys the same policy.
pub struct Mailer<P, U = NoUnsubscribe> {
    provider: P,
    unsubscribe: U,
    sends: Counter<u64>,
}

impl<P: Provider> Mailer<P, NoUnsubscribe> {
    /// Build a mailer with no unsubscribe enforcement (`NoUnsubscribe`).
    pub fn without_unsubscribe(provider: P) -> Self {
        Self::new(provider, NoUnsubscribe)
    }
}

impl<P: Provider, U: Unsubscribe> Mailer<P, U> {
    /// Build a mailer enforcing `unsubscribe` in front of `provider`.
    pub fn new(provider: P, unsubscribe: U) -> Self {
        let meter = opentelemetry::global::meter("utopia.mail");
        let sends = meter
            .u64_counter("messaging.send")
            .with_description("Total email send attempts by result, provider, origin, and template")
            .build();
        Self { provider, unsubscribe, sends }
    }

    pub fn provider(&self) -> &P {
        &self.provider
    }

    pub fn unsubscribe(&self) -> &U {
        &self.unsubscribe
    }

    /// Validate `email`, enforce the configured [`Unsubscribe`] policy, and send through the
    /// configured [`Provider`].
    pub async fn send(&self, email: &Email) -> Result<SendOutcome, SendError> {
        if let Err(err) = email.validate() {
            self.record(email, "skipped");
            return Err(SendError::Validation(err));
        }

        let headers = match self.unsubscribe.enforce(email) {
            Ok(headers) => headers,
            Err(err) => {
                self.record(email, "refused");
                return Err(SendError::Unsubscribe(err));
            }
        };

        let mut prepared = email.clone();
        prepared.headers = headers;
        if let Err(err) = prepared.validate_headers() {
            self.record(&prepared, "skipped");
            return Err(SendError::Validation(err));
        }

        match self.provider.send(&prepared).await {
            Ok(outcome) => {
                self.record(&prepared, "success");
                Ok(outcome)
            }
            Err(ProviderError::ProviderRejected(msg)) => {
                self.record(&prepared, "skipped");
                Err(SendError::ProviderRejected(msg))
            }
            Err(ProviderError::Delivery(err)) => {
                self.record(&prepared, "failure");
                Err(SendError::Delivery(err))
            }
        }
    }

    fn record(&self, email: &Email, result: &'static str) {
        let mut attrs = Vec::with_capacity(5);
        attrs.push(KeyValue::new("result", result));
        attrs.push(KeyValue::new("type", "email"));
        attrs.push(KeyValue::new("provider", self.provider.name()));
        if let Some(origin) = &email.origin {
            attrs.push(KeyValue::new("origin", origin.clone()));
        }
        if let Some(template) = &email.template {
            attrs.push(KeyValue::new("template", template.clone()));
        }
        self.sends.add(1, &attrs);
    }
}
