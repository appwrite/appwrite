//! HTTP webhook delivery: HMAC-SHA1 / HMAC-SHA256 signing, SSRF-protected streaming HTTP POST
//! via `utopia-client`, response capping, failure log formatting, and Redis redelivery tracking.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, Mac};
use md5::{Digest as _, Md5};
use php_std::Value as PhpValue;
use sha1::Sha1;
use sha2::Sha256;
use utopia_cache::Cache;
use utopia_client::{BoxError, Bytes, Client, Destinations, Error as ClientError, PublicInternet};
use utopia_span::Span;

use crate::alert::{ProjectRecord, WebhookRecord};

type HmacSha1 = Hmac<Sha1>;
type HmacSha256 = Hmac<Sha256>;

/// `Webhooks::MAX_FILE_SIZE` (5 MiB).
pub const MAX_RESPONSE_BYTES: usize = 5_242_880;
/// `mb_strcut($responseBody, 0, 10000)` in `Webhooks::execute()`.
pub const MAX_LOG_BODY_BYTES: usize = 10_000;
/// `Webhooks::TIMEOUT` (15 seconds).
pub const DELIVERY_TIMEOUT: Duration = Duration::from_secs(15);
/// `Redelivery::TTL` (7 days).
pub const REDELIVERY_TTL_SECS: i64 = 60 * 60 * 24 * 7;

/// Result of attempting one HTTP webhook delivery.
#[derive(Debug, Clone)]
pub struct DeliveryOutcome {
    pub status_code: u16,
    pub response_body: String,
    pub client_error: String,
}

impl DeliveryOutcome {
    pub fn is_failure(&self) -> bool {
        !self.client_error.is_empty() || self.status_code >= 400
    }
}

/// Computes `base64_encode(hash_hmac('sha1', $rawUrl . $payload, $signatureKey, true))`.
pub fn sign_sha1(raw_url: &str, payload: &str, signature_key: &str) -> String {
    let mut mac = HmacSha1::new_from_slice(signature_key.as_bytes()).expect("HMAC accepts any key size");
    mac.update(raw_url.as_bytes());
    mac.update(payload.as_bytes());
    BASE64.encode(mac.finalize().into_bytes())
}

