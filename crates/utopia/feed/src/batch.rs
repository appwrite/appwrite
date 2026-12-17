//! Feed read batches and HTTP cache-control headers, matching `Utopia\Feed\Batch`.

use serde_json::Value;

use crate::CloudEvent;

const CACHE_IMMUTABLE: &str = "max-age=31536000";
const CACHE_NONE: &str = "no-store";

/// One read of a feed, pairing its events with the effective limit that produced them.
#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    events: Vec<CloudEvent>,
    limit: usize,
}

impl Batch {
    /// Creates a batch from `events` and the clamped `limit` used to read them.
    pub fn new(events: Vec<CloudEvent>, limit: usize) -> Self {
        Self { events, limit }
    }

    /// Events in this batch, oldest first.
    pub fn events(&self) -> &[CloudEvent] {
        &self.events
    }

    /// Consumes the batch and returns its events.
    pub fn into_events(self) -> Vec<CloudEvent> {
        self.events
    }

    /// Number of events in the batch.
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Returns `true` when the batch contains no events.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// The ID of the newest event in this batch, or `None` when empty.
    pub fn last_id(&self) -> Option<&str> {
        self.events.last().map(|event| event.id.as_str())
    }

    /// Returns the `Cache-Control` header value for an HTTP response carrying this batch.
    ///
    /// A full batch (`len >= limit && len > 0`) is immutable history and may be cached for a year;
    /// anything short (including an empty caught-up batch) is the live end of the feed (`no-store`).
    pub fn cache_control(&self, public: bool) -> String {
        let count = self.events.len();
        if count < self.limit || count == 0 {
            return CACHE_NONE.to_owned();
        }
        let visibility = if public { "public" } else { "private" };
        format!("{visibility}, {CACHE_IMMUTABLE}")
    }

    /// Serializes the batch as a plain JSON array of CloudEvents (`[]` when empty), matching
    /// `application/cloudevents-batch+json`.
    pub fn to_json_value(&self) -> Value {
        Value::Array(self.events.iter().map(CloudEvent::to_json_value).collect())
    }
}
