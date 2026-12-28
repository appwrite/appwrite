//! No-op cursor store, matching `Utopia\Feed\Cursor\None`.

use async_trait::async_trait;

use crate::{Cursor, Result};

/// A cursor store that never persists positions (every fresh consumer starts from its origin).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoneCursor;

#[async_trait]
impl Cursor for NoneCursor {
    async fn load(&self, _feed: &str, _consumer: &str) -> Result<Option<String>> {
        Ok(None)
    }

    async fn save(&self, _feed: &str, _consumer: &str, _event_id: &str) -> Result<()> {
        Ok(())
    }

    async fn advance(&self, _feed: &str, _consumer: &str, _event_id: &str, _expected: Option<&str>) -> Result<bool> {
        Ok(true)
    }

    async fn reset(&self, _feed: &str, _consumer: &str) -> Result<()> {
        Ok(())
    }
}
