//! `POST /v1/storage/buckets/:bucketId/files`:
//! `Modules/Storage/Http/Buckets/Files/Create.php`.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use http::StatusCode;
use indexmap::IndexMap;
use md5::{Digest, Md5};
use serde_json::{Map, Value as Json};
use utopia_async::io::{AsyncReadExt, AsyncWriteExt};
use utopia_cache::redis;
use utopia_compression::{Algorithm, Gzip, Zstd};
use utopia_database::validator::authorization::Input as AuthInput;
use utopia_database::validator::permissions::Permissions;
use utopia_database::value::{list, to_text};
use utopia_database::{Database, Document, Permission, PermissionType, Role, Value};
use utopia_http::Response;
use utopia_lock::{Distributed, Error as LockError, Lock, Wait};
use utopia_storage::validator::{FileExt, FileSize};
use utopia_storage::{Body, Cipher, Device, DeviceType, Metadata, Part, Sink};
use utopia_validators::object::{Input, Nullable, Text, Type, Validator, Verdict};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::event::BucketContext;
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::{CustomId, uid};
use appwrite_core::{Error, ErrorType, Result};

use super::contents;
use crate::{CREATE_LIMITS, FILES_WRITE, device, formats, model};

/// `APP_LIMIT_ARRAY_PARAMS_SIZE`.
const PERMISSIONS_LENGTH: i64 = 100;

/// `APP_LIMIT_UPLOAD_CHUNK_SIZE`: 5 MiB.
const UPLOAD_CHUNK_SIZE: i64 = 5 * 1024 * 1024;

/// `APP_STORAGE_UPLOAD_RETENTION`: 7 days in seconds.
const UPLOAD_RETENTION_SECONDS: i64 = 60 * 60 * 24 * 7;

/// `APP_LIMIT_ANTIVIRUS`: 20 MB.
const ANTIVIRUS_LIMIT: i64 = 20_000_000;

/// Lease for the per-file upload lock, in seconds (`Create::LOCK_TTL`).
const LOCK_TTL_SECONDS: i64 = 600;

/// Maximum wait for the per-file upload lock (`timeout: 120.0`).
const LOCK_WAIT_SECONDS: u64 = 120;

/// Metadata key recording which user started a chunked upload (`Create::UPLOADER_ID`).
const UPLOADER_ID: &str = "uploaderId";

/// `Folder::MAX_LENGTH`.
const FOLDER_MAX_LENGTH: usize = 2048;

/// `Create::METADATA_MIME_TYPES`.
const METADATA_MIME_TYPES: &[&str] =
    &["image/jpeg", "image/png", "image/webp", "image/heic", "image/heif", "image/avif", "image/gif", "image/tiff"];

/// Allowed permissions of `new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE, [Read, Update, Delete, Write])`.
const ALLOWED_PERMISSIONS: [PermissionType; 4] =
    [PermissionType::Read, PermissionType::Update, PermissionType::Delete, PermissionType::Write];

/// What `Permission::aggregate()` expands `write` into (`Files/Create.php`).
const AGGREGATED_PERMISSIONS: [PermissionType; 3] =
    [PermissionType::Read, PermissionType::Update, PermissionType::Delete];

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    appwrite_core::param!("fileId", params::CustomId, "File ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    appwrite_core::param!("file", crate::contract::Field::File, "Binary file. Appwrite SDKs provide helpers to handle file input. [Learn about file input](https://appwrite.io/docs/products/storage/upload-download#input-file)."),
    appwrite_core::param!("permissions", crate::contract::Field::FilePermissions, "An array of permission strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    appwrite_core::param!("folder", crate::contract::Field::Folder, "Virtual folder to place the file in, for example \"photos/2026\". Nest folders with `/`. Defaults to the bucket root."),
} }

const SDK: params::Contract = params::Contract {
    method_type: Some("upload"),
    ..crate::contract::files(
        "Create file",
        "Create a new file. Before using this route, you should create a new bucket resource using either a [server integration](https://appwrite.io/docs/server/storage#storageCreateBucket) API or directly from your Appwrite console.\n\nLarger files should be uploaded using multiple requests with the [content-range](https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Content-Range) header to send a partial request with a maximum supported chunk of `5MB`. The `content-range` header values should always be in bytes.\n\nWhen the first request is sent, the server will return the **File** object, and the subsequent part request must include the file's **id** in `x-appwrite-id` header to allow the server to know that the partial upload is for the existing file and not for a new one.\n\nIf you're creating a new file using one of the Appwrite SDKs, all the chunking logic will be managed by the SDK internally.\n",
        Params::FIELDS,
        &[(201, "file")],
    )
};

pub const ROUTE: Route = route!(
    POST "/v1/storage/buckets/:bucketId/files",
    name: "createFile",
    scopes: FILES_WRITE,
    event: Some("buckets.[bucketId].files.[fileId].create"),
    audit: ("file.create", "file/{response.$id}"),
    abuse: CREATE_LIMITS,
    usage: "bucket/{request.bucketId}/file/{response.$id}",
    contract: SDK,
    action: action
);

/// `new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE, [Read, Update, Delete, Write])`.
struct CreatePermissionsParam(Permissions);

impl CreatePermissionsParam {
    fn new() -> Self {
        CreatePermissionsParam(Permissions::new(PERMISSIONS_LENGTH, &ALLOWED_PERMISSIONS))
    }
}

impl Validator for CreatePermissionsParam {
    fn description(&self) -> String {
        self.0.description()
    }

    fn is_valid(&self, value: &Json) -> bool {
        self.0.is_valid(&Value::from_json(value))
    }

    fn validate(&self, value: Input<'_>) -> std::result::Result<Verdict, utopia_validators::object::Error> {
        Ok(Verdict::of(match value {
            Input::Json(v) => self.is_valid(v),
            Input::Value(z) => z.try_to_json().is_some_and(|v| self.is_valid(&v)),
        }))
    }

    fn is_array(&self) -> bool {
        true
    }

    fn kind(&self) -> Type {
        Type::Array
    }
}

/// `Appwrite\Utopia\Database\Validator\Folder`.
struct Folder;

impl Folder {
    fn normalize(value: &str) -> String {
        if value.is_empty() {
            return String::new();
        }
        if value.ends_with('/') { value.to_owned() } else { format!("{value}/") }
    }
}

