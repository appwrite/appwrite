//! Redis Streams feed store, wire-compatible with `Utopia\Feed\Store\Redis`.

use std::collections::BTreeMap;
use std::time::Duration;

use async_trait::async_trait;
use redis::Value as RedisValue;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use tokio::sync::Mutex;

use crate::store::{
    Appendable, DEFAULT_MAX_SIZE, DEFAULT_POLL_INTERVAL, Readable, poll_loop, resolve_last_event_id,
    validate_store_params,
};
use crate::{CloudEvent, Error, Result, id, key};

/// Default Redis connection and command timeout.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3);

/// A Redis Streams feed store writing `XADD feed:<name> MAXLEN ~ <max_size> * ...` and reading via
/// `XRANGE` / `XREVRANGE`, sharing the exact stream layout with `Utopia\Feed\Store\Redis`.
pub struct RedisStore {
    name: String,
    stream_key: String,
    max_size: usize,
    poll_interval: Duration,
    timeout: Duration,
    client: redis::Client,
    connection: Mutex<Option<ConnectionManager>>,
}

impl RedisStore {
    /// Connects eagerly to `dsn` (`redis://[user:pass@]host[:port][/db]`) for feed `name`.
    pub async fn connect(dsn: &str, name: impl Into<String>) -> Result<Self> {
        let store = Self::from_dsn(dsn, name, DEFAULT_MAX_SIZE, DEFAULT_POLL_INTERVAL)?;
        let manager = store.open_manager().await?;
        *store.connection.lock().await = Some(manager);
        Ok(store)
    }

    /// Parses `dsn` and tries to connect, keeping the store usable even if Redis is temporarily
    /// unreachable at startup (reconnecting lazily on the next call).
    pub async fn connect_lazy(dsn: &str, name: impl Into<String>) -> Result<Self> {
        let store = Self::from_dsn(dsn, name, DEFAULT_MAX_SIZE, DEFAULT_POLL_INTERVAL)?;
        if let Ok(manager) = store.open_manager().await {
            *store.connection.lock().await = Some(manager);
        }
        Ok(store)
    }

    /// Constructs a [`RedisStore`] from a DSN without opening a connection yet.
    pub fn from_dsn(dsn: &str, name: impl Into<String>, max_size: usize, poll_interval: Duration) -> Result<Self> {
        let name = name.into();
        validate_store_params(&name, max_size, poll_interval)?;
        let client =
            redis::Client::open(dsn).map_err(|error| Error::Invalid(format!("Invalid feed Redis DSN: {error}")))?;
        let stream_key = key::feed(&name);
        Ok(Self {
            name,
            stream_key,
            max_size,
            poll_interval,
            timeout: DEFAULT_TIMEOUT,
            client,
            connection: Mutex::new(None),
        })
    }

    /// Overrides the per-command and connection timeout (default: 3s).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Overrides approximate stream retention (`MAXLEN ~ <max_size>`).
    pub fn with_max_size(mut self, max_size: usize) -> Result<Self> {
        validate_store_params(&self.name, max_size, self.poll_interval)?;
        self.max_size = max_size;
        Ok(self)
    }

    /// Overrides the sleep interval between long-poll reads.
    pub fn with_poll_interval(mut self, poll_interval: Duration) -> Result<Self> {
        validate_store_params(&self.name, self.max_size, poll_interval)?;
        self.poll_interval = poll_interval;
        Ok(self)
    }

    async fn open_manager(&self) -> Result<ConnectionManager> {
        let config = ConnectionManagerConfig::new()
            .set_connection_timeout(Some(self.timeout))
            .set_response_timeout(Some(self.timeout));
        self.client
            .get_connection_manager_with_config(config)
            .await
            .map_err(|error| Error::transport(format!("Failed to connect to the {} feed: {error}", self.name)))
    }

    async fn connection(&self) -> Result<ConnectionManager> {
        let mut guard = self.connection.lock().await;
        if let Some(existing) = guard.as_ref() {
            return Ok(existing.clone());
        }
        let fresh = self.open_manager().await?;
        *guard = Some(fresh.clone());
        Ok(fresh)
    }
}

#[async_trait]
impl Readable for RedisStore {
    fn name(&self) -> &str {
        &self.name
    }

