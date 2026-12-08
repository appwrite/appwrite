//! `Modules/Messaging/Http/Messages`: the reads.

pub mod get;
pub mod list;
pub mod targets;

use php_std::types::ArrayKey;
use utopia_database::{Document, Value};

use appwrite_core::platform::Context;

/// `Action::redactImageUrl()`: a push image URL is a bearer capability for the file (its
/// endpoint is public so that devices can fetch it, and checks nothing but the token), so a
/// caller without the `files.read` scope gets the message without it.
pub(crate) fn redact_image_url(context: &Context, mut message: Document) -> Document {
    let (image, url) = (ArrayKey::from("image"), ArrayKey::from("url"));
    let Some(Value::Array(mut data)) = message.get("data").cloned() else { return message };
    let has_url = matches!(data.get(&image), Some(Value::Array(image)) if image.get(&url).is_some_and(|url| !matches!(url, Value::Null)));
    if !has_url || context.scopes.iter().any(|scope| scope == "files.read") {
        return message;
    }
    if let Some(Value::Array(image)) = data.get_mut(&image) {
        image.remove(&url);
    }
    message.put("data", Value::Array(data));
    message
}