impl Validator for Folder {
    fn description(&self) -> String {
        format!(
            "Folder must be `/`-separated segments without empty, `.`, or `..` segments, must not start with `/`, must not contain control characters, and must be at most {FOLDER_MAX_LENGTH} characters long including the trailing slash."
        )
    }

    fn is_valid(&self, value: &Json) -> bool {
        let Some(raw) = value.as_str() else { return false };
        if raw.is_empty() {
            return true;
        }
        if Self::normalize(raw).len() > FOLDER_MAX_LENGTH {
            return false;
        }
        if raw.bytes().any(|b| b < 32 || b == 127) {
            return false;
        }
        let trimmed = raw.strip_suffix('/').unwrap_or(raw);
        if trimmed.is_empty() {
            return false;
        }
        trimmed.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
    }

    fn kind(&self) -> Type {
        Type::String
    }
}

/// `Appwrite\Utopia\Database\Validator\Filename(0, 0)`: any string without ASCII control chars.
struct UnrestrictedFilename;

impl Validator for UnrestrictedFilename {
    fn description(&self) -> String {
        let mut text = Text::new(0);
        text.min = 0;
        format!("{} and must not contain control characters", text.description())
    }

    fn is_valid(&self, value: &Json) -> bool {
        let Some(text) = value.as_str() else { return false };
        text.bytes().all(|b| b >= 32 && b != 127)
    }

    fn kind(&self) -> Type {
        Type::String
    }
}

/// `POST /v1/storage/buckets/:bucketId/files`: uploads a file (single-shot or chunked).
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let raw_file_id = context.required_str("fileId", &CustomId)?;
    let permissions = match context.optional("permissions", Json::Null, &Nullable(CreatePermissionsParam::new()))? {
        Json::Array(items) => {
            Some(items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect::<Vec<String>>())
        }
        _ => None,
    };
    let raw_folder = context.optional_str("folder", "", &Folder)?.unwrap_or_default();

    let db = context.db()?;
    let bucket = db.authorization().skip(db.get_document("buckets", &bucket_id, Vec::new(), false)).await?;
    let enabled = bucket.get("enabled").is_some_and(Value::truthy);
    if bucket.is_empty() || (!enabled && !context.is_key() && !context.is_privileged()) {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    appwrite_core::platform::remember(&context.project.id, "buckets", &bucket);

    let create_perms = bucket.permissions_by_type(PermissionType::Create).unwrap_or_default();
    if !utopia_database::Authorization::is_valid(
        &context.authorization,
        &AuthInput::new(PermissionType::Create, create_perms),
    ) {
        return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
    }

    let user_id = context.user.as_ref().map(|u| u.id.as_str()).unwrap_or_default().to_owned();
    let permissions = resolve_permissions(context, permissions, &user_id)?;

    let storage_limit = utopia_system::env("_APP_STORAGE_LIMIT").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let bucket_max = contents::int(&bucket, "maximumFileSize", 0);
    let plan_file_size =
        context.state.hooks.plan(context).and_then(|plan| plan.get("fileSize").and_then(Json::as_i64)).unwrap_or(0);
    let maximum_file_size = if bucket_max != 0 {
        bucket_max
    } else if plan_file_size == 0 {
        storage_limit
    } else {
        (plan_file_size.saturating_mul(1_000_000)).min(storage_limit)
    };
    if maximum_file_size > storage_limit {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            "Maximum bucket file size is larger than _APP_STORAGE_LIMIT",
        ));
    }

    // GraphQL multipart spec adds files with index keys (`0`).
    let uploaded = context
        .request
        .files("file")
        .or_else(|| context.request.files("0"))
        .filter(|v| !php_std::value::empty(v))
        .cloned()
        .ok_or_else(|| Error::new(ErrorType::StorageFileEmpty))?;

    let (file_name, file_tmp_name, mut file_size) = extract_upload(&uploaded)?;

    let content_range_header = context.request.header_line("content-range").unwrap_or_default();
    let has_content_range = !content_range_header.is_empty() && content_range_header != "0";

    let mut file_id = if raw_file_id == "unique()" { appwrite_core::database::unique_id() } else { raw_file_id };
    let folder = Folder::normalize(&raw_folder);
    let mut chunk: i64 = 1;
    let mut chunks: i64 = 1;

    if has_content_range {
        let Some(range) = context.request.content_range() else {
            return Err(Error::new(ErrorType::StorageInvalidContentRange));
        };
        let (Some(range_end), Some(range_size)) = (range.end, range.size) else {
            return Err(Error::new(ErrorType::StorageInvalidContentRange));
        };
        // Bounds past PHP_INT_MAX saturate to it in `content_range()`, and `end + 1` must stay an i64.
        if range_size == i64::MAX || range_end > range_size {
            return Err(Error::new(ErrorType::StorageInvalidContentRange));
        }
        file_size = Some(range_size);
        if let Some(header_id) = context.request.header_line("x-appwrite-id").filter(|v| !v.is_empty()) {
            file_id = header_id;
        }
        if !Validator::is_valid(&uid(), &Json::String(file_id.clone())) {
            return Err(Error::new(ErrorType::StorageInvalidAppwriteId));
        }
        chunks = if range_size <= 0 { 0 } else { range_size.saturating_add(UPLOAD_CHUNK_SIZE - 1) / UPLOAD_CHUNK_SIZE };
        chunk = (range.start / UPLOAD_CHUNK_SIZE) + 1;
        if range.start >= range_size {
            return Err(Error::new(ErrorType::StorageInvalidContentRange));
        }
    }

    if !UnrestrictedFilename.is_valid(&Json::String(file_name.clone())) {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, UnrestrictedFilename.description()));
    }

    let allowed_extensions = bucket.strings("allowedFileExtensions");
    if !allowed_extensions.is_empty()
        && !FileExt::new(allowed_extensions.iter().cloned()).is_valid(&Json::String(file_name.clone()))
    {
        return Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, "File extension not allowed"));
    }

    let tmp_meta =
        utopia_async::fs::metadata(&file_tmp_name).await.map_err(|_| Error::new(ErrorType::StorageInvalidFile))?;
    if !tmp_meta.is_file() {
        return Err(Error::new(ErrorType::StorageInvalidFile));
    }

    let mut file_size = file_size.unwrap_or(tmp_meta.len() as i64);
    if !FileSize::new(maximum_file_size).is_valid(&Json::from(file_size)) {
        return Err(Error::with_message(ErrorType::StorageInvalidFileSize, "File size not allowed"));
    }

    let storage = device::files(&context.project.id).map_err(contents::storage_error)?;
    let ext = path_extension(&file_name);
    let raw_path = storage.path(&format!("{file_id}.{ext}"));
    let path = insert_bucket_after_root(&raw_path, storage.root(), bucket.id());

    let content_type = sniff_file_mime(&file_tmp_name).await.map_err(|e| Error::internal(e.to_string()))?;

    let mut meta = Map::new();
    meta.insert("content_type".to_owned(), Json::String(content_type.clone()));
    if bucket_bool(&bucket, "encryption", true) {
        meta.insert("encryption".to_owned(), create_encryption_envelope(context)?);
    }

    // Past this point the lock, storage device and database may be mutated: never fall back to PHP.
    context.commit();

    let lock_key = format!("storage:file:{}:{}:{}", context.project.id, bucket.id(), file_id);
    let lock = Distributed::new(context.state.lock.redis().clone(), lock_key, LOCK_TTL_SECONDS);
    let acquired = lock
        .acquire(Wait::For(Duration::from_secs(LOCK_WAIT_SECONDS)))
        .await
        .map_err(|e| map_lock_error(context, e))?;
    if !acquired {
        context.response_headers.push(("Retry-After", "5".to_owned()));
        return Err(Error::with_message(ErrorType::GeneralRateLimitExceeded, "File upload is busy. Try again."));
    }

    let result = run_upload(
        context,
        &db,
        &bucket,
        storage,
        &lock,
        UploadArgs {
            file_id: &file_id,
            file_name: &file_name,
            file_tmp_name: &file_tmp_name,
            folder: &folder,
            path: &path,
            content_type: &content_type,
            permissions: &permissions,
            user_id: &user_id,
            has_content_range,
            chunk,
            chunks: &mut chunks,
            file_size: &mut file_size,
            meta: &mut meta,
        },
    )
    .await;

    if let Err(e) = lock.release().await {
        tracing::warn!(error = %e, "storage upload lock release failed");
    }

    result
}

