//! What the server answers to a client's message (PHP: `$server->onMessage` in
//! `app/realtime.php` and `Appwrite\Realtime\Message\Dispatcher`).

use crate::index::Listening;
use crate::open::{Opened, Refusal};
use crate::{authentication, subscriptions};
use appwrite_core::platform::State;
use serde_json::Value;

/// `realtime_message_format_invalid`'s code, which PHP sends in the error frame.
const FORMAT_INVALID: u16 = 1003;
const PING: &str = "ping";
const PONG: &str = r#"{"type":"pong"}"#;

/// An `error` frame. Its JSON means what PHP's does; a slash or a character outside ASCII in
/// `message` is spelled differently, since `json_encode()` escapes both.
pub(crate) fn error(code: u16, message: &str) -> String {
    let message = serde_json::to_string(message).unwrap_or_else(|_| "\"\"".to_owned());
    format!(r#"{{"type":"error","data":{{"code":{code},"message":{message}}}}}"#)
}

pub(crate) enum Answer {
    Send(String),
    Queued,
    Authenticated,
}

/// Only authentication can replace an expired session. The handler still validates it.
pub(crate) fn replacing(message: &tokio_websockets::Message) -> bool {
    (message.is_text() || message.is_binary())
        && serde_json::from_slice::<Value>(message.as_payload())
            .is_ok_and(|value| value.get("type").and_then(Value::as_str) == Some("authentication"))
}

/// The answer to the message `raw`.
pub(crate) async fn answer(
    raw: &[u8],
    state: &State,
    opened: &mut Opened,
    listening: &Listening,
) -> Result<Answer, Refusal> {
    let message = match serde_json::from_slice::<Value>(raw) {
        Ok(Value::Object(message)) => message,
        // `json_decode()` gives null for what is no JSON, and a list has neither key.
        Ok(Value::Null | Value::Array(_)) | Err(_) => {
            return Ok(Answer::Send(error(FORMAT_INVALID, "Message format is not valid.")));
        }
        // PHP's `array_key_exists()` throws on a scalar, which the handler reports as a server error.
        Ok(_) => return Ok(Answer::Send(error(0, "Error: Server Error"))),
    };
    if !message.contains_key("type") && !message.contains_key("data") {
        return Ok(Answer::Send(error(FORMAT_INVALID, "Message format is not valid.")));
    }
    Ok(Answer::Send(match message.get("type") {
        Some(Value::String(kind)) if matches!(kind.as_str(), "subscribe" | "unsubscribe") => {
            subscriptions::apply(state, opened, listening, kind, message.get("data").unwrap_or(&Value::Null)).await?;
            return Ok(Answer::Queued);
        }
        Some(Value::String(kind)) if kind == PING => PONG.to_owned(),
        Some(Value::String(kind)) if kind == "authentication" => {
            authentication::authenticate(state, opened, listening, message.get("data").unwrap_or(&Value::Null)).await?;
            return Ok(Answer::Authenticated);
        }
        _ => error(FORMAT_INVALID, "Message type is not valid."),
    }))
}
