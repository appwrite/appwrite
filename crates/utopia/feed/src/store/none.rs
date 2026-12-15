//! No-op feed store, matching `Utopia\Feed\Store\None`.

use std::time::Duration;

use async_trait::async_trait;

use crate::store::{Appendable, DEFAULT_MAX_SIZE, DEFAULT_POLL_INTERVAL, Readable, validate_store_params};
use crate::{CloudEvent, Error, Result};

/// A store that discards nothing and holds no events, used when feeds are disabled.
pub struct NoneStore {
    name: String,
}

impl NoneStore {
    /// Creates a no-op store with the given feed name.
    pub fn new(name: impl Into<String>) -> Result<Self> {
        let name = name.into();
        validate_store_params(&name, DEFAULT_MAX_SIZE, DEFAULT_POLL_INTERVAL)?;
        Ok(Self { name })
    }
}

#[async_trait]
impl Readable for NoneStore {
    fn name(&self) -> &str {
        &self.name
    }

    async fn read(&self, _last_event_id: Option<&str>, _limit: usize) -> Result<Vec<CloudEvent>> {
        Ok(Vec::new())
    }

    async fn poll(&self, _last_event_id: Option<&str>, _limit: usize, _timeout: Duration) -> Result<Vec<CloudEvent>> {
        Ok(Vec::new())
    }

    async fn tip(&self) -> Result<Option<String>> {
        Ok(None)
    }
}

#[async_trait]
impl Appendable for NoneStore {
    async fn append(&self, _event: &CloudEvent) -> Result<String> {
        Err(Error::Unsupported(format!("The {} feed store does not support appending", self.name)))
    }
}