struct UploadArgs<'a> {
    file_id: &'a str,
    file_name: &'a str,
    file_tmp_name: &'a str,
    folder: &'a str,
    path: &'a str,
    content_type: &'a str,
    permissions: &'a [String],
    user_id: &'a str,
    has_content_range: bool,
    chunk: i64,
    chunks: &'a mut i64,
    file_size: &'a mut i64,
    meta: &'a mut Map<String, Json>,
}

async fn run_upload(
    context: &mut Context,
    db: &Database,
    bucket: &Document,
    storage: Arc<dyn Device>,
    lock: &Distributed,
    args: UploadArgs<'_>,
) -> Result<Response> {
    let collection = format!("bucket_{}", sequence_text(bucket));
    let mut created_in_request = false;

    // -- prepareUpload ------------------------------------------------------
    let existing = db.authorization().skip(db.get_document(&collection, args.file_id, Vec::new(), false)).await?;
    if !existing.is_empty() {
        *args.chunks = contents::int(&existing, "chunksTotal", 1);
        let uploaded = contents::int(&existing, "chunksUploaded", 0);
        *args.meta = doc_metadata(&existing);

        if uploaded == *args.chunks && !args.has_content_range {
            return Err(Error::new(ErrorType::StorageFileAlreadyExists));
        }

        assert_resume_allowed(bucket, &existing, context, args.user_id)?;

        if contents::int(&existing, "sizeOriginal", 0) != *args.file_size {
            return Err(Error::new(ErrorType::StorageInvalidContentRange));
        }

        if uploaded == *args.chunks {
            context.events.event = Some(String::new());
            return Ok(model::respond(model::file(&existing)));
        }
    } else {
        let mut device_meta = to_device_metadata(args.meta);
        let ct = args.meta.get("content_type").and_then(Json::as_str).unwrap_or_default().to_owned();
        storage.prepare(args.path, &ct, *args.chunks, &mut device_meta).await.map_err(contents::storage_error)?;
        apply_device_metadata(args.meta, &device_meta);

        if args.has_content_range {
            let mut pending_meta = args.meta.clone();
            pending_meta.insert(UPLOADER_ID.to_owned(), Json::String(args.user_id.to_owned()));
            let mut doc = Document::empty();
            doc.put("$id", Value::from(args.file_id));
            doc.put("$permissions", list(args.permissions.iter().map(|p| Value::from(p.as_str()))));
            doc.put("bucketId", Value::from(bucket.id()));
            doc.put("bucketInternalId", Value::from(sequence_text(bucket).as_str()));
            doc.put("name", Value::from(args.file_name));
            doc.put("folder", Value::from(args.folder));
            doc.put("path", Value::from(args.path));
            doc.put("signature", Value::from(""));
            doc.put("mimeType", Value::from(""));
            doc.put("sizeOriginal", Value::from(*args.file_size));
            doc.put("sizeActual", Value::from(0i64));
            doc.put("algorithm", Value::from("none"));
            doc.put("comment", Value::from(""));
            doc.put("chunksTotal", Value::from(*args.chunks));
            doc.put("chunksUploaded", Value::from(0i64));
            doc.put("search", Value::from(format!("{} {}", args.file_id, args.file_name).as_str()));
            doc.put("metadata", Value::from_json(&Json::Object(pending_meta)));

            match db.create_document(&collection, doc).await {
                Ok(_) => created_in_request = true,
                Err(error) if error.is_a(utopia_database::error::Kind::Duplicate) => {
                    return Err(Error::new(ErrorType::StorageFileAlreadyExists));
                }
                Err(error) if error.is_a(utopia_database::error::Kind::NotFound) => {
                    return Err(Error::new(ErrorType::StorageBucketNotFound));
                }
                Err(error) => return Err(error.into()),
            }

            // Best-effort tracking of pending chunked uploads (`Uploads::track`).
            track_pending_upload(context, bucket.id()).await;
        }
    }

    // Out-of-order uploads take the type from the first chunk, whenever it arrives.
    if args.chunk == 1 {
        args.meta.insert("content_type".to_owned(), Json::String(args.content_type.to_owned()));
    }

    // Restart the lease so the transfer gets the full window.
    if !lock.refresh().await.map_err(|e| map_lock_error(context, e))? {
        context.response_headers.push(("Retry-After", "5".to_owned()));
        return Err(Error::with_message(ErrorType::GeneralRateLimitExceeded, "File upload is busy. Try again."));
    }

    let raw_bytes = utopia_async::fs::read(args.file_tmp_name).await.map_err(|e| Error::internal(e.to_string()))?;
    let upload_bytes = if let Some(envelope) = args.meta.get("encryption").filter(|v| !v.is_null()).cloned() {
        let cipher = unwrap_encryption_envelope(context, &envelope)?;
        encrypt_chunk(&cipher, &raw_bytes, args.chunk, *args.chunks, args.meta)?
    } else {
        raw_bytes
    };

    let mut device_meta = to_device_metadata(args.meta);
    let ct = args.meta.get("content_type").and_then(Json::as_str).unwrap_or_default().to_owned();
    let chunks_uploaded = storage
        .upload(Body::from(upload_bytes), args.path, &ct, args.chunk, *args.chunks, &mut device_meta)
        .await
        .map_err(contents::storage_error)?;
    apply_device_metadata(args.meta, &device_meta);

    // Never record completion under a lapsed lease.
    if !lock.is_held().await.map_err(|e| map_lock_error(context, e))? {
        context.response_headers.push(("Retry-After", "5".to_owned()));
        return Err(Error::with_message(ErrorType::GeneralRateLimitExceeded, "File upload is busy. Try again."));
    }

    // -- finalizeUpload -----------------------------------------------------
    let existing = db.authorization().skip(db.get_document(&collection, args.file_id, Vec::new(), false)).await?;
    let mut uploaded: i64 = 0;

    if !existing.is_empty() {
        *args.chunks = contents::int(&existing, "chunksTotal", 1);
        uploaded = contents::int(&existing, "chunksUploaded", 0);
        let stored_meta = doc_metadata(&existing);
        *args.meta = merge_upload_metadata(&stored_meta, args.meta);

        if uploaded == *args.chunks && !args.has_content_range {
            return Err(Error::new(ErrorType::StorageFileAlreadyExists));
        }

        if !created_in_request {
            assert_resume_allowed(bucket, &existing, context, args.user_id)?;
        }

        if uploaded == *args.chunks {
            context.events.event = Some(String::new());
            return Ok(model::respond(model::file(&existing)));
        }
    }

    if chunks_uploaded <= 0 {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed uploading file"));
    }

    let part_count = args.meta.get("parts").and_then(Json::as_object).map(|m| m.len() as i64);
    let chunks_uploaded = uploaded.max(part_count.unwrap_or(chunks_uploaded));

    let file = if chunks_uploaded == *args.chunks && uploaded < *args.chunks {
        let mut device_meta = to_device_metadata(args.meta);
        storage.finalize(args.path, *args.chunks, &mut device_meta).await.map_err(contents::storage_error)?;
        apply_device_metadata(args.meta, &device_meta);

        let info = storage.file_info(args.path).await.map_err(contents::storage_error)?;

        let mut cipher = match args.meta.get("encryption").filter(|v| !v.is_null()) {
            Some(envelope) => Some(unwrap_encryption_envelope(context, envelope)?),
            None => None,
        };

        let expected_size = match &cipher {
            None => *args.file_size,
            Some(_) => Cipher::size(*args.file_size),
        };
        if args.has_content_range && (info.size as i64) != expected_size {
            cleanup_rejected_file(db, &storage, &collection, args.file_id, args.path, !existing.is_empty()).await?;
            return Err(Error::new(ErrorType::StorageInvalidContentRange));
        }

        // Antivirus scan (local device only, matching PHP).
        if utopia_system::env("_APP_STORAGE_ANTIVIRUS").as_deref() == Some("enabled")
            && bucket_bool(bucket, "antivirus", true)
            && *args.file_size <= ANTIVIRUS_LIMIT
            && storage.kind() == DeviceType::Local
        {
            let scan_bytes = match &cipher {
                None => utopia_async::fs::read(args.path).await.map_err(|e| Error::internal(e.to_string()))?,
                Some(cipher) => {
                    let stored = storage
                        .read(args.path, 0, None, None, None)
                        .await
                        .map_err(contents::storage_error)?
                        .bytes()
                        .await
                        .map_err(|e| Error::internal(e.to_string()))?;
                    cipher.decrypt(&stored, 0, true).map_err(contents::storage_error)?
                }
            };
            let host = utopia_system::env_or("_APP_STORAGE_ANTIVIRUS_HOST", "clamav");
            let port =
                utopia_system::env("_APP_STORAGE_ANTIVIRUS_PORT").and_then(|v| v.parse::<u16>().ok()).unwrap_or(3310);
            match scan_clamav(&host, port, &scan_bytes).await {
                ScanOutcome::Clean => {}
                ScanOutcome::Infected => {
                    cleanup_rejected_file(db, &storage, &collection, args.file_id, args.path, !existing.is_empty())
                        .await?;
                    return Err(Error::new(ErrorType::StorageInvalidFile));
                }
                ScanOutcome::Failed(reply) => {
                    cleanup_rejected_file(db, &storage, &collection, args.file_id, args.path, !existing.is_empty())
                        .await?;
                    return Err(Error::with_message(
                        ErrorType::GeneralServerError,
                        format!("Unable to scan the uploaded file: {reply}"),
                    ));
                }
            }
        }

        // MIME resolution & signature validation.
        let meta_ct = args.meta.get("content_type").and_then(Json::as_str).unwrap_or_default();
        let mut mime_type = if cipher.is_none() {
            if !meta_ct.is_empty() {
                meta_ct.to_owned()
            } else if let Some(info_mime) = info.mime_type.as_deref().filter(|m| !m.is_empty()) {
                info_mime.to_owned()
            } else {
                storage.file_mime_type(args.path).await.map_err(contents::storage_error)?
            }
        } else {
            meta_ct.to_owned()
        };

        let ext_lower = path_extension(args.file_name).to_ascii_lowercase();
        let allowed_extensions = bucket.strings("allowedFileExtensions");
        if !allowed_extensions.is_empty() && formats::signature_mimes(&ext_lower).is_some() {
            let allowed_mimes: Vec<&str> = allowed_extensions
                .iter()
                .filter_map(|e| {
                    let clean = e.trim().trim_start_matches('.').to_ascii_lowercase();
                    formats::signature_mimes(&clean)
                })
                .flatten()
                .copied()
                .collect();
            if !allowed_mimes.contains(&mime_type.as_str()) {
                cleanup_rejected_file(db, &storage, &collection, args.file_id, args.path, !existing.is_empty()).await?;
                return Err(Error::with_message(
                    ErrorType::StorageFileTypeUnsupported,
                    "File content type not allowed",
                ));
            }
        }

        if formats::AMBIGUOUS.contains(&mime_type.as_str())
            && let Some(mapped) = formats::extension_mime(&ext_lower)
        {
            mime_type = mapped.to_owned();
        }

        let mut file_hash = match &cipher {
            None => match info.etag {
                Some(etag) => etag,
                None => storage.file_hash(args.path).await.map_err(contents::storage_error)?,
            },
            Some(c) if *args.chunks > 1 && storage.kind() == DeviceType::Local => {
                stream_decrypted_md5(c, storage.as_ref(), args.path, *args.file_size).await?
            }
            Some(_) => digests_signature(args.meta),
        };

        let mut algorithm = bucket.string_or_empty("compression");
        if algorithm.is_empty() {
            algorithm = "none".to_owned();
        }
        if *args.file_size > contents::READ_BUFFER {
            algorithm = "none".to_owned();
        }
        let strip = bucket_bool(bucket, "stripMetadata", false)
            && *args.file_size <= contents::READ_BUFFER
            && METADATA_MIME_TYPES.contains(&mime_type.as_str());
        let encrypt_now =
            cipher.is_none() && bucket_bool(bucket, "encryption", true) && *args.file_size <= contents::READ_BUFFER;

        let mut written_size: Option<i64> = None;
        if strip || algorithm != "none" || encrypt_now {
            let stored = storage
                .read(args.path, 0, None, None, None)
                .await
                .map_err(contents::storage_error)?
                .bytes()
                .await
                .map_err(|e| Error::internal(e.to_string()))?;
            let mut data = match &cipher {
                Some(c) => c.decrypt(&stored, 0, true).map_err(contents::storage_error)?,
                None => stored.to_vec(),
            };

            if strip {
                match utopia_image::strip_metadata(&data) {
                    Ok(stripped) => {
                        *args.file_size = stripped.len() as i64;
                        file_hash = md5_hex(&stripped);
                        data = stripped;
                    }
                    Err(e) => {
                        tracing::warn!(path = args.path, error = %e, "Image metadata was not removed");
                    }
                }
            }

            data = match algorithm.as_str() {
                "none" => data,
                "zstd" => Zstd::new().compress(&data).map_err(|e| Error::internal(e.to_string()))?,
                _ => Gzip::new().compress(&data).map_err(|e| Error::internal(e.to_string()))?,
            };

            if encrypt_now {
                let envelope = create_encryption_envelope(context)?;
                cipher = Some(unwrap_encryption_envelope(context, &envelope)?);
                args.meta.insert("encryption".to_owned(), envelope);
            }

            if let Some(c) = &cipher {
                data = c.encrypt(&data, 0, true).map_err(contents::storage_error)?;
            }

            let len = data.len() as i64;
            storage.write(args.path, Body::from(data), &mime_type).await.map_err(contents::storage_error)?;
            written_size = Some(len);
        }

        let size_actual = written_size.unwrap_or(info.size as i64);
        let (openssl_version, openssl_cipher) = match (&cipher, args.meta.get("encryption")) {
            (Some(_), Some(env)) => {
                let ver = env.get("version").and_then(Json::as_str).map(str::to_owned);
                (ver, Some(Cipher::NAME.to_owned()))
            }
            _ => (None, None),
        };

        if existing.is_empty() {
            let mut stored_meta = args.meta.clone();
            stored_meta.insert(UPLOADER_ID.to_owned(), Json::String(args.user_id.to_owned()));
            let mut doc = Document::empty();
            doc.put("$id", Value::from(args.file_id));
            doc.put("$permissions", list(args.permissions.iter().map(|p| Value::from(p.as_str()))));
            doc.put("bucketId", Value::from(bucket.id()));
            doc.put("bucketInternalId", Value::from(sequence_text(bucket).as_str()));
            doc.put("name", Value::from(args.file_name));
            doc.put("folder", Value::from(args.folder));
            doc.put("path", Value::from(args.path));
            doc.put("signature", Value::from(file_hash.as_str()));
            doc.put("mimeType", Value::from(mime_type.as_str()));
            doc.put("sizeOriginal", Value::from(*args.file_size));
            doc.put("sizeActual", Value::from(size_actual));
            doc.put("algorithm", Value::from(algorithm.as_str()));
            doc.put("comment", Value::from(""));
            doc.put("chunksTotal", Value::from(*args.chunks));
            doc.put("chunksUploaded", Value::from(chunks_uploaded));
            doc.put("openSSLVersion", openssl_version.as_deref().map(Value::from).unwrap_or(Value::Null));
            doc.put("openSSLCipher", openssl_cipher.as_deref().map(Value::from).unwrap_or(Value::Null));
            doc.put("openSSLTag", Value::Null);
            doc.put("openSSLIV", Value::Null);
            doc.put("search", Value::from(format!("{} {}", args.file_id, args.file_name).as_str()));
            doc.put("metadata", Value::from_json(&Json::Object(stored_meta)));

            match db.create_document(&collection, doc).await {
                Ok(created) => created,
                Err(error) if error.is_a(utopia_database::error::Kind::Duplicate) => {
                    return Err(Error::new(ErrorType::StorageFileAlreadyExists));
                }
                Err(error) if error.is_a(utopia_database::error::Kind::NotFound) => {
                    return Err(Error::new(ErrorType::StorageBucketNotFound));
                }
                Err(error) => return Err(error.into()),
            }
        } else {
            let mut updates = Document::empty();
            updates.put("signature", Value::from(file_hash.as_str()));
            updates.put("mimeType", Value::from(mime_type.as_str()));
            updates.put("sizeOriginal", Value::from(*args.file_size));
            updates.put("sizeActual", Value::from(size_actual));
            updates.put("algorithm", Value::from(algorithm.as_str()));
            updates.put("openSSLVersion", openssl_version.as_deref().map(Value::from).unwrap_or(Value::Null));
            updates.put("openSSLCipher", openssl_cipher.as_deref().map(Value::from).unwrap_or(Value::Null));
            updates.put("openSSLTag", Value::Null);
            updates.put("openSSLIV", Value::Null);
            updates.put("metadata", Value::from_json(&Json::Object(args.meta.clone())));
            updates.put("chunksUploaded", Value::from(chunks_uploaded));
            db.authorization().skip(db.update_document(&collection, args.file_id, updates)).await?
        }
    } else {
        let mut updates = Document::empty();
        updates.put("chunksUploaded", Value::from(chunks_uploaded));
        updates.put("metadata", Value::from_json(&Json::Object(args.meta.clone())));
        match db.authorization().skip(db.update_document(&collection, args.file_id, updates)).await {
            Ok(updated) => updated,
            Err(error) if error.is_a(utopia_database::error::Kind::NotFound) => {
                return Err(Error::new(ErrorType::StorageBucketNotFound));
            }
            Err(error) => return Err(error.into()),
        }
    };

    if chunks_uploaded == *args.chunks {
        context.events.params.push(("bucketId".to_owned(), bucket.id().to_owned()));
        context.events.params.push(("fileId".to_owned(), file.id().to_owned()));
        context.events.bucket = Some(Box::new(BucketContext {
            read: bucket.permissions_by_type(PermissionType::Read).unwrap_or_default(),
            file_security: bucket.get("fileSecurity").is_some_and(Value::truthy),
        }));
        Arc::clone(&context.state.hooks).file_created(context, &file);
    } else {
        context.events.event = Some(String::new());
    }

    let mut response = model::respond(model::file(&file));
    response.set_status(StatusCode::CREATED);
    Ok(response)
}