    async fn read(&self, last_event_id: Option<&str>, limit: usize) -> Result<Vec<CloudEvent>> {
        let resolved = resolve_last_event_id(self, last_event_id).await?;
        let start = match resolved.as_deref() {
            None => "-".to_owned(),
            Some(value) => id::after(value)?,
        };
        if limit == 0 {
            return Ok(Vec::new());
        }

        let mut conn = self.connection().await?;
        let raw: RedisValue = redis::cmd("XRANGE")
            .arg(&self.stream_key)
            .arg(&start)
            .arg("+")
            .arg("COUNT")
            .arg(limit)
            .query_async(&mut conn)
            .await
            .map_err(|error| Error::transport(format!("Failed to read the {} feed: {error}", self.name)))?;

        decode_stream_entries(raw)
    }

    async fn poll(&self, last_event_id: Option<&str>, limit: usize, timeout: Duration) -> Result<Vec<CloudEvent>> {
        poll_loop(self, last_event_id, limit, timeout, self.poll_interval).await
    }

    async fn tip(&self) -> Result<Option<String>> {
        let mut conn = self.connection().await?;
        let raw: RedisValue = redis::cmd("XREVRANGE")
            .arg(&self.stream_key)
            .arg("+")
            .arg("-")
            .arg("COUNT")
            .arg(1)
            .query_async(&mut conn)
            .await
            .map_err(|error| Error::transport(format!("Failed to read the {} feed: {error}", self.name)))?;

        let entries = parse_raw_entries(raw);
        Ok(entries.into_iter().next().map(|(id, _)| id))
    }
}

#[async_trait]
impl Appendable for RedisStore {
    async fn append(&self, event: &CloudEvent) -> Result<String> {
        let fields = event.encode_fields()?;
        let mut conn = self.connection().await?;

        let mut cmd = redis::cmd("XADD");
        cmd.arg(&self.stream_key).arg("MAXLEN").arg("~").arg(self.max_size).arg("*");
        for (k, v) in &fields {
            cmd.arg(*k).arg(v);
        }

        let id: String = cmd
            .query_async(&mut conn)
            .await
            .map_err(|error| Error::transport(format!("Failed to append to the {} feed: {error}", self.name)))?;

        if id.is_empty() {
            return Err(Error::transport(format!("Failed to append to the {} feed", self.name)));
        }

        Ok(id)
    }
}

fn decode_stream_entries(raw: RedisValue) -> Result<Vec<CloudEvent>> {
    let mut events = Vec::new();
    for (entry_id, fields) in parse_raw_entries(raw) {
        events.push(CloudEvent::decode_fields(entry_id, &fields)?);
    }
    Ok(events)
}

fn parse_raw_entries(raw: RedisValue) -> Vec<(String, BTreeMap<String, String>)> {
    let RedisValue::Array(items) = raw else {
        return Vec::new();
    };
    let mut entries = Vec::with_capacity(items.len());
    for item in items {
        let RedisValue::Array(mut pair) = item else {
            continue;
        };
        if pair.len() != 2 {
            continue;
        }
        let fields_val = pair.pop().unwrap();
        let id_val = pair.pop().unwrap();
        let Some(entry_id) = redis_value_to_string(id_val) else {
            continue;
        };
        let mut fields = BTreeMap::new();
        match fields_val {
            RedisValue::Array(flat) => {
                let mut iter = flat.into_iter();
                while let (Some(k), Some(v)) = (iter.next(), iter.next()) {
                    if let (Some(k), Some(v)) = (redis_value_to_string(k), redis_value_to_string(v)) {
                        fields.insert(k, v);
                    }
                }
            }
            RedisValue::Map(pairs) => {
                for (k, v) in pairs {
                    if let (Some(k), Some(v)) = (redis_value_to_string(k), redis_value_to_string(v)) {
                        fields.insert(k, v);
                    }
                }
            }
            _ => continue,
        }
        entries.push((entry_id, fields));
    }
    entries
}

fn redis_value_to_string(value: RedisValue) -> Option<String> {
    match value {
        RedisValue::BulkString(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        RedisValue::SimpleString(text) => Some(text),
        RedisValue::Int(n) => Some(n.to_string()),
        RedisValue::VerbatimString { text, .. } => Some(text),
        _ => None,
    }
}
