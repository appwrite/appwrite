//! What the server answers to a client's message (PHP: `$server->onMessage` in
//! `app/realtime.php` and `Appwrite\Realtime\Message\Dispatcher`).

use serde_json::Value;

/// `realtime_message_format_invalid`'s code, which PHP sends in the error frame.
const FORMAT_INVALID: u16 = 1003;
const PING: &str = "ping";
const PONG: &str = r#"{"type":"pong"}"#;

/// The greeting of a guest that subscribed to nothing in its URL.
pub(crate) const CONNECTED: &str = r#"{"type":"connected","data":{"channels":[],"subscriptions":[],"user":null}}"#;

/// An `error` frame. The texts sent here are fixed and plain ASCII without a slash, which
/// `json_encode()` writes the same way; a text from elsewhere needs PHP's escaping.
pub(crate) fn error(code: u16, message: &str) -> String {
    let message = serde_json::to_string(message).unwrap_or_else(|_| "\"\"".to_owned());
    format!(r#"{{"type":"error","data":{{"code":{code},"message":{message}}}}}"#)
}

/// The answer to the message `raw`.
pub(crate) fn answer(raw: &[u8]) -> String {
    let message = match serde_json::from_slice::<Value>(raw) {
        Ok(Value::Object(message)) => message,
        // `json_decode()` gives null for what is no JSON, and a list has neither key.
        Ok(Value::Null | Value::Array(_)) | Err(_) => return error(FORMAT_INVALID, "Message format is not valid."),
        // PHP's `array_key_exists()` throws on a scalar, which the handler reports as a server error.
        Ok(_) => return error(0, "Error: Server Error"),
    };
    if !message.contains_key("type") && !message.contains_key("data") {
        return error(FORMAT_INVALID, "Message format is not valid.");
    }
    match message.get("type") {
        Some(Value::String(kind)) if kind == PING => PONG.to_owned(),
        _ => error(FORMAT_INVALID, "Message type is not valid."),
    }
}