fn resolve_permissions(context: &Context, permissions: Option<Vec<String>>, user_id: &str) -> Result<Vec<String>> {
    let permissions = match permissions {
        Some(raw) => Permission::aggregate(&raw, &AGGREGATED_PERMISSIONS)?,
        None => {
            let mut defaults = Vec::new();
            if !user_id.is_empty() && !context.is_privileged() {
                for kind in AGGREGATED_PERMISSIONS {
                    defaults.push(Permission::new(kind, Role::user(user_id, "")).to_string());
                }
            }
            defaults
        }
    };

    if !context.is_key() && !context.is_privileged() {
        for kind in [PermissionType::Read, PermissionType::Create, PermissionType::Update, PermissionType::Delete] {
            for entry in &permissions {
                let parsed = Permission::parse(entry)?;
                if parsed.permission() != kind {
                    continue;
                }
                let role = parsed.role();
                let role = Role::new(role.name().clone(), role.identifier(), role.dimension()).to_string();
                if !context.authorization.has_role(&role) {
                    let roles: Vec<String> = context.authorization.roles().iter().map(to_text).collect();
                    return Err(Error::with_message(
                        ErrorType::UserUnauthorized,
                        format!("Permissions must be one of: ({})", roles.join(", ")),
                    ));
                }
            }
        }
    }

    Ok(permissions)
}