/// Computes `'sha256=' . hash_hmac('sha256', "$deliveryId.$timestamp.$payload", $signatureKey)`.
pub fn sign_sha256(delivery_id: &str, timestamp: &str, payload: &str, signature_key: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(signature_key.as_bytes()).expect("HMAC accepts any key size");
    mac.update(delivery_id.as_bytes());
    mac.update(b".");
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(payload.as_bytes());
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

/// Removes ASCII control characters (`0..=31` and `127`) from a header value,
/// matching `Webhooks::stripControlCharacters()`.
pub fn strip_control_characters(value: &str) -> String {
    value.chars().filter(|&c| !(c as u32 <= 31 || c as u32 == 127)).collect()
}

/// Truncates `value` to at most `max_bytes` UTF-8 bytes without splitting a multi-byte character,
/// matching PHP `mb_strcut($value, 0, $max_bytes)`.
pub fn truncate_utf8_bytes(value: &str, max_bytes: usize) -> &str {
    if value.len() <= max_bytes {
        return value;
    }
    let mut end = max_bytes;
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

/// Formats the failure log string identically to `Webhooks::execute()`.
pub fn format_failure_logs(raw_url: &str, events: &[String], outcome: &DeliveryOutcome) -> String {
    let mut logs = String::with_capacity(256 + outcome.response_body.len().min(MAX_LOG_BODY_BYTES));
    logs.push_str("URL: ");
    logs.push_str(raw_url);
    logs.push('\n');
    logs.push_str("Method: POST\n");

    if !outcome.client_error.is_empty() {
        logs.push_str("Client Error: ");
        logs.push_str(&outcome.client_error);
        logs.push('\n');
        logs.push_str("Events: ");
        logs.push_str(&events.join(", "));
        logs.push('\n');
    } else {
        logs.push_str("Status code: ");
        logs.push_str(&outcome.status_code.to_string());
        logs.push('\n');
        logs.push_str("Body: \n");
        logs.push_str(truncate_utf8_bytes(&outcome.response_body, MAX_LOG_BODY_BYTES));
        logs.push('\n');
    }

    logs
}

/// Inputs for one HTTP webhook delivery attempt.
pub struct DeliveryRequest<'a> {
    pub destinations: Arc<PublicInternet>,
    pub user_agent: &'a str,
    pub events: &'a [String],
    pub payload: &'a str,
    pub webhook: &'a WebhookRecord,
    pub user_id: &'a str,
    pub project: &'a ProjectRecord,
    pub delivery_id: &'a str,
}

/// Delivers one signed HTTP POST webhook through `utopia-client` with SSRF enforcement.
pub async fn deliver_http(req: DeliveryRequest<'_>) -> DeliveryOutcome {
    let DeliveryRequest { destinations, user_agent, events, payload, webhook, user_id, project, delivery_id } = req;
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().to_string();
    let signature = sign_sha1(&webhook.url, payload, &webhook.signature_key);
    let signature256 = sign_sha256(delivery_id, &timestamp, payload, &webhook.signature_key);

    let destinations_dyn: Arc<dyn Destinations> = destinations;
    let mut client = Client::new()
        .with_destinations(destinations_dyn)
        .with_timeout(DELIVERY_TIMEOUT)
        .with_connect_timeout(DELIVERY_TIMEOUT)
        .with_ssl_verification(webhook.security)
        .with_connection_reuse(false)
        .with_follow_redirects(false);

    if !webhook.http_user.is_empty() && !webhook.http_pass.is_empty() {
        client = client.with_basic_auth(&webhook.http_user, &webhook.http_pass);
    }

    let request = match client
        .post(&webhook.url)
        .header("content-type", "application/json")
        .header("content-length", payload.len().to_string())
        .header("user-agent", user_agent)
        .header("X-Appwrite-Webhook-Id", &webhook.id)
        .header("X-Appwrite-Webhook-Delivery-Id", delivery_id)
        .header("X-Appwrite-Webhook-Events", events.join(","))
        // As bytes: `http` refuses non-ASCII text from a string, and PHP sends the name as UTF-8.
        .header("X-Appwrite-Webhook-Name", strip_control_characters(&webhook.name).into_bytes())
        .header("X-Appwrite-Webhook-User-Id", user_id)
        .header("X-Appwrite-Webhook-Project-Id", &project.id)
        .header("X-Appwrite-Webhook-Timestamp", &timestamp)
        .header("X-Appwrite-Webhook-Signature", &signature)
        .header("X-Appwrite-Webhook-Signature-256", &signature256)
        .body(Bytes::copy_from_slice(payload.as_bytes()))
        .build()
    {
        Ok(req) => req,
        Err(err) => {
            return DeliveryOutcome { status_code: 0, response_body: String::new(), client_error: err.to_string() };
        }
    };

    let mut total_bytes: usize = 0;
    let mut captured = Vec::new();
    let capture_cap = MAX_LOG_BODY_BYTES + 4;

    match client
        .stream(request, |chunk: Bytes| -> Result<(), BoxError> {
            total_bytes = total_bytes.saturating_add(chunk.len());
            if total_bytes > MAX_RESPONSE_BYTES {
                return Err("Maximum response size exceeded".into());
            }
            if captured.len() < capture_cap {
                let take = (capture_cap - captured.len()).min(chunk.len());
                captured.extend_from_slice(&chunk[..take]);
            }
            Ok(())
        })
        .await
    {
        Ok(resp) => DeliveryOutcome {
            status_code: resp.status().as_u16(),
            response_body: String::from_utf8_lossy(&captured).into_owned(),
            client_error: String::new(),
        },
        Err(err) => DeliveryOutcome {
            status_code: 0,
            response_body: String::new(),
            client_error: format_client_error(&webhook.url, &err),
        },
    }
}

/// Formats `utopia-client` errors, matching `Webhooks::client()` wording for SSRF destination refusals.
pub fn format_client_error(raw_url: &str, err: &ClientError) -> String {
    let ClientError::Destination(msg) = err else {
        return err.to_string();
    };
    let host = utopia_dsn::Dsn::parse(raw_url)
        .ok()
        .map(|dsn| dsn.host().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase())
        .unwrap_or_default();
    if host.is_empty() {
        return msg.clone();
    }
    if host.parse::<IpAddr>().is_ok() {
        return format!("Address {host} is in a private or reserved range.");
    }
    if let Some(refused) = msg.strip_prefix("Connection to ").and_then(|rest| rest.split(" refused:").next()) {
        return format!("Hostname {host} resolves to private or reserved address {refused}.");
    }
    msg.clone()
}

/// Per-webhook redelivery tracker compatible with `Appwrite\Event\Redelivery` (`webhooks` consumer).
pub struct Redelivery<'a> {
    cache: Option<&'a Cache>,
    event_id: Option<String>,
    pid: String,
    redelivered: bool,
    handled_when_unknown: bool,
}

