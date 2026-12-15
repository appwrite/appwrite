//! In-memory mock transport for testing [`crate::Mailer`] and [`crate::Unsubscribe`] policies.

use std::fmt;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::mail::Mail;
use crate::mailer::{SendOutcome, Transport, TransportError};

/// In-memory [`Transport`] that records every [`Mail`] delivered after unsubscribe enforcement.
#[derive(Default)]
pub struct MockTransport {
    sent: Mutex<Vec<Mail>>,
    next_error: Mutex<Option<TransportError>>,
}

impl fmt::Debug for MockTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MockTransport").field("sent_count", &self.len()).finish()
    }
}

impl MockTransport {
    /// Create an empty [`MockTransport`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Script a one-shot error for the next [`Transport::send`] call.
    pub fn fail_next(&self, error: TransportError) {
        *self.next_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(error);
    }

    /// Snapshot all mails that passed validation and unsubscribe enforcement.
    pub fn sent(&self) -> Vec<Mail> {
        self.sent.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Number of recorded mails.
    pub fn len(&self) -> usize {
        self.sent.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Whether no mails have been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[async_trait]
impl Transport for MockTransport {
    fn name(&self) -> &'static str {
        "mock"
    }

    async fn send(&self, mail: &Mail) -> Result<SendOutcome, TransportError> {
        if let Some(err) = self.next_error.lock().unwrap_or_else(|e| e.into_inner()).take() {
            return Err(err);
        }
        self.sent.lock().unwrap_or_else(|e| e.into_inner()).push(mail.clone());
        Ok(SendOutcome::success_for(mail))
    }
}
