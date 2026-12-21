//! `DELETE /v1/storage/buckets/:bucketId/files/:fileId`:
//! `Modules/Storage/Http/Buckets/Files/Delete.php`.

use bytes::Bytes;
use utopia_database::validator::authorization::Input;
use utopia_database::value::to_text;
use utopia_database::{PermissionType, Value};
use utopia_http::Response;

use appwrite_core::database::documents::Attributes;
use appwrite_core::event;
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use super::{Bucket, contents};
use crate::{FILES_WRITE, WRITE_LIMITS, device, model};

/// `DELETE_TYPE_CACHE_BY_RESOURCE`.
const DELETE_TYPE_CACHE_BY_RESOURCE: &str = "cacheByResource";

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    appwrite_core::param!("fileId", params::Uid, "File ID."),
} }

const SDK: params::Contract = params::Contract {
    content_type: Some(""),
    ..crate::contract::files(
        "Delete file",
        "Delete a file by its unique ID. Only users with write permissions have access to delete this resource.",
        Params::FIELDS,
        &[(204, "none")],
    )
};

pub const ROUTE: Route = route!(
    DELETE "/v1/storage/buckets/:bucketId/files/:fileId",
    name: "deleteFile",
    scopes: FILES_WRITE,
    event: Some("buckets.[bucketId].files.[fileId].delete"),
    audit: ("file.delete", "file/{request.fileId}"),
    abuse: WRITE_LIMITS,
    usage: "bucket/{request.bucketId}/file/{request.fileId}",
    contract: SDK,
    action: action
);

/// `DELETE /v1/storage/buckets/:bucketId/files/:fileId`: deletes the file from the storage
/// device (aborting incomplete chunked uploads), enqueues preview cache invalidation, and
/// removes its database document.
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let file_id = context.required_str("fileId", &uid())?;
    let db = context.db()?;

    let bucket = Bucket::find_for(context, &db, &bucket_id, PermissionType::Delete).await?;

    // Read permission should not be required for delete.
    let file = db.authorization().skip(db.get_document(&bucket.collection, &file_id, Vec::new(), false)).await?;
    if file.is_empty() {
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }

    // Make sure we do not delete the file before the document permission check occurs.
    if bucket.file_security && !bucket.allowed {
        let delete_perms = file.permissions_by_type(PermissionType::Delete).unwrap_or_default();
        if !context.authorization.is_valid(&Input::new(PermissionType::Delete, delete_perms)) {
            return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
        }
    }

    let path = file.string_or_empty("path");
    let storage = device::files(&context.project.id).map_err(contents::storage_error)?;

    // Past this point the storage device is mutated: never fall back to PHP.
    context.commit();

    let device_deleted = if contents::int(&file, "chunksTotal", 0) != contents::int(&file, "chunksUploaded", 0) {
        let upload_id = match file.get("metadata") {
            Some(Value::Array(meta)) => meta.get_str("uploadId").map(to_text).unwrap_or_default(),
            _ => String::new(),
        };
        // If partial upload chunks are already gone from the device (e.g. the upload never
        // wrote anything to disk), treat it as deleted so the pending file document can still
        // be removed from the database.
        storage.abort(&path, &upload_id).await.unwrap_or(true)
    } else {
        storage.delete(&path, false).await.map_err(contents::storage_error)?
    };

    if !device_deleted {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to delete file from device"));
    }

    let deleted = match bucket.read(&db, db.delete_document(&bucket.collection, &file_id)).await {
        Ok(deleted) => deleted,
        Err(error) if error.is_a(utopia_database::error::Kind::NotFound) => {
            return Err(Error::new(ErrorType::StorageBucketNotFound));
        }
        Err(error) => return Err(error.into()),
    };

    if !deleted {
        let exists = db.authorization().skip(db.get_document(&bucket.collection, &file_id, Vec::new(), false)).await?;
        if !exists.is_empty() {
            return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove file from DB"));
        }
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }

    context.events.deletes.push(event::delete_resource_message(
        &context.project.message_payload(),
        DELETE_TYPE_CACHE_BY_RESOURCE,
        &format!("file/{file_id}"),
        &format!("bucket/{}", bucket.document.id()),
    ));
    context.events.params.push(("bucketId".to_owned(), bucket.document.id().to_owned()));
    context.events.params.push(("fileId".to_owned(), file.id().to_owned()));
    context.events.bucket = Some(bucket.event_context());
    context.events.payload = Some(Bytes::from(model::encode(model::file(&file))));

    Ok(context.no_content())
}