fn extract_upload(value: &Json) -> Result<(String, String, Option<i64>)> {
    let field = |key: &str| -> Option<&Json> {
        let v = value.get(key)?;
        match v {
            Json::Array(arr) => arr.first(),
            other => Some(other),
        }
    };
    let name = field("name").and_then(Json::as_str).unwrap_or_default().to_owned();
    let tmp_name = field("tmp_name").and_then(Json::as_str).unwrap_or_default().to_owned();
    let size = field("size").and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())));
    if tmp_name.is_empty() {
        return Err(Error::new(ErrorType::StorageInvalidFile));
    }
    Ok((name, tmp_name, size))
}

fn path_extension(filename: &str) -> &str {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    match base.rsplit_once('.') {
        Some((_, ext)) => ext,
        None => "",
    }
}

fn insert_bucket_after_root(path: &str, root: &str, bucket_id: &str) -> String {
    if root.is_empty() {
        return path.to_owned();
    }
    let replacement = format!("{root}/{bucket_id}");
    // Case-insensitive replacement matching PHP's `str_ireplace`.
    let path_lower = path.to_ascii_lowercase();
    let root_lower = root.to_ascii_lowercase();
    let mut out = String::with_capacity(path.len() + bucket_id.len() + 1);
    let mut rest_idx = 0;
    while let Some(pos) = path_lower[rest_idx..].find(&root_lower) {
        out.push_str(&path[rest_idx..rest_idx + pos]);
        out.push_str(&replacement);
        rest_idx += pos + root.len();
    }
    out.push_str(&path[rest_idx..]);
    out
}

