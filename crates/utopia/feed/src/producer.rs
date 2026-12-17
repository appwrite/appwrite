//! Feed producer, matching `Utopia\Feed\Producer`.

use serde_json::Value;

use crate::event::now_rfc3339;
use crate::{Appendable, CloudEvent, Error, Result};

/// Produces CloudEvents v1.0 entries into an [`Appendable`] store under a fixed `source` URI.
pub struct Producer<S> {
    store: S,
    source: String,
}

impl<S: Appendable> Producer<S> {
    /// Creates a producer writing to `store` as `source` (must be non-empty).
    pub fn new(store: S, source: impl Into<String>) -> Result<Self> {
        let source = source.into();
        if source.is_empty() {
            return Err(Error::Invalid("Feed producer requires a source".to_owned()));
        }
        Ok(Self { store, source })
    }

    /// The underlying feed name.
    pub fn name(&self) -> &str {
        self.store.name()
    }

    /// The producer's `source` URI.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Borrows the underlying store.
    pub fn store(&self) -> &S {
        &self.store
    }

    /// Produces a new event with `event_type`, JSON `data`, and an optional `subject`, returning
    /// the store-assigned event ID.
    pub async fn produce(&self, event_type: impl Into<String>, data: Value, subject: Option<&str>) -> Result<String> {
        let mut event = CloudEvent::new(event_type, self.source.clone(), data);
        if let Some(subject) = subject.filter(|s| !s.is_empty()) {
            event.subject = Some(subject.to_owned());
        }
        self.publish(&event).await
    }

    /// Publishes a prepared [`CloudEvent`].
    ///
    /// Replaces `source` with this producer's source, fills in `time` if absent/empty, and lets the
    /// store assign `id`.
    pub async fn publish(&self, event: &CloudEvent) -> Result<String> {
        if event.event_type.is_empty() {
            return Err(Error::Invalid("Feed event type is required".to_owned()));
        }
        let mut prepared = event.clone();
        prepared.source = self.source.clone();
        if prepared.time.as_deref().is_none_or(str::is_empty) {
            prepared.time = Some(now_rfc3339());
        }
        self.store.append(&prepared).await
    }
}
