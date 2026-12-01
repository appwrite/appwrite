//! In-memory mock provider for testing [`crate::Mailer`] and [`crate::Unsubscribe`] policies.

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

impl MockProvider {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script a one-shot error for the next [`Provider::send`] call.
    pub fn fail_next(&self, error: ProviderError) {
        *self.next_error.lock().unwrap() = Some(error);
    }

    /// Snapshot all emails that passed validation and unsubscribe enforcement.
    pub fn sent(&self) -> Vec<Email> {
        self.sent.lock().unwrap().clone()
    }

    pub fn len(&self) -> usize {
        self.sent.lock().unwrap().len()
    }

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
        if let Some(err) = self.next_error.lock().unwrap().take() {
            return Err(err);
        }
        self.sent.lock().unwrap().push(email.clone());
        Ok(SendOutcome::success_for(email))
    }
}