async fn sniff_file_mime(path: &str) -> io::Result<String> {
    let mut file = utopia_async::fs::File::open(Path::new(path)).await?;
    let mut buf = Vec::with_capacity(utopia_storage::mime::SNIFF_LENGTH);
    (&mut file).take(utopia_storage::mime::SNIFF_LENGTH as u64).read_to_end(&mut buf).await?;
    if utopia_storage::mime::needs_full_json_sniff(&buf) {
        let extra = (utopia_storage::mime::JSON_SNIFF_LENGTH - buf.len()) as u64;
        (&mut file).take(extra).read_to_end(&mut buf).await?;
    }
    Ok(utopia_storage::mime::detect(&buf).to_owned())
}

fn bucket_bool(bucket: &Document, key: &str, default: bool) -> bool {
    match bucket.get(key) {
        None | Some(Value::Null) => default,
        Some(v) => v.truthy(),
    }
}

fn create_encryption_envelope(context: &Context) -> Result<Json> {
    let version = appwrite_core::crypto::key_version();
    let master = contents::master(context, &version);
    if master.is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("Encryption key is not configured. Please configure _APP_OPENSSL_KEY_V{version} in .env file."),
        ));
    }
    let wrapped = Cipher::generate().wrap(master.as_bytes()).map_err(contents::storage_error)?;
    Ok(serde_json::json!({
        "key": php_std::encoding::base64_encode(&wrapped),
        "version": version,
    }))
}

