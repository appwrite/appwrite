//! `DELETE /v1/s3` & `/v1/s3/*` (`Modules/S3/Http/S3/Delete.php`).

use http::StatusCode;
use utopia_database::{PermissionType, Query};
use utopia_http::Response;

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::{BoxFuture, Context, Route};
use appwrite_core::{Error, ErrorType};
use appwrite_storage::device;
use appwrite_storage::schema::{self, file as file_attr};
use utopia_http::Method;

use crate::base::{
    self, LOCK_TIMEOUT_SECS, LOCK_TTL_SECS, S3Error, S3Result, authorize, bucket, delete_multipart_upload,
    enqueue_audit, enqueue_file_cache_delete, find_object, into_s3_response, is_folder_marker, multipart_lock_key,
    multipart_upload_for_bucket, object_lock_key, parts, query, queue_bucket_event, queue_file_event, reclaim,
    unsupported_subresource, with_lock,
};

pub const ROUTE: Route = appwrite_core::route! {
    Method::DELETE, "/v1/s3",
    namespace: "",
    aliases: crate::ALIASES,
    name: "deleteS3",
    sdk: "",
    scopes: &["public"],
    groups: crate::GROUPS,
    labels: crate::LABELS,
    action: action,
};

pub fn action(context: &mut Context) -> BoxFuture<'_, appwrite_core::Result<Response>> {
    Box::pin(async move {
        let uri = context.request.uri().to_owned();
        let result = route(context).await;
        into_s3_response(&uri, result)
    })
}

async fn route(context: &mut Context) -> S3Result<Response> {
    let (bucket_id, key) = parts(&context.request);
    if bucket_id.is_empty() {
        return Err(S3Error::Appwrite(Error::with_message(ErrorType::GeneralArgumentInvalid, "Bucket is required.")));
    }

    if unsupported_subresource(&context.request) {
        authorize(context, &[if key.is_empty() { "buckets.write" } else { "files.write" }]).await?;
        return Ok(base::send_error(
            "NotImplemented",
            "This S3 feature is not supported by Appwrite Storage.",
            context.request.uri(),
            StatusCode::NOT_IMPLEMENTED,
        ));
    }

    // DeleteBucket (`DELETE /v1/s3/<bucket>`)
    if key.is_empty() {
        let actor = authorize(context, &["buckets.write"]).await?;
        let db = context.db()?;
        let bucket_doc = bucket(&db, &bucket_id).await?;
        let sequence = sequence_text(&bucket_doc);
        let collection = schema::bucket_collection(&sequence);

        let files = db.authorization().skip(db.find(&collection, vec![Query::limit(1)], PermissionType::Read)).await?;
        if !files.is_empty() {
            return Ok(base::send_error(
                "BucketNotEmpty",
                "The bucket you tried to delete is not empty.",
                context.request.uri(),
                StatusCode::CONFLICT,
            ));
        }

        let removed = db.delete_document_if_sequence(schema::BUCKETS, &bucket_id, &sequence);
        if !db.authorization().skip(removed).await? {
            return Err(S3Error::Appwrite(Error::new(ErrorType::StorageBucketNotFound)));
        }
        db.authorization().skip(db.delete_collection(&collection)).await?;
        queue_bucket_event(context, &bucket_doc, "delete");
        enqueue_audit(context, &actor, "bucket.delete", &bucket_doc, "bucket");
        return Ok(Response::no_content_response());
    }

    let actor = authorize(context, &["files.write"]).await?;
    let db = context.db()?;
    let bucket_doc = bucket(&db, &bucket_id).await?;

    if is_folder_marker(&key) {
        return Ok(Response::no_content_response());
    }

    let storage = device::files(&context.project.id)?;

    // AbortMultipartUpload (`DELETE /v1/s3/<bucket>/<key>?uploadId=...`)
    let upload_id = query(&context.request, "uploadId", "");
    if !upload_id.is_empty() {
        let mp_lock = multipart_lock_key(&context.project.id, &upload_id);
        with_lock(&context.state, &mp_lock, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
            let upload = multipart_upload_for_bucket(context, &upload_id, &bucket_id, &key).await?;
            delete_multipart_upload(context, storage.as_ref(), &bucket_doc, &upload).await
        })
        .await?;
        return Ok(Response::no_content_response());
    }

    // DeleteObject (`DELETE /v1/s3/<bucket>/<key>`)
    // Delete the DB document first so concurrent lockless GET/HEAD readers observe
    // 404 NoSuchKey rather than reading a DB row whose backend S3 blob is already gone.
    let collection = schema::bucket_collection(&sequence_text(&bucket_doc));
    let lock_key = object_lock_key(&context.project.id, bucket_doc.id(), &key);
    let file = with_lock(&context.state, &lock_key, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
        let Some(file) = find_object(&db, &bucket_doc, &key).await? else {
            return Ok(None);
        };
        let path = file.string_or_empty(file_attr::PATH);
        db.authorization().skip(db.delete_document(&collection, file.id())).await?;
        if !path.is_empty() {
            match storage.delete(&path, false).await {
                Ok(true) => {}
                Ok(false) => {
                    tracing::warn!(path = %path, "storage refused delete after DB removal; queueing reclaim");
                    reclaim(context, storage.as_ref(), &path).await;
                }
                Err(err) => {
                    tracing::warn!(path = %path, error = %err, "storage delete failed after DB removal; queueing reclaim");
                    reclaim(context, storage.as_ref(), &path).await;
                }
            }
        }
        Ok(Some(file))
    })
    .await?;

    if let Some(file) = file {
        enqueue_file_cache_delete(context, &bucket_doc, &file);
        queue_file_event(context, &bucket_doc, &file, "delete");
        enqueue_audit(context, &actor, "file.delete", &file, "file");
    }

    Ok(Response::no_content_response())
}
