//! Feed consumer with durable cursor tracking, matching `Utopia\Feed\Consumer`.

use std::future::Future;
use std::time::Duration;

use crate::{CloudEvent, Cursor, Error, MAX_BATCH, MAX_TIMEOUT_MS, Readable, Result, TIP, id};

/// Default batch size for [`Consumer`] (`Utopia\Feed\Consumer::BATCH`).
pub const DEFAULT_BATCH: usize = 100;

/// Where a consumer with no stored cursor begins reading.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// Begin at the oldest retained event (`Consumer::START_OLDEST`).
    #[default]
    Oldest,
    /// Begin at the current tip of the feed (`Consumer::START_TIP`).
    Tip,
}

/// Consumes events from any [`Readable`] feed, advancing a [`Cursor`] after events are processed.
pub struct Consumer<F, C> {
    feed: F,
    cursor: C,
    name: String,
    batch: usize,
    timeout: Duration,
    start: Start,
    position: Option<String>,
    restored: bool,
    moved: u64,
}

impl<F: Readable, C: Cursor> Consumer<F, C> {
    /// Creates a consumer with default batch size (`100`), zero poll timeout, and [`Start::Oldest`].
    pub fn new(feed: F, cursor: C, name: impl Into<String>) -> Result<Self> {
        let name = name.into();
        if name.is_empty() {
            return Err(Error::Invalid("Feed consumer requires a name".to_owned()));
        }
        Ok(Self {
            feed,
            cursor,
            name,
            batch: DEFAULT_BATCH,
            timeout: Duration::ZERO,
            start: Start::Oldest,
            position: None,
            restored: false,
            moved: 0,
        })
    }

    /// Sets the maximum number of events fetched per poll (clamped to `1..=MAX_BATCH`).
    pub fn with_batch(mut self, batch: usize) -> Self {
        self.batch = batch;
        self
    }

    /// Sets the long-poll timeout (clamped to `0..=MAX_TIMEOUT_MS`).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets where a consumer with no stored cursor begins reading.
    pub fn with_start(mut self, start: Start) -> Self {
        self.start = start;
        self
    }

    /// This consumer's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the consumer's current position, restoring it lazily from the cursor store once.
    pub async fn position(&mut self) -> Result<Option<&str>> {
        if !self.restored {
            self.position = self.cursor.load(self.feed.name(), &self.name).await?;
            self.restored = true;
        }
        Ok(self.position.as_deref())
    }

    /// Moves the consumer's cursor to `event_id` manually.
    pub async fn seek(&mut self, event_id: impl Into<String>) -> Result<()> {
        let event_id = event_id.into();
        let usable =
            if self.feed.uses_local_ids() { id::is_valid(&event_id) } else { !event_id.is_empty() && event_id != TIP };
        if !usable {
            return Err(Error::Invalid(format!("Invalid feed event id: {event_id}")));
        }
        self.cursor.save(self.feed.name(), &self.name, &event_id).await?;
        self.position = Some(event_id);
        self.restored = true;
        self.moved += 1;
        Ok(())
    }

    /// Clears the consumer's stored position so the next poll starts from [`Start`].
    pub async fn reset(&mut self) -> Result<()> {
        self.cursor.reset(self.feed.name(), &self.name).await?;
        self.position = None;
        self.restored = true;
        self.moved += 1;
        Ok(())
    }

    /// Polls one batch and delivers events one at a time to `handler`.
    ///
    /// Returning `Ok(true)` marks the event processed and advances past it; returning `Ok(false)`
    /// stops the run calmly before that event so it will be re-delivered next run; returning `Err`
    /// advances past any earlier completed events and returns that error.
    pub async fn consume<H, Fut, E>(&mut self, mut handler: H) -> std::result::Result<usize, E>
    where
        H: FnMut(CloudEvent) -> Fut,
        Fut: Future<Output = std::result::Result<bool, E>>,
        E: From<Error>,
    {
        let moved = self.moved;
        let events = self.poll_feed().await?;

        let mut handled = 0usize;
        let mut processed: Option<String> = None;
        let mut failure: Option<E> = None;

        for event in events {
            let id = event.id.clone();
            match handler(event).await {
                Ok(true) => {
                    processed = Some(id);
                    handled += 1;
                }
                Ok(false) => break,
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
        }

        self.advance(processed.as_deref(), moved).await?;
        if let Some(error) = failure {
            return Err(error);
        }
        Ok(handled)
    }

    /// Polls one batch and hands the whole non-empty slice to `handler`.
    ///
    /// Returns `0` without calling `handler` when caught up. Advances past the chunk only when
    /// `handler` returns `Ok(true)`.
    pub async fn consume_chunk<H, Fut, E>(&mut self, handler: H) -> std::result::Result<usize, E>
    where
        H: FnOnce(Vec<CloudEvent>) -> Fut,
        Fut: Future<Output = std::result::Result<bool, E>>,
        E: From<Error>,
    {
        let moved = self.moved;
        let events = self.poll_feed().await?;
        if events.is_empty() {
            return Ok(0);
        }
        let count = events.len();
        let last_id = events.last().map(|event| event.id.clone());

        if !handler(events).await? {
            return Ok(0);
        }

        self.advance(last_id.as_deref(), moved).await?;
        Ok(count)
    }

    async fn poll_feed(&mut self) -> Result<Vec<CloudEvent>> {
        let start_from = match self.position().await? {
            Some(pos) => Some(pos.to_owned()),
            None => match self.start {
                Start::Oldest => None,
                Start::Tip => Some(TIP.to_owned()),
            },
        };
        let limit = self.batch.clamp(1, MAX_BATCH);
        let timeout = self.timeout.min(Duration::from_millis(MAX_TIMEOUT_MS));
        self.feed.poll(start_from.as_deref(), limit, timeout).await
    }

    async fn advance(&mut self, processed: Option<&str>, moved: u64) -> Result<()> {
        let Some(processed) = processed else {
            return Ok(());
        };
        if self.moved != moved {
            return Ok(());
        }

        // Update local state only after the durable cursor responds: a transport failure leaves
        // `self.position` at its previous value so retrying does not skip the event.
        if self.cursor.advance(self.feed.name(), &self.name, processed, self.position.as_deref()).await? {
            self.position = Some(processed.to_owned());
        } else {
            self.position = None;
            self.restored = false;
        }
        Ok(())
    }
}
