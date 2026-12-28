//! Feed storage traits (`Readable`, `Appendable`) and built-in stores (`MemoryStore`, `NoneStore`,
//! and `RedisStore`).

mod memory;
mod none;
#[cfg(feature = "redis")]
mod redis;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio::time::Instant;

use crate::{CloudEvent, Error, Result, TIP};

pub use memory::MemoryStore;
pub use none::NoneStore;
#[cfg(feature = "redis")]
pub use redis::RedisStore;

/// Default maximum retained events per store (`Utopia\Feed\Store::MAX_SIZE`).
pub const DEFAULT_MAX_SIZE: usize = 100_000;
/// Default sleep interval between long-poll reads (`Utopia\Feed\Store::POLL_INTERVAL`).
pub const DEFAULT_POLL_INTERVAL: Duration = Duration::from_millis(500);

/// A readable event feed (`Utopia\Feed\Readable`).
#[async_trait]
pub trait Readable: Send + Sync {
    /// The feed's name (e.g. `"edge"`).
    fn name(&self) -> &str;

    /// Reads up to `limit` events strictly after `last_event_id` (`None` starts at the oldest
    /// retained event; `Some("$")` resolves to the current tip).
    async fn read(&self, last_event_id: Option<&str>, limit: usize) -> Result<Vec<CloudEvent>>;

    /// Long-polls up to `timeout` for events after `last_event_id`.
    async fn poll(&self, last_event_id: Option<&str>, limit: usize, timeout: Duration) -> Result<Vec<CloudEvent>>;

    /// Returns the newest event ID currently in the feed, or `None` when empty.
    async fn tip(&self) -> Result<Option<String>>;

    /// Whether this feed uses local `{ms}-{seq}` IDs (`Store`) rather than opaque remote IDs.
    fn uses_local_ids(&self) -> bool {
        true
    }
}

/// A local store that accepts appended events (`Utopia\Feed\Appendable`).
#[async_trait]
pub trait Appendable: Readable {
    /// Appends `event` and returns the store-assigned event ID.
    async fn append(&self, event: &CloudEvent) -> Result<String>;
}

#[async_trait]
impl<T: Readable + ?Sized> Readable for &T {
    fn name(&self) -> &str {
        (**self).name()
    }

    async fn read(&self, last_event_id: Option<&str>, limit: usize) -> Result<Vec<CloudEvent>> {
        (**self).read(last_event_id, limit).await
    }

    async fn poll(&self, last_event_id: Option<&str>, limit: usize, timeout: Duration) -> Result<Vec<CloudEvent>> {
        (**self).poll(last_event_id, limit, timeout).await
    }

    async fn tip(&self) -> Result<Option<String>> {
        (**self).tip().await
    }

    fn uses_local_ids(&self) -> bool {
        (**self).uses_local_ids()
    }
}

#[async_trait]
impl<T: Appendable + ?Sized> Appendable for &T {
    async fn append(&self, event: &CloudEvent) -> Result<String> {
        (**self).append(event).await
    }
}

#[async_trait]
impl<T: Readable + ?Sized> Readable for Arc<T> {
    fn name(&self) -> &str {
        (**self).name()
    }

    async fn read(&self, last_event_id: Option<&str>, limit: usize) -> Result<Vec<CloudEvent>> {
        (**self).read(last_event_id, limit).await
    }

    async fn poll(&self, last_event_id: Option<&str>, limit: usize, timeout: Duration) -> Result<Vec<CloudEvent>> {
        (**self).poll(last_event_id, limit, timeout).await
    }

    async fn tip(&self) -> Result<Option<String>> {
        (**self).tip().await
    }

    fn uses_local_ids(&self) -> bool {
        (**self).uses_local_ids()
    }
}

#[async_trait]
impl<T: Appendable + ?Sized> Appendable for Arc<T> {
    async fn append(&self, event: &CloudEvent) -> Result<String> {
        (**self).append(event).await
    }
}

pub(crate) fn validate_store_params(name: &str, max_size: usize, poll_interval: Duration) -> Result<()> {
    if name.is_empty() {
        return Err(Error::Invalid("Feed name is required".to_owned()));
    }
    if max_size < 1 {
        return Err(Error::Invalid("Feed retention must be at least 1 event".to_owned()));
    }
    if poll_interval.is_zero() {
        return Err(Error::Invalid("Feed poll interval must be at least 1 millisecond".to_owned()));
    }
    Ok(())
}

pub(crate) async fn resolve_last_event_id<S: Readable + ?Sized>(
    store: &S,
    last_event_id: Option<&str>,
) -> Result<Option<String>> {
    match last_event_id {
        Some(TIP) => store.tip().await,
        other => Ok(other.map(str::to_owned)),
    }
}

pub(crate) async fn poll_loop<S: Readable + ?Sized>(
    store: &S,
    last_event_id: Option<&str>,
    limit: usize,
    timeout: Duration,
    poll_interval: Duration,
) -> Result<Vec<CloudEvent>> {
    let resolved = resolve_last_event_id(store, last_event_id).await?;
    let deadline = Instant::now() + timeout;

    loop {
        let events = store.read(resolved.as_deref(), limit).await?;
        let now = Instant::now();
        if !events.is_empty() || now >= deadline {
            return Ok(events);
        }
        let remaining = deadline.saturating_duration_since(now);
        tokio::time::sleep(poll_interval.min(remaining)).await;
    }
}
