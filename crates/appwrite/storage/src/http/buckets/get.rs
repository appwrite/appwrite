//! `GET /v1/storage/buckets/:bucketId`: `Modules/Storage/Http/Buckets/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::{BUCKETS_READ, model};

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets/:bucketId",
    name: "getBucket",
    scopes: BUCKETS_READ,
    usage: "bucket/{request.bucketId}",
    action: action
);

/// `GET /v1/storage/buckets/:bucketId`: the bucket, or
/// `storage_bucket_not_found` when it is missing or the caller may not read it.
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let db = context.db()?;
    let bucket = db.get_document("buckets", &bucket_id, Vec::new(), false).await?;
    if bucket.is_empty() {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    Ok(model::respond(model::bucket(&bucket)))
}
