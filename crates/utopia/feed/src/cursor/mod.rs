//! Consumer cursor storage traits and built-in adapters (`MemoryCursor`, `NoneCursor`,
//! `RedisCursor`), matching `Utopia\Feed\Cursor\*`.

mod memory;
mod none;
#[cfg(feature = "redis")]
mod redis;

use std::sync::Arc;

use async_trait::async_trait;

use crate::Result;

pub use memory::MemoryCursor;
pub use none::NoneCursor;
#[cfg(feature = "redis")]
pub use redis::RedisCursor;

/// Stores a consumer's last-processed event ID on a feed (`Utopia\Feed\Cursor`).
#[async_trait]
pub trait Cursor: Send + Sync {
    /// Loads the stored position for `(feed, consumer)`, or `None` when none has been saved yet.
    async fn load(&self, feed: &str, consumer: &str) -> Result<Option<String>>;

    /// Unconditionally saves `event_id` as the position for `(feed, consumer)`.
    async fn save(&self, feed: &str, consumer: &str, event_id: &str) -> Result<()>;

    /// Conditionally saves `event_id` only if the current stored position equals `expected`,
    /// returning `true` if updated and `false` if another caller moved the cursor meanwhile.
    async fn advance(&self, feed: &str, consumer: &str, event_id: &str, expected: Option<&str>) -> Result<bool> {
        let current = self.load(feed, consumer).await?;
        if current.as_deref() != expected {
            return Ok(false);
        }
        self.save(feed, consumer, event_id).await?;
        Ok(true)
    }

    /// Clears the stored position for `(feed, consumer)`.
    async fn reset(&self, feed: &str, consumer: &str) -> Result<()>;
}

#[async_trait]
impl<T: Cursor + ?Sized> Cursor for Arc<T> {
    async fn load(&self, feed: &str, consumer: &str) -> Result<Option<String>> {
        (**self).load(feed, consumer).await
    }

    async fn save(&self, feed: &str, consumer: &str, event_id: &str) -> Result<()> {
        (**self).save(feed, consumer, event_id).await
    }

    async fn advance(&self, feed: &str, consumer: &str, event_id: &str, expected: Option<&str>) -> Result<bool> {
        (**self).advance(feed, consumer, event_id, expected).await
    }

    async fn reset(&self, feed: &str, consumer: &str) -> Result<()> {
        (**self).reset(feed, consumer).await
    }
}
