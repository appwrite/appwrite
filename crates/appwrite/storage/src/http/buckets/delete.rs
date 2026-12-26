//! `DELETE /v1/storage/buckets/:bucketId`: `Modules/Storage/Http/Buckets/Delete.php`.

use bytes::Bytes;
use serde_json::json;
use utopia_database::Value;
use utopia_http::Response;

use appwrite_core::database::documents::sequence_text;
use appwrite_core::event::delete_message;
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::{BUCKETS_WRITE, model, schema};

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Bucket unique ID."),
} }

const SDK: params::Contract = params::Contract {
    content_type: Some(""),
    ..crate::contract::buckets(
        "Delete bucket",
        "Delete a storage bucket by its unique ID.",
        Params::FIELDS,
        &[(204, "none")],
    )
};

pub const ROUTE: Route = route!(
    DELETE "/v1/storage/buckets/:bucketId",
    name: "deleteBucket",
    scopes: BUCKETS_WRITE,
    event: Some("buckets.[bucketId].delete"),
    audit: ("bucket.delete", "bucket/{request.bucketId}"),
    usage: "bucket/{request.bucketId}",
    contract: SDK,
    action: action
);

/// `DELETE /v1/storage/buckets/:bucketId`: deletes the bucket document, dispatches async cleanup
/// to `v1-deletes`, and zeros the bucket's storage resource gauge on `v1-stats-resources`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let db = context.db()?;

    let mut bucket = db.get_document(schema::BUCKETS, &bucket_id, Vec::new(), false).await?;
    if bucket.is_empty() {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }

    context.commit();

    // Read before the delete: a bucket created again under this ID stores its files in the same
    // folder, and the worker must only remove what was written before this moment.
    let deleted_at = utopia_database::datetime::now();

    if !db.delete_document(schema::BUCKETS, &bucket_id).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove bucket from DB"));
    }

    // The deletes worker reads `$sequence` as a string (matching PHP `DeleteMessage::toArray()`).
    let sequence = sequence_text(&bucket);
    bucket.put("$sequence", Value::from(sequence.as_str()));
    let document = php_std::Value::Array(bucket.plain_copy()).to_json();
    let mut message = delete_message(&context.project.message_payload(), "document", document);
    message["datetime"] = json!(deleted_at);
    context.events.deletes.push(message);

    // The hourly sweep skips deleted resources, so zero the gauge or its last size keeps counting
    // for 24h (`Buckets/Delete.php:90-96`).
    if context.state.config.usage_stats {
        let stats = json!({
            "project": context.project.message_payload(),
            "gauges": [{
                "metric": "storage",
                "value": 0,
                "service": "storage",
                "resourceType": "bucket",
                "resourceId": bucket.id(),
            }],
        });
        context.enqueue(&context.state.config.queue_stats_resources, &stats).await;
    }

    context.events.params.push(("bucketId".to_owned(), bucket.id().to_owned()));
    context.events.payload = Some(Bytes::from(model::encode(model::bucket(&bucket))));

    Ok(context.no_content())
}
