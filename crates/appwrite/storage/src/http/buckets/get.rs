//! `GET /v1/storage/buckets/:bucketId`: `Modules/Storage/Http/Buckets/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::{BUCKETS_READ, model, schema};

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Bucket unique ID."),
} }

const SDK: params::Contract = crate::contract::buckets(
    "Get bucket",
    "Get a storage bucket by its unique ID. This endpoint response returns a JSON object with the storage bucket metadata.",
    Params::FIELDS,
    &[(200, "bucket")],
);

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets/:bucketId",
    name: "getBucket",
    scopes: BUCKETS_READ,
    usage: "bucket/{request.bucketId}",
    contract: SDK,
    action: action
);

/// `GET /v1/storage/buckets/:bucketId`: the bucket, or
/// `storage_bucket_not_found` when it is missing or the caller may not read it.
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let db = context.db()?;
    let bucket = db.get_document(schema::BUCKETS, &bucket_id, Vec::new(), false).await?;
    if bucket.is_empty() {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    Ok(model::respond(model::bucket(&bucket)))
}
