//! A response's body, read again after it was sent.

use serde_json::Value;

/// The JSON of `body`, read as deep as it may be ([`utopia_queue::json::read_value`]). `None` when it is
/// empty or not JSON.
pub(crate) fn read(body: &[u8]) -> Option<Value> {
    if body.is_empty() {
        return None;
    }
    match utopia_queue::json::read_value(body) {
        Ok(value) => Some(value),
        Err(error) => {
            if matches!(body[0], b'{' | b'[') {
                tracing::warn!(%error, size = body.len(), "a response could not be read again");
            }
            None
        }
    }
}
