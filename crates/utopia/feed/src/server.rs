//! HTTP feed server facade, matching `Utopia\Feed\Server`.

use std::time::Duration;

use crate::{Batch, Error, MAX_BATCH, MAX_TIMEOUT_MS, Readable, Result, TIP, id};

/// Serves a [`Readable`] feed over `http-feeds.org` query semantics (`lastEventId`, `limit`,
/// `timeout`).
pub struct Server<S> {
    store: S,
}

impl<S: Readable> Server<S> {
    /// Wraps a readable store.
    pub fn new(store: S) -> Self {
        Self { store }
    }

    /// The served feed's name.
    pub fn name(&self) -> &str {
        self.store.name()
    }

    /// Returns the newest event ID currently on the feed, or `None` when empty.
    pub async fn tip(&self) -> Result<Option<String>> {
        self.store.tip().await
    }

    /// Reads up to `limit` (clamped to `1..=MAX_BATCH`) events strictly after `last_event_id`.
    pub async fn read(&self, last_event_id: Option<&str>, limit: usize) -> Result<Batch> {
        let limit = limit.clamp(1, MAX_BATCH);
        let events = self.store.read(last_event_id, limit).await?;
        Ok(Batch::new(events, limit))
    }

    /// Long-polls up to `timeout` (clamped to `0..=MAX_TIMEOUT_MS`) for up to `limit` events.
    pub async fn poll(&self, last_event_id: Option<&str>, limit: usize, timeout: Duration) -> Result<Batch> {
        let limit = limit.clamp(1, MAX_BATCH);
        let max_timeout = Duration::from_millis(MAX_TIMEOUT_MS);
        let timeout = timeout.min(max_timeout);
        let events = self.store.poll(last_event_id, limit, timeout).await?;
        Ok(Batch::new(events, limit))
    }

    /// Validates raw `http-feeds.org` query parameters (`lastEventId`, `limit`, `timeout` in ms)
    /// and delegates to [`Server::poll`].
    pub async fn serve(
        &self,
        last_event_id: Option<&str>,
        limit: Option<usize>,
        timeout_ms: Option<u64>,
    ) -> Result<Batch> {
        let cursor = match last_event_id {
            None | Some("") => None,
            Some(TIP) => Some(TIP),
            Some(value) if id::is_valid(value) => Some(value),
            Some(value) => {
                return Err(Error::Invalid(format!("Invalid lastEventId: {value}")));
            }
        };

        self.poll(cursor, limit.unwrap_or(MAX_BATCH), Duration::from_millis(timeout_ms.unwrap_or(0))).await
    }
}
