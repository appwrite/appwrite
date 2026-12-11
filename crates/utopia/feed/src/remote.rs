//! Remote HTTP feed reader (`http-feeds.org`), matching `Utopia\Feed\Remote`.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use utopia_client::Client as HttpClient;

use crate::{CloudEvent, Error, MEDIA_TYPE, Readable, Result};

/// Extra margin added to the HTTP client timeout during long polls (`Remote::TIMEOUT_MARGIN`).
const TIMEOUT_MARGIN: Duration = Duration::from_secs(10);

/// Reads CloudEvents batches from a remote `http-feeds.org` endpoint over [`utopia_client::Client`].
pub struct Remote {
    client: HttpClient,
    base_url: String,
    name: String,
}

impl Remote {
    /// Creates a remote feed reader against `base_url` (e.g. `"https://cloud.appwrite.io/v1/feeds"`)
    /// for feed `name`.
    pub fn new(client: HttpClient, base_url: impl Into<String>, name: impl Into<String>) -> Result<Self> {
        let name = name.into();
        if name.is_empty() {
            return Err(Error::Invalid("Feed name is required".to_owned()));
        }
        Ok(Self { client, base_url: base_url.into().trim_end_matches('/').to_owned(), name })
    }

    async fn fetch(&self, last_event_id: Option<&str>, limit: usize, timeout: Duration) -> Result<Vec<CloudEvent>> {
        let mut query = Vec::new();
        if let Some(id) = last_event_id.filter(|s| !s.is_empty()) {
            query.push(format!("lastEventId={}", percent_encode(id)));
        }
        if limit > 0 {
            query.push(format!("limit={limit}"));
        }
        let timeout_ms = timeout.as_millis() as u64;
        if timeout_ms > 0 {
            query.push(format!("timeout={timeout_ms}"));
        }

        let encoded_name = percent_encode(&self.name);
        let url = if query.is_empty() {
            format!("{}/{encoded_name}", self.base_url)
        } else {
            format!("{}/{encoded_name}?{}", self.base_url, query.join("&"))
        };

        let client = if timeout > Duration::ZERO {
            self.client.clone().with_timeout(timeout + TIMEOUT_MARGIN)
        } else {
            self.client.clone()
        };

        let response = client
            .get(url)
            .header("accept", MEDIA_TYPE)
            .send()
            .await
            .map_err(|error| Error::transport(format!("Failed to read the {} feed: {error}", self.name)))?;

        let status = response.status().as_u16();
        if status >= 400 {
            return Err(Error::http_status(
                format!("Reading the {} feed failed with status {status}", self.name),
                status,
            ));
        }

        let raw = String::from_utf8_lossy(response.body());
        let body: Value = serde_json::from_str(&raw).map_err(|error| {
            Error::transport(format!("The {} feed returned a body that is not JSON: {error}", self.name))
        })?;

        decode_batch(&body)
    }
}

#[async_trait]
impl Readable for Remote {
    fn name(&self) -> &str {
        &self.name
    }

    async fn read(&self, last_event_id: Option<&str>, limit: usize) -> Result<Vec<CloudEvent>> {
        self.fetch(last_event_id, limit, Duration::ZERO).await
    }

    async fn poll(&self, last_event_id: Option<&str>, limit: usize, timeout: Duration) -> Result<Vec<CloudEvent>> {
        self.fetch(last_event_id, limit, timeout).await
    }

    async fn tip(&self) -> Result<Option<String>> {
        Err(Error::Unsupported(format!("The {} feed is remote; its producer resolves the tip", self.name)))
    }

    fn uses_local_ids(&self) -> bool {
        false
    }
}

fn decode_batch(payload: &Value) -> Result<Vec<CloudEvent>> {
    let Some(items) = payload.as_array() else {
        return Err(Error::Invalid("Expected a feed batch as a plain array of events".to_owned()));
    };

    let mut events = Vec::with_capacity(items.len());
    for item in items {
        match CloudEvent::from_json_value(item) {
            Ok(event) => events.push(event),
            Err(error) => {
                if events.is_empty() {
                    return Err(error);
                }
                break;
            }
        }
    }
    Ok(events)
}

/// RFC 3986 unreserved-safe percent-encoding (`rawurlencode`).
fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
