//! `GET /v1/storage/buckets/:bucketId/files/:fileId`:
//! `Modules/Storage/Http/Buckets/Files/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use super::Bucket;
use crate::{FILES_READ, model};

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    appwrite_core::param!("fileId", params::Uid, "File ID."),
} }

const SDK: params::Contract = crate::contract::files(
    "Get file",
    "Get a file by its unique ID. This endpoint response returns a JSON object with the file metadata.",
    Params::FIELDS,
    &[(200, "file")],
);

pub const ROUTE: Route = route!(
    GET "/v1/storage/buckets/:bucketId/files/:fileId",
    name: "getFile",
    scopes: FILES_READ,
    usage: "bucket/{request.bucketId}/file/{request.fileId}",
    contract: SDK,
    action: action
);

/// `GET /v1/storage/buckets/:bucketId/files/:fileId`: the file, or
/// `storage_file_not_found` when it is missing or, under file security, the
/// caller may not read it.
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let file_id = context.required_str("fileId", &uid())?;
    let db = context.db()?;
    let bucket = Bucket::find(context, &db, &bucket_id).await?;
    let file = bucket.read(&db, db.get_document(&bucket.collection, &file_id, Vec::new(), false)).await?;
    if file.is_empty() {
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }
    Ok(model::respond(model::file(&file)))
}
