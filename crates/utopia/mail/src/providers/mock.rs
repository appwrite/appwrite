//! In-memory mock provider for testing [`crate::Mailer`] and [`crate::Unsubscribe`] policies.

use std::fmt;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::message::Email;
use crate::provider::{Provider, ProviderError, SendOutcome};

/// In-memory [`Provider`] that records every [`Email`] delivered after unsubscribe enforcement.
#[derive(Default)]
pub struct MockProvider {
    sent: Mutex<Vec<Email>>,
    next_error: Mutex<Option<ProviderError>>,
}

impl fmt::Debug for MockProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MockProvider").field("sent_count", &self.len()).finish()
    }
}

impl MockProvider {
    /// Create an empty [`MockProvider`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Script a one-shot error for the next [`Provider::send`] call.
    pub fn fail_next(&self, error: ProviderError) {
        *self.next_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(error);
    }

    /// Snapshot all emails that passed validation and unsubscribe enforcement.
    pub fn sent(&self) -> Vec<Email> {
        self.sent.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Number of recorded emails.
    pub fn len(&self) -> usize {
        self.sent.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Whether no emails have been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[async_trait]
impl Provider for MockProvider {
    fn name(&self) -> &'static str {
        "mock"
    }

    async fn send(&self, email: &Email) -> Result<SendOutcome, ProviderError> {
        if let Some(err) = self.next_error.lock().unwrap_or_else(|e| e.into_inner()).take() {
            return Err(err);
        }
        self.sent.lock().unwrap_or_else(|e| e.into_inner()).push(email.clone());
        Ok(SendOutcome::success_for(email))
    }
}
