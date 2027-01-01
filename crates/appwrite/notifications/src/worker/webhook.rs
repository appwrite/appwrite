use std::time::Duration;

use appwrite_core::{Error, Result};
use hmac::{Hmac, Mac};
use php_std::json::Flags;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::Sha256;
use utopia_client::Client;
use utopia_database::datetime::Timestamp;
use utopia_span::Span;

use super::{Message, Recipient};

pub async fn deliver(client: &Client, message: &Message<'_>, recipient: &Recipient) -> Result<()> {
    let source = message.payload;
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Payload<'a> {
        subject: String,
        body: String,
        template: String,
        params: &'a Value,
        project: &'a Value,
        deduplication_key: String,
        events: &'a Value,
    }

    let empty = json!([]);
    let payload = Payload {
        subject: message.text("subject"),
        body: message.text("body"),
        template: message.text("template"),
        params: source.get("templateParams").filter(|value| !value.is_null()).unwrap_or(&empty),
        project: &source["project"]["$id"],
        deduplication_key: message.text("deduplicationKey"),
        events: source.get("events").filter(|value| !value.is_null()).unwrap_or(&empty),
    };
    let bytes =
        php_std::json::to_vec(&payload, Flags::from_php(0)).map_err(|error| Error::internal(error.to_string()))?;
    let timestamp = Timestamp::now().unix().to_string();
    let signature = if recipient.signature_key.is_empty() {
        Span::add("webhook.signed", "false");
        None
    } else {
        let mut mac = Hmac::<Sha256>::new_from_slice(recipient.signature_key.as_bytes())
            .map_err(|_| Error::internal("Invalid webhook signing key"))?;
        mac.update(timestamp.as_bytes());
        mac.update(b".");
        mac.update(&bytes);
        Some(format!("sha256={}", hex::encode(mac.finalize().into_bytes())))
    };

    let client = client.with_timeout(Duration::from_secs(30)).with_connect_timeout(Duration::from_secs(10));
    let mut request = client
        .post(&recipient.address)
        .header("Content-Type", "application/json")
        .header("User-Agent", "Appwrite Webhook")
        .header("X-Appwrite-Webhook-Timestamp", &timestamp);
    if let Some(signature) = &signature {
        request = request.header("X-Appwrite-Webhook-Signature", signature);
    }
    let mut received = 0;
    let response = request
        .body(bytes)
        .stream(|chunk| {
            received += chunk.len();
            if received > 20_000_000 {
                return Err(std::io::Error::other("Webhook response exceeds 20 MB").into());
            }
            Ok(())
        })
        .await
        .map_err(|error| Error::internal(format!("Webhook delivery failed: {error}")))?;
    if !response.status().is_success() {
        return Err(Error::internal(format!("Webhook delivery failed: HTTP {}", response.status().as_u16())));
    }
    Ok(())
}