impl<'a> Redelivery<'a> {
    pub fn new(cache: Option<&'a Cache>, event_id: &str, pid: &str, attempts: u64, handled_when_unknown: bool) -> Self {
        let event_id = if event_id.is_empty() { None } else { Some(event_id.to_owned()) };
        Self { cache, event_id, pid: pid.to_owned(), redelivered: attempts > 0, handled_when_unknown }
    }

    /// Stable delivery ID for `(event, webhook)`: `md5((eventId ?? "pid:" + pid) + ":" + webhookId)`.
    pub fn id(&self, target: &str) -> String {
        let seed = match &self.event_id {
            Some(eid) => format!("{eid}:{target}"),
            None => format!("pid:{}:{target}", self.pid),
        };
        hex::encode(Md5::digest(seed.as_bytes()))
    }

    pub fn key(&self, target: &str) -> String {
        format!("redelivery:webhooks:{}", self.id(target))
    }

    pub async fn was_handled(&self, target: &str, span: &Span) -> bool {
        if !self.redelivered || self.event_id.is_none() {
            return false;
        }
        let Some(cache) = self.cache else {
            return self.handled_when_unknown;
        };
        match cache.load(&self.key(target), REDELIVERY_TTL_SECS, "").await {
            Ok(Some(_)) => true,
            Ok(None) => false,
            Err(err) => {
                span.set("redelivery.lookup.error", err.to_string());
                self.handled_when_unknown
            }
        }
    }

