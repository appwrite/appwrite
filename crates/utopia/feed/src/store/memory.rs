//! In-memory ring-bounded feed store, matching `Utopia\Feed\Store\Memory`.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;

use crate::store::{
    Appendable, DEFAULT_MAX_SIZE, DEFAULT_POLL_INTERVAL, Readable, poll_loop, resolve_last_event_id,
    validate_store_params,
};
use crate::{CloudEvent, Result, id};

struct State {
    events: Vec<CloudEvent>,
    timestamp: u64,
    sequence: u64,
    has_events: bool,
}

/// In-memory bounded feed store suitable for tests and local single-process feeds.
pub struct MemoryStore {
    name: String,
    max_size: usize,
    poll_interval: Duration,
    state: Mutex<State>,
}

impl MemoryStore {
    /// Creates an in-memory store with default retention (`100_000`) and poll interval (`500ms`).
    pub fn new(name: impl Into<String>) -> Result<Self> {
        Self::with_options(name, DEFAULT_MAX_SIZE, DEFAULT_POLL_INTERVAL)
    }

    /// Creates an in-memory store with explicit retention limit and long-poll interval.
    pub fn with_options(name: impl Into<String>, max_size: usize, poll_interval: Duration) -> Result<Self> {
        let name = name.into();
        validate_store_params(&name, max_size, poll_interval)?;
        Ok(Self {
            name,
            max_size,
            poll_interval,
            state: Mutex::new(State { events: Vec::new(), timestamp: 0, sequence: 0, has_events: false }),
        })
    }
}

#[async_trait]
impl Readable for MemoryStore {
    fn name(&self) -> &str {
        &self.name
    }

    async fn read(&self, last_event_id: Option<&str>, limit: usize) -> Result<Vec<CloudEvent>> {
        let resolved = resolve_last_event_id(self, last_event_id).await?;
        let after = match resolved.as_deref() {
            None => None,
            Some(value) => Some(id::decode(value)?),
        };
        if limit == 0 {
            return Ok(Vec::new());
        }

        let guard = self.state.lock().expect("memory store lock");
        let mut out = Vec::new();
        for event in &guard.events {
            if let Some(after) = after
                && id::decode(&event.id)? <= after
            {
                continue;
            }
            out.push(event.clone());
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    async fn poll(&self, last_event_id: Option<&str>, limit: usize, timeout: Duration) -> Result<Vec<CloudEvent>> {
        poll_loop(self, last_event_id, limit, timeout, self.poll_interval).await
    }

    async fn tip(&self) -> Result<Option<String>> {
        let guard = self.state.lock().expect("memory store lock");
        Ok(guard.events.last().map(|event| event.id.clone()))
    }
}

#[async_trait]
impl Appendable for MemoryStore {
    async fn append(&self, event: &CloudEvent) -> Result<String> {
        let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;

        let encoded = event.encode_fields()?;
        let fields: BTreeMap<String, String> = encoded.into_iter().map(|(k, v)| (k.to_owned(), v)).collect();

        let mut guard = self.state.lock().expect("memory store lock");
        if !guard.has_events || now_ms > guard.timestamp {
            guard.timestamp = now_ms;
            guard.sequence = 0;
            guard.has_events = true;
        } else {
            guard.sequence += 1;
        }
        let assigned_id = id::encode(guard.timestamp, guard.sequence);
        let stored = CloudEvent::decode_fields(assigned_id.clone(), &fields)?;
        guard.events.push(stored);
        if guard.events.len() > self.max_size {
            let drop_count = guard.events.len() - self.max_size;
            guard.events.drain(0..drop_count);
        }
        Ok(assigned_id)
    }
}
