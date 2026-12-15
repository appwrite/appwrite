//! In-memory cursor store, matching `Utopia\Feed\Cursor\Memory`.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::{Cursor, Result, key};

/// In-memory cursor store suitable for tests and single-process consumers.
#[derive(Default)]
pub struct MemoryCursor {
    positions: Mutex<HashMap<String, String>>,
}

impl MemoryCursor {
    /// Creates an empty in-memory cursor store.
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl Cursor for MemoryCursor {
    async fn load(&self, feed: &str, consumer: &str) -> Result<Option<String>> {
        let guard = self.positions.lock().expect("memory cursor lock");
        Ok(guard.get(&key::cursor(feed, consumer)).cloned())
    }

    async fn save(&self, feed: &str, consumer: &str, event_id: &str) -> Result<()> {
        let mut guard = self.positions.lock().expect("memory cursor lock");
        guard.insert(key::cursor(feed, consumer), event_id.to_owned());
        Ok(())
    }

    async fn advance(&self, feed: &str, consumer: &str, event_id: &str, expected: Option<&str>) -> Result<bool> {
        let mut guard = self.positions.lock().expect("memory cursor lock");
        let k = key::cursor(feed, consumer);
        if guard.get(&k).map(String::as_str) != expected {
            return Ok(false);
        }
        guard.insert(k, event_id.to_owned());
        Ok(true)
    }

    async fn reset(&self, feed: &str, consumer: &str) -> Result<()> {
        let mut guard = self.positions.lock().expect("memory cursor lock");
        guard.remove(&key::cursor(feed, consumer));
        Ok(())
    }
}