    pub async fn record(&self, targets: &[String], span: &Span) -> bool {
        if targets.is_empty() {
            return true;
        }
        if self.event_id.is_none() {
            span.set("redelivery.record.skipped", "message carries no eventId");
            return false;
        }
        let Some(cache) = self.cache else {
            span.set("redelivery.record.error", "cache disabled");
            return false;
        };
        let mut ok = true;
        for target in targets {
            match cache.save(&self.key(target), &PhpValue::from("1"), "", REDELIVERY_TTL_SECS).await {
                Ok(true) => {}
                Ok(false) => {
                    span.set("redelivery.record.error", "cache refused the write");
                    ok = false;
                }
                Err(err) => {
                    span.set("redelivery.record.error", err.to_string());
                    ok = false;
                }
            }
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DeliveryOutcome, MAX_LOG_BODY_BYTES, Redelivery, format_failure_logs, sign_sha1, sign_sha256,
        strip_control_characters, truncate_utf8_bytes,
    };

    #[test]
    fn signatures_match_php_hash_hmac() {
        // Verified against Python/PHP:
        // hash_hmac('sha256', 'id.1700000000.{}', 'key')
        assert_eq!(
            sign_sha256("id", "1700000000", "{}", "key"),
            "sha256=fc7aae83f26c314bc8de6acac71f795b5a14f56649379fca36ab54bed1787cb7"
        );
        // RFC 2202 test case 2: HMAC-SHA1(key="Jefe", data="what do ya want for nothing?")
        // raw hex = effcdf6ae5eb2fa2d27416d5f184df9c259a7c79 -> base64 = 7/zfauXrL6LSdBbV8YTfnCWafHk=
        assert_eq!(sign_sha1("what do ya want ", "for nothing?", "Jefe"), "7/zfauXrL6LSdBbV8YTfnCWafHk=");
    }

    #[test]
    fn strip_control_characters_removes_ascii_controls_only() {
        assert_eq!(strip_control_characters("Hello\r\n\t\x00World\x7f! 🚀"), "HelloWorld! 🚀");
    }

    #[test]
    fn truncate_utf8_bytes_preserves_multibyte_boundaries() {
        let s = "a€b"; // 'a' (1) + '€' (3) + 'b' (1) = 5 bytes
        assert_eq!(truncate_utf8_bytes(s, 3), "a");
        assert_eq!(truncate_utf8_bytes(s, 4), "a€");
        assert_eq!(truncate_utf8_bytes(s, 5), "a€b");
        let big = "x".repeat(MAX_LOG_BODY_BYTES + 500);
        assert_eq!(truncate_utf8_bytes(&big, MAX_LOG_BODY_BYTES).len(), MAX_LOG_BODY_BYTES);
    }

    #[test]
    fn format_failure_logs_matches_php_output() {
        let http_fail = DeliveryOutcome { status_code: 500, response_body: "boom".into(), client_error: String::new() };
        assert_eq!(
            format_failure_logs("https://example.test", &["users.1.create".into()], &http_fail),
            "URL: https://example.test\nMethod: POST\nStatus code: 500\nBody: \nboom\n"
        );

        let net_fail =
            DeliveryOutcome { status_code: 0, response_body: String::new(), client_error: "Connection refused".into() };
        assert_eq!(
            format_failure_logs("https://example.test", &["users.1.create".into(), "users.*.create".into()], &net_fail,),
            "URL: https://example.test\nMethod: POST\nClient Error: Connection refused\nEvents: users.1.create, users.*.create\n"
        );
    }

    #[test]
    fn format_client_error_matches_php_ssrf_messages() {
        use super::format_client_error;
        use utopia_client::Error as ClientError;

        let err = ClientError::Destination("Connection to 127.0.0.2 refused: not an allowed destination.".into());
        assert_eq!(
            format_client_error("http://rebind.test:8080/hook", &err),
            "Hostname rebind.test resolves to private or reserved address 127.0.0.2."
        );
        assert_eq!(
            format_client_error("http://127.0.0.2:8080/hook", &err),
            "Address 127.0.0.2 is in a private or reserved range."
        );
        let v6 = ClientError::Destination("Connection to ::1 refused: not an allowed destination.".into());
        assert_eq!(
            format_client_error("http://[::1]:8080/hook", &v6),
            "Address ::1 is in a private or reserved range."
        );
    }

    #[test]
    fn redelivery_id_and_key_match_php() {
        let r = Redelivery::new(None, "evt-1", "pid-1", 0, false);
        // md5("evt-1:wh-1")
        assert_eq!(r.id("wh-1"), "74ab4dd8824036c856e30a27b2bc7dc1");
        assert_eq!(r.key("wh-1"), "redelivery:webhooks:74ab4dd8824036c856e30a27b2bc7dc1");

        let legacy = Redelivery::new(None, "", "pid-1", 0, false);
        assert_ne!(legacy.id("wh-1"), r.id("wh-1"));
    }
}