fn unwrap_encryption_envelope(context: &Context, envelope: &Json) -> Result<Cipher> {
    let text = |key: &str| match envelope.get(key) {
        Some(Json::String(s)) => s.clone(),
        Some(Json::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let version = text("version");
    let master = contents::master(context, &version);
    let wrapped = php_std::encoding::base64_decode(text("key").as_bytes(), true);
    if let Some(wrapped) = wrapped
        && !master.is_empty()
        && let Ok(cipher) = Cipher::unwrap(&wrapped, master.as_bytes())
    {
        return Ok(cipher);
    }
    Err(Error::with_message(
        ErrorType::GeneralServerError,
        format!("Unable to unwrap the file key. Please check _APP_OPENSSL_KEY_V{version} in .env file."),
    ))
}

fn encrypt_chunk(
    cipher: &Cipher,
    data: &[u8],
    chunk: i64,
    chunks: i64,
    meta: &mut Map<String, Json>,
) -> Result<Vec<u8>> {
    if chunk < chunks && (data.len() as i64) != UPLOAD_CHUNK_SIZE {
        return Err(Error::new(ErrorType::StorageInvalidContentRange));
    }
    let digests = meta.entry("digests").or_insert_with(|| Json::Object(Map::new()));
    if !digests.is_object() {
        *digests = Json::Object(Map::new());
    }
    if let Some(map) = digests.as_object_mut() {
        map.insert(chunk.to_string(), Json::String(md5_hex(data)));
    }
    let segment_index = (chunk - 1) * (UPLOAD_CHUNK_SIZE / Cipher::SEGMENT);
    cipher.encrypt(data, segment_index, chunk == chunks).map_err(contents::storage_error)
}

fn doc_metadata(doc: &Document) -> Map<String, Json> {
    match doc.json("metadata") {
        Some(Json::Object(map)) => map,
        Some(Json::String(text)) => serde_json::from_str(&text).unwrap_or_default(),
        _ => Map::new(),
    }
}

fn to_device_metadata(meta: &Map<String, Json>) -> Metadata {
    let parts = meta.get("parts").and_then(Json::as_object).map(|map| {
        let mut out = IndexMap::new();
        for (k, v) in map {
            if let Ok(num) = k.parse::<i64>() {
                let part = match v {
                    Json::String(etag) => Part::Etag(etag.clone()),
                    _ => Part::Received,
                };
                out.insert(num, part);
            }
        }
        out
    });
    Metadata {
        parts,
        chunks: meta.get("chunks").and_then(Json::as_i64),
        content_type: meta.get("content_type").and_then(Json::as_str).map(str::to_owned),
        upload_id: meta.get("uploadId").and_then(Json::as_str).map(str::to_owned),
        whole: meta.get("whole").and_then(Json::as_bool),
    }
}

fn apply_device_metadata(meta: &mut Map<String, Json>, device_meta: &Metadata) {
    if let Some(parts) = &device_meta.parts {
        let mut map = Map::new();
        for (num, part) in parts {
            let val = match part {
                Part::Received => Json::Bool(true),
                Part::Etag(etag) => Json::String(etag.clone()),
            };
            map.insert(num.to_string(), val);
        }
        meta.insert("parts".to_owned(), Json::Object(map));
    }
    if let Some(chunks) = device_meta.chunks {
        meta.insert("chunks".to_owned(), Json::from(chunks));
    }
    if let Some(ct) = &device_meta.content_type {
        meta.insert("content_type".to_owned(), Json::String(ct.clone()));
    }
    if let Some(upload_id) = &device_meta.upload_id {
        meta.insert("uploadId".to_owned(), Json::String(upload_id.clone()));
    }
    if let Some(whole) = device_meta.whole {
        meta.insert("whole".to_owned(), Json::Bool(whole));
    }
}

fn merge_upload_metadata(stored: &Map<String, Json>, current: &Map<String, Json>) -> Map<String, Json> {
    let mut merged = stored.clone();
    for (k, v) in current {
        merged.insert(k.clone(), v.clone());
    }

    if stored.contains_key("parts") || current.contains_key("parts") {
        let mut sorted: BTreeMap<i64, Json> = BTreeMap::new();
        for src in [stored, current] {
            if let Some(parts) = src.get("parts").and_then(Json::as_object) {
                for (k, v) in parts {
                    if let Ok(num) = k.parse::<i64>() {
                        sorted.insert(num, v.clone());
                    }
                }
            }
        }
        let count = sorted.len() as i64;
        let parts_map: Map<String, Json> = sorted.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        merged.insert("parts".to_owned(), Json::Object(parts_map));
        merged.insert("chunks".to_owned(), Json::from(count));
    }

    if stored.contains_key("digests") || current.contains_key("digests") {
        let mut sorted: BTreeMap<i64, Json> = BTreeMap::new();
        // PHP: `($current['digests'] ?? []) + ($stored['digests'] ?? [])` (current wins on collision).
        for src in [stored, current] {
            if let Some(digests) = src.get("digests").and_then(Json::as_object) {
                for (k, v) in digests {
                    if let Ok(num) = k.parse::<i64>() {
                        sorted.insert(num, v.clone());
                    }
                }
            }
        }
        let digests_map: Map<String, Json> = sorted.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        merged.insert("digests".to_owned(), Json::Object(digests_map));
    }

    merged
}

fn assert_resume_allowed(bucket: &Document, file: &Document, context: &Context, user_id: &str) -> Result<()> {
    let bucket_update = bucket.permissions_by_type(PermissionType::Update).unwrap_or_default();
    if utopia_database::Authorization::is_valid(
        &context.authorization,
        &AuthInput::new(PermissionType::Update, bucket_update),
    ) {
        return Ok(());
    }
    let file_security = bucket.get("fileSecurity").is_some_and(Value::truthy);
    if file_security {
        let file_update = file.permissions_by_type(PermissionType::Update).unwrap_or_default();
        if utopia_database::Authorization::is_valid(
            &context.authorization,
            &AuthInput::new(PermissionType::Update, file_update),
        ) {
            return Ok(());
        }
    }
    let meta = doc_metadata(file);
    let uploader_id = meta.get(UPLOADER_ID).and_then(Json::as_str).unwrap_or_default();
    if !uploader_id.is_empty() && uploader_id == user_id {
        return Ok(());
    }
    Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()))
}

async fn track_pending_upload(context: &Context, bucket_id: &str) {
    let key = format!("uploads:pending:{}", context.project.id);
    let mut conn = context.state.lock.redis().clone();
    let res: redis::RedisResult<()> = async {
        redis::cmd("SADD").arg(&key).arg(bucket_id).query_async::<()>(&mut conn).await?;
        redis::cmd("EXPIRE").arg(&key).arg(UPLOAD_RETENTION_SECONDS * 2).query_async::<()>(&mut conn).await?;
        Ok(())
    }
    .await;
    if let Err(e) = res {
        tracing::warn!(error = %e, key, bucket_id, "Failed to track pending upload");
    }
}

