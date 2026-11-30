//! Redis cursor store, wire-compatible with `Utopia\Feed\Cursor\Redis`.

use std::time::Duration;

use async_trait::async_trait;
use redis::Value as RedisValue;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};

use crate::{Cursor, Error, Result, key};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3);

/// Persists consumer positions as plain Redis strings under `feed:<feed>:cursor:<consumer>`,
/// falling back to reading legacy one-entry stream keys on `WRONGTYPE` just as
/// `Utopia\Feed\Cursor\Redis` does.
pub struct RedisCursor {
    connection: ConnectionManager,
}

impl RedisCursor {
    /// Connects to a Redis DSN (`redis://[user:pass@]host[:port][/db]`).
    pub async fn connect(dsn: &str) -> Result<Self> {
        let client =
            redis::Client::open(dsn).map_err(|error| Error::Invalid(format!("Invalid cursor Redis DSN: {error}")))?;
        let config = ConnectionManagerConfig::new()
            .set_connection_timeout(Some(DEFAULT_TIMEOUT))
            .set_response_timeout(Some(DEFAULT_TIMEOUT));
        let connection = client
            .get_connection_manager_with_config(config)
            .await
            .map_err(|error| Error::transport(format!("Failed to connect cursor Redis: {error}")))?;
        Ok(Self { connection })
    }

    /// Wraps an existing [`ConnectionManager`].
    pub fn from_connection(connection: ConnectionManager) -> Self {
        Self { connection }
    }

    async fn load_legacy_stream(&self, cursor_key: &str, consumer: &str) -> Result<Option<String>> {
        let mut conn = self.connection.clone();
        let raw: RedisValue = redis::cmd("XREVRANGE")
            .arg(cursor_key)
            .arg("+")
            .arg("-")
            .arg("COUNT")
            .arg(1)
            .query_async(&mut conn)
            .await
            .map_err(|error| Error::transport(format!("Failed to load the {consumer} cursor: {error}")))?;

        if let RedisValue::Array(items) = raw
            && let Some(RedisValue::Array(pair)) = items.into_iter().next()
            && let Some(id_val) = pair.into_iter().next()
        {
            let id = match id_val {
                RedisValue::BulkString(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                RedisValue::SimpleString(s) => s,
                _ => String::new(),
            };
            if !id.is_empty() {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }
}

#[async_trait]
impl Cursor for RedisCursor {
    async fn load(&self, feed: &str, consumer: &str) -> Result<Option<String>> {
        let cursor_key = key::cursor(feed, consumer);
        let mut conn = self.connection.clone();
        match redis::cmd("GET").arg(&cursor_key).query_async::<Option<String>>(&mut conn).await {
            Ok(Some(value)) if !value.is_empty() => Ok(Some(value)),
            Ok(_) => Ok(None),
            Err(error) if error.to_string().contains("WRONGTYPE") => {
                self.load_legacy_stream(&cursor_key, consumer).await
            }
            Err(error) => Err(Error::transport(format!("Failed to load the {consumer} cursor: {error}"))),
        }
    }

    async fn save(&self, feed: &str, consumer: &str, event_id: &str) -> Result<()> {
        let cursor_key = key::cursor(feed, consumer);
        let mut conn = self.connection.clone();
        let _: () = redis::cmd("SET")
            .arg(&cursor_key)
            .arg(event_id)
            .query_async(&mut conn)
            .await
            .map_err(|error| Error::transport(format!("Failed to save the {consumer} cursor: {error}")))?;
        Ok(())
    }

    async fn reset(&self, feed: &str, consumer: &str) -> Result<()> {
        let cursor_key = key::cursor(feed, consumer);
        let mut conn = self.connection.clone();
        let _: i64 = redis::cmd("DEL")
            .arg(&cursor_key)
            .query_async(&mut conn)
            .await
            .map_err(|error| Error::transport(format!("Failed to reset the {consumer} cursor: {error}")))?;
        Ok(())
    }
}
