//! `PUT` and `POST` `/v1/s3` & `/v1/s3/*` (`Modules/S3/Http/S3/Create.php`).

use bytes::Bytes;
use http::StatusCode;
use utopia_http::Response;

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::{BoxFuture, Context, Route};
use appwrite_core::{Error, ErrorType};
use appwrite_storage::device;
use appwrite_storage::schema::{self, file as file_attr};
use utopia_http::Method;

use crate::auth;
use crate::base::{
    self, LOCK_TIMEOUT_SECS, LOCK_TTL_SECS, S3Error, S3Result, authorize, bucket, complete_multipart_upload,
    copy_object_locked, create_bucket, create_multipart_upload, enqueue_audit, enqueue_file_cache_delete, find_object,
    get_object, has_query, hash_part_digests, int_attr, into_s3_response, is_folder_marker, multipart_lock_key,
    multipart_upload_for_bucket, object_lock_key, object_path, parts, push_batch_file_event, put_object_locked, query,
    queue_bucket_event, queue_file_event, reclaim, request_body, request_body_with_sha256, request_object_metadata,
    send_xml, unsupported_subresource, upload_multipart_part, validate_copy_size, with_lock,
};
use crate::requests::{CompleteMultipartUpload, DeleteObjects};
use crate::xml;

pub const ROUTE: Route = appwrite_core::route! {
    Method::POST, "/v1/s3",
    namespace: "",
    aliases: crate::ALIASES,
    name: "createS3",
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
    let method = context.request.method().to_owned();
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

    if has_query(&context.request, "acl") {
        authorize(context, &[if key.is_empty() { "buckets.write" } else { "files.write" }]).await?;
        let db = context.db()?;
        let bucket_doc = bucket(&db, &bucket_id).await?;
        if !key.is_empty() {
            get_object(&db, &bucket_doc, &key).await?;
        }
        return Ok(Response::with_body(StatusCode::OK, "", Bytes::new()));
    }

    // Batch DeleteObjects (`POST /v1/s3/<bucket>?delete`)
    if method == "POST" && key.is_empty() && has_query(&context.request, "delete") {
        let actor = authorize(context, &["files.write"]).await?;
        let db = context.db()?;
        let bucket_doc = bucket(&db, &bucket_id).await?;
        let storage = device::files(&context.project.id)?;
        let delete_req = DeleteObjects::parse(&request_body(&context.request)?)?;
        let collection = schema::bucket_collection(&sequence_text(&bucket_doc));

        let mut deleted = Vec::new();
        for object_key in delete_req.keys {
            let lock_key = object_lock_key(&context.project.id, bucket_doc.id(), &object_key);
            let file = with_lock(&context.state, &lock_key, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
                let Some(file) = find_object(&db, &bucket_doc, &object_key).await? else {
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
                enqueue_audit(context, &actor, "file.delete", &file, "file");
                push_batch_file_event(context, &bucket_doc, &file, "delete");
            }
            deleted.push(object_key);
        }

        return Ok(send_xml(xml::delete_objects(&deleted, delete_req.quiet), StatusCode::OK));
    }

    // CreateMultipartUpload (`POST /v1/s3/<bucket>/<key>?uploads`)
    if method == "POST" && !key.is_empty() && has_query(&context.request, "uploads") {
        authorize(context, &["files.write"]).await?;
        if is_folder_marker(&key) {
            return Ok(base::send_error(
                "NotImplemented",
                "S3 folders are not supported by Appwrite Storage.",
                context.request.uri(),
                StatusCode::NOT_IMPLEMENTED,
            ));
        }
        let db = context.db()?;
        let bucket_doc = bucket(&db, &bucket_id).await?;
        let storage = device::files(&context.project.id)?;
        let mut raw_id = [0u8; 16];
        let _ = getrandom::fill(&mut raw_id);
        let upload_id = hex::encode(raw_id);
        let ct = context.request.header_line_or("content-type", "application/octet-stream");
        let meta = request_object_metadata(&context.request);
        create_multipart_upload(context, &db, &storage, &bucket_doc, &key, &upload_id, &ct, meta).await?;
        return Ok(send_xml(xml::initiate_multipart(&bucket_id, &key, &upload_id), StatusCode::OK));
    }

    // UploadPart / UploadPartCopy (`PUT /v1/s3/<bucket>/<key>?uploadId=...&partNumber=...`)
    let upload_id = query(&context.request, "uploadId", "");
    let part_number_str = query(&context.request, "partNumber", "");
    if method == "PUT" && !key.is_empty() && !upload_id.is_empty() && !part_number_str.is_empty() {
        authorize(context, &["files.write"]).await?;
        let db = context.db()?;
        let bucket_doc = bucket(&db, &bucket_id).await?;
        let storage = device::files(&context.project.id)?;
        let part_number = part_number_str.parse::<i64>().unwrap_or(0);

        let copy_source = context.request.header_line_or("x-amz-copy-source", "");
        let (body, verified_sha256) = if !copy_source.is_empty() {
            authorize(context, &["files.read"]).await?;
            let decoded = auth::rawurldecode_str(copy_source.trim_start_matches('/'));
            let (source_bucket_id, source_key) = decoded.split_once('/').unwrap_or((decoded.as_str(), ""));
            let source_bucket = bucket(&db, source_bucket_id).await?;
            let source_file = get_object(&db, &source_bucket, source_key).await?;
            validate_copy_size(context, &bucket_doc, &source_file)?;
            let source_path = source_file.string_or_empty(file_attr::PATH);

            let copy_range = context.request.header_line_or("x-amz-copy-source-range", "");
            let copied = if let Some((start, end)) = parse_copy_source_range(&copy_range) {
                let source_size = int_attr(&source_file, file_attr::SIZE_ORIGINAL, 0);
                if start > end || start >= source_size {
                    return Err(S3Error::Appwrite(Error::new(ErrorType::StorageInvalidRange)));
                }
                let clamped_end = end.min(source_size - 1);
                storage
                    .read(&source_path, start as u64, Some((clamped_end - start + 1) as u64), None, None)
                    .await?
                    .bytes()
                    .await?
            } else {
                storage.read(&source_path, 0, None, None, None).await?.bytes().await?
            };
            (copied, None)
        } else {
            request_body_with_sha256(context)?
        };

        let (etag, checksum) = hash_part_digests(&body, verified_sha256).await?;
        let mp_lock = multipart_lock_key(&context.project.id, &upload_id);
        with_lock(&context.state, &mp_lock, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
            let upload = multipart_upload_for_bucket(context, &upload_id, &bucket_id, &key).await?;
            upload_multipart_part(context, &storage, &bucket_doc, upload, part_number, body, &etag, &checksum).await?;
            Ok(())
        })
        .await?;

        if !copy_source.is_empty() {
            return Ok(send_xml(xml::copy_part(&etag, None), StatusCode::OK));
        }
        let mut response = Response::with_body(StatusCode::OK, "", Bytes::new());
        response.add_header("ETag", format!("\"{etag}\""));
        return Ok(response);
    }

    // CompleteMultipartUpload (`POST /v1/s3/<bucket>/<key>?uploadId=...`)
    if method == "POST" && !key.is_empty() && !upload_id.is_empty() {
        let actor = authorize(context, &["files.write"]).await?;
        let db = context.db()?;
        let bucket_doc = bucket(&db, &bucket_id).await?;
        let storage = device::files(&context.project.id)?;
        let selected = CompleteMultipartUpload::parts(&request_body(&context.request)?)?;
        let upload = multipart_upload_for_bucket(context, &upload_id, &bucket_id, &key).await?;
        let (file, event) = complete_multipart_upload(context, &db, &storage, &bucket_doc, upload, selected).await?;
        if event != Some("create") {
            enqueue_file_cache_delete(context, &bucket_doc, &file);
        }
        if let Some(ev) = event {
            queue_file_event(context, &bucket_doc, &file, ev);
            enqueue_audit(context, &actor, &format!("file.{ev}"), &file, "file");
        }
        return Ok(send_xml(
            xml::complete_multipart(&bucket_id, &key, &file.string_or_empty(file_attr::SIGNATURE)),
            StatusCode::OK,
        ));
    }

    // CreateBucket (`PUT /v1/s3/<bucket>`)
    if key.is_empty() {
        let actor = authorize(context, &["buckets.write"]).await?;
        let db = context.db()?;
        create_bucket(context, &db, &bucket_id).await?;
        let bucket_doc = bucket(&db, &bucket_id).await?;
        queue_bucket_event(context, &bucket_doc, "create");
        enqueue_audit(context, &actor, "bucket.create", &bucket_doc, "bucket");
        return Ok(Response::with_body(StatusCode::OK, "", Bytes::new()));
    }

    // PutObject / CopyObject / Folder marker
    let actor = authorize(context, &["files.write"]).await?;
    let db = context.db()?;
    let bucket_doc = bucket(&db, &bucket_id).await?;
    let storage = device::files(&context.project.id)?;

    if is_folder_marker(&key) {
        if !context.request.header_line_or("x-amz-copy-source", "").is_empty() {
            return Ok(base::send_error(
                "NotImplemented",
                "Copying to an S3 folder marker is not supported.",
                context.request.uri(),
                StatusCode::NOT_IMPLEMENTED,
            ));
        }
        object_path(&format!("{key}.folder"))?;
        return Ok(Response::with_body(StatusCode::OK, "", Bytes::new()));
    }

    let copy_source = context.request.header_line_or("x-amz-copy-source", "");
    if !copy_source.is_empty() {
        authorize(context, &["files.read"]).await?;
        let decoded = auth::rawurldecode_str(copy_source.trim_start_matches('/'));
        let (source_bucket_id, source_key) = decoded.split_once('/').unwrap_or((decoded.as_str(), ""));
        let source_bucket = bucket(&db, source_bucket_id).await?;
        let source_file = get_object(&db, &source_bucket, source_key).await?;
        validate_copy_size(context, &bucket_doc, &source_file)?;
        let replace_metadata =
            context.request.header_line_or("x-amz-metadata-directive", "").eq_ignore_ascii_case("REPLACE");
        let request_metadata =
            if replace_metadata { request_object_metadata(&context.request) } else { serde_json::Map::new() };
        let same_object = source_bucket.id() == bucket_doc.id() && source_key == key;
        let (file, ev) = copy_object_locked(
            context,
            &db,
            &storage,
            &bucket_doc,
            &key,
            &source_file,
            same_object,
            replace_metadata,
            request_metadata,
        )
        .await?;
        if ev == "update" {
            enqueue_file_cache_delete(context, &bucket_doc, &file);
        }
        queue_file_event(context, &bucket_doc, &file, ev);
        enqueue_audit(context, &actor, &format!("file.{ev}"), &file, "file");
        let updated = file
            .get("$updatedAt")
            .map(utopia_database::value::to_text)
            .filter(|s| !s.is_empty())
            .or_else(|| file.get("$createdAt").map(utopia_database::value::to_text).filter(|s| !s.is_empty()));
        return Ok(send_xml(
            xml::copy_object(&file.string_or_empty(file_attr::SIGNATURE), updated.as_deref()),
            StatusCode::OK,
        ));
    }

    let (body, verified_sha256) = request_body_with_sha256(context)?;
    let ct = context.request.header_line_or("content-type", "application/octet-stream");
    let meta = request_object_metadata(&context.request);
    let (file, ev) =
        put_object_locked(context, &db, &storage, &bucket_doc, &key, body, verified_sha256, &ct, meta).await?;
    if ev == "update" {
        enqueue_file_cache_delete(context, &bucket_doc, &file);
    }
    queue_file_event(context, &bucket_doc, &file, ev);
    enqueue_audit(context, &actor, &format!("file.{ev}"), &file, "file");

    let mut response = Response::with_body(StatusCode::OK, "", Bytes::new());
    response.add_header("ETag", format!("\"{}\"", file.string_or_empty(file_attr::SIGNATURE)));
    Ok(response)
}

fn parse_copy_source_range(header: &str) -> Option<(i64, i64)> {
    let rest = header.strip_prefix("bytes=")?;
    let (start, end) = rest.split_once('-')?;
    if start.is_empty()
        || end.is_empty()
        || !start.bytes().all(|b| b.is_ascii_digit())
        || !end.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some((start.parse().ok()?, end.parse().ok()?))
}