async fn cleanup_rejected_file(
    db: &Database,
    storage: &Arc<dyn Device>,
    collection: &str,
    file_id: &str,
    path: &str,
    has_existing: bool,
) -> Result<()> {
    let removed = storage.delete(path, false).await.map_err(contents::storage_error)?;
    if removed && has_existing && !db.authorization().skip(db.delete_document(collection, file_id)).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove file from DB"));
    }
    Ok(())
}

fn md5_hex(data: &[u8]) -> String {
    hex::encode(Md5::digest(data))
}

fn digests_signature(meta: &Map<String, Json>) -> String {
    let mut sorted: BTreeMap<i64, String> = BTreeMap::new();
    if let Some(digests) = meta.get("digests").and_then(Json::as_object) {
        for (k, v) in digests {
            if let (Ok(num), Some(hex_str)) = (k.parse::<i64>(), v.as_str()) {
                sorted.insert(num, hex_str.to_owned());
            }
        }
    }
    if sorted.len() == 1 {
        return sorted.into_values().next().unwrap_or_default();
    }
    let count = sorted.len();
    let mut combined = Vec::with_capacity(count * 16);
    for digest in sorted.into_values() {
        if let Ok(raw) = hex::decode(&digest) {
            combined.extend_from_slice(&raw);
        }
    }
    format!("{}-{count}", md5_hex(&combined))
}

struct Md5Sink(Md5);

#[async_trait]
impl Sink for Md5Sink {
    async fn write(&mut self, chunk: Bytes) -> io::Result<()> {
        self.0.update(&chunk);
        Ok(())
    }
}

async fn stream_decrypted_md5(cipher: &Cipher, device: &dyn Device, path: &str, size: i64) -> Result<String> {
    let mut sink = Md5Sink(Md5::new());
    cipher.stream(device, path, size, &mut sink).await.map_err(contents::storage_error)?;
    Ok(hex::encode(sink.0.finalize()))
}

enum ScanOutcome {
    Clean,
    Infected,
    Failed(String),
}

async fn scan_clamav(host: &str, port: u16, data: &[u8]) -> ScanOutcome {
    let mut stream = match utopia_async::net::TcpStream::connect((host, port)).await {
        Ok(s) => s,
        Err(e) => return ScanOutcome::Failed(format!("Unable to connect to ClamAV server: {e}")),
    };
    if let Err(e) = stream.write_all(b"zINSTREAM\0").await {
        return ScanOutcome::Failed(e.to_string());
    }
    for chunk in data.chunks(8192) {
        let len = (chunk.len() as u32).to_be_bytes();
        if let Err(e) = stream.write_all(&len).await {
            return ScanOutcome::Failed(e.to_string());
        }
        if let Err(e) = stream.write_all(chunk).await {
            return ScanOutcome::Failed(e.to_string());
        }
    }
    if let Err(e) = stream.write_all(&0u32.to_be_bytes()).await {
        return ScanOutcome::Failed(e.to_string());
    }
    const CLAMAV_MAX: usize = 20_000;
    let mut reply = Vec::new();
    let mut buf = [0u8; 1024];
    loop {
        let n = match stream.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => return ScanOutcome::Failed(e.to_string()),
        };
        let chunk = &buf[..n];
        if let Some(pos) = chunk.iter().position(|&b| b == 0 || b == b'\n') {
            reply.extend_from_slice(&chunk[..pos]);
            break;
        }
        reply.extend_from_slice(chunk);
        if reply.len() >= CLAMAV_MAX {
            reply.truncate(CLAMAV_MAX);
            break;
        }
    }
    let text = String::from_utf8_lossy(&reply);
    let trimmed = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let status = trimmed.rsplit(':').next().unwrap_or(trimmed).trim();
    if status == "OK" {
        ScanOutcome::Clean
    } else if status.ends_with("FOUND") {
        ScanOutcome::Infected
    } else {
        ScanOutcome::Failed(trimmed.to_owned())
    }
}

fn map_lock_error(context: &mut Context, err: LockError) -> Error {
    match err {
        LockError::Contention(_) => {
            context.response_headers.push(("Retry-After", "5".to_owned()));
            Error::with_message(ErrorType::GeneralRateLimitExceeded, "File upload is busy. Try again.")
        }
        other => Error::internal(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn mock_clamd(reply: &'static [u8]) -> (u16, utopia_async::JoinHandle<()>) {
        let listener = utopia_async::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = utopia_async::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            // Consume zINSTREAM\0 + framed chunks until 0-length terminator.
            let mut cmd = [0u8; 10];
            sock.read_exact(&mut cmd).await.unwrap();
            assert_eq!(&cmd, b"zINSTREAM\0");
            loop {
                let mut len = [0u8; 4];
                sock.read_exact(&mut len).await.unwrap();
                let n = u32::from_be_bytes(len) as usize;
                if n == 0 {
                    break;
                }
                let mut payload = vec![0u8; n];
                sock.read_exact(&mut payload).await.unwrap();
            }
            sock.write_all(reply).await.unwrap();
            // Keep the connection open to prove scan_clamav does not wait for EOF.
            utopia_async::sleep(Duration::from_secs(30)).await;
        });
        (port, handle)
    }

    #[utopia_async::test]
    async fn clamav_reads_nul_terminated_reply_without_waiting_for_eof() {
        let (clean_port, clean_task) = mock_clamd(b"stream: OK\0").await;
        let outcome = utopia_async::timeout(Duration::from_secs(2), scan_clamav("127.0.0.1", clean_port, b"safe"))
            .await
            .expect("scan_clamav must not wait for EOF");
        assert!(matches!(outcome, ScanOutcome::Clean));
        clean_task.abort();

        let (bad_port, bad_task) = mock_clamd(b"stream: Eicar-Signature FOUND\0").await;
        let outcome = utopia_async::timeout(Duration::from_secs(2), scan_clamav("127.0.0.1", bad_port, b"eicar"))
            .await
            .expect("scan_clamav must not wait for EOF");
        assert!(matches!(outcome, ScanOutcome::Infected));
        bad_task.abort();
    }
}
