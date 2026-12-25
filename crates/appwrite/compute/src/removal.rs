//! What is left to do once a function or site is deleted.

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use utopia_database::{Document, Value};

/// Has the deletes worker remove what belonged to `resource`, and zeroes its storage gauge.
/// `kind` is `function` or `site`.
pub async fn clean_up(context: &mut ActionContext<'_>, service: &str, kind: &str, mut resource: Document) {
    let sequence = resource.sequence_text();
    resource.put("$sequence", Value::from(sequence.as_str()));
    context.queue_delete("document", php_std::Value::Array(resource.plain_copy()).to_json());
    context.clear_storage(service, kind, resource.id()).await;
}
