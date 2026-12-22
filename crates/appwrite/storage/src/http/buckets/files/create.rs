//! `POST /v1/storage/buckets/:bucketId/files`:
//! `Modules/Storage/Http/Buckets/Files/Create.php`.

use std::sync::Arc;
use std::time::Duration;

use http::StatusCode;
use serde_json::{Map, Value as Json};
use utopia_database::validator::authorization::Input as AuthInput;
use utopia_database::value::list;
use utopia_database::{Database, Document, Permission, PermissionType, Role, Value};
use utopia_http::Response;
use utopia_lock::{Distributed, Lock, Wait};
use utopia_storage::validator::{FileExt, FileSize};
use utopia_storage::{Body, Cipher, Device, DeviceType};
use utopia_validators::object::Validator;

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::event::BucketContext;
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Route};
use appwrite_core::unported::{Reason, refuse};
use appwrite_core::validators::{CustomId, uid};
use appwrite_core::{Error, ErrorType, Result};

use super::upload::{
    self, Folder, UnrestrictedFilename,
    clamav::{self, ScanOutcome},
    metadata, transform,
};
use super::{AGGREGATED_PERMISSIONS, contents, validate_caller_roles};
use crate::http::buckets::{PermissionsParam, bool_attr, optional_permissions};
use crate::schema::{self, bucket as bucket_attr, file as file_attr};
use crate::{CREATE_LIMITS, FILES_WRITE, device, encryption, formats, model};

/// An unfinished upload whose key is wrapped by its project's key (`metadata.encryption.projectKey`): not
/// continued here yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProjectKey;

impl Reason for ProjectKey {
    fn name(self) -> &'static str {
        "projectKey"
    }

    fn message(self) -> &'static str {
        "Uploads whose key is wrapped by a project key are not continued here yet."
    }
}

/// `APP_LIMIT_UPLOAD_CHUNK_SIZE`: 5 MiB.
const UPLOAD_CHUNK_SIZE: i64 = 5 * 1024 * 1024;

/// `APP_LIMIT_ANTIVIRUS`: 20 MB.
const ANTIVIRUS_LIMIT: i64 = 20_000_000;

/// Lease for the per-file upload lock, in seconds (`Create::LOCK_TTL`).
const LOCK_TTL_SECONDS: i64 = 600;

/// Maximum wait for the per-file upload lock (`timeout: 120.0`).
const LOCK_WAIT_SECONDS: u64 = 120;

/// Metadata key recording which user started a chunked upload (`Create::UPLOADER_ID`).
const UPLOADER_ID: &str = "uploaderId";

/// `Create::METADATA_MIME_TYPES`.
const METADATA_MIME_TYPES: &[&str] =
    &["image/jpeg", "image/png", "image/webp", "image/heic", "image/heif", "image/avif", "image/gif", "image/tiff"];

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

/// State carried across the prepare, chunk transfer, and finalization phases of a file upload.
struct UploadSession<'a> {
    db: &'a Database,
    bucket: &'a Document,
    storage: Arc<dyn Device>,
    collection: String,
    file_id: String,
    file_name: String,
    file_tmp_name: String,
    folder: String,
    path: String,
    content_type: String,
    permissions: Vec<String>,
    user_id: String,
    has_content_range: bool,
    chunk: i64,
    chunks: i64,
    file_size: i64,
    meta: Map<String, Json>,
    created_in_request: bool,
}

/// `POST /v1/storage/buckets/:bucketId/files`: uploads a file (single-shot or chunked).
pub async fn action(context: &mut Context) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let raw_file_id = context.required_str("fileId", &CustomId)?;
    let permissions = optional_permissions(context, PermissionsParam::file_create())?;
    let raw_folder = context.optional_str("folder", "", &Folder)?.unwrap_or_default();

    let db = context.db()?;
    let bucket = db.authorization().skip(db.get_document(schema::BUCKETS, &bucket_id, Vec::new(), false)).await?;
    let enabled = bucket.get(bucket_attr::ENABLED).is_some_and(Value::truthy);
    if bucket.is_empty() || (!enabled && !context.is_key() && !context.is_privileged()) {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    appwrite_core::platform::remember(&context.project.id, schema::BUCKETS, &bucket);

    let create_perms = bucket.permissions_by_type(PermissionType::Create).unwrap_or_default();
    if !utopia_database::Authorization::is_valid(
        &context.authorization,
        &AuthInput::new(PermissionType::Create, create_perms),
    ) {
        return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
    }

    let user_id = context.user.as_ref().map(|u| u.id.as_str()).unwrap_or_default().to_owned();
    let permissions = resolve_permissions(context, permissions, &user_id)?;
    let maximum_file_size = resolve_maximum_file_size(context, &bucket)?;

    // GraphQL multipart spec adds files with index keys (`0`).
    let uploaded = context
        .request
        .files("file")
        .or_else(|| context.request.files("0"))
        .filter(|v| !php_std::value::empty(v))
        .cloned()
        .ok_or_else(|| Error::new(ErrorType::StorageFileEmpty))?;

    let (file_name, file_tmp_name, mut file_size) = upload::extract_upload(&uploaded)?;
    let (file_id, has_content_range, chunk, chunks) = parse_content_range(context, raw_file_id, &mut file_size)?;

    if !UnrestrictedFilename.is_valid(&Json::String(file_name.clone())) {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, UnrestrictedFilename.description()));
    }

    let allowed_extensions = bucket.strings(bucket_attr::ALLOWED_FILE_EXTENSIONS);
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

    let file_size = file_size.unwrap_or(tmp_meta.len() as i64);
    if !FileSize::new(maximum_file_size).is_valid(&Json::from(file_size)) {
        return Err(Error::with_message(ErrorType::StorageInvalidFileSize, "File size not allowed"));
    }

    let storage = device::files(&context.project.id).map_err(contents::storage_error)?;
    let ext = upload::path_extension(&file_name);
    let raw_path = storage.path(&format!("{file_id}.{ext}"));
    let path = upload::insert_bucket_after_root(&raw_path, storage.root(), bucket.id());
    let content_type = upload::sniff_file_mime(&file_tmp_name).await.map_err(|e| Error::internal(e.to_string()))?;

    let mut meta = Map::new();
    meta.insert("content_type".to_owned(), Json::String(content_type.clone()));
    if bool_attr(&bucket, bucket_attr::ENCRYPTION, true) {
        meta.insert("encryption".to_owned(), encryption::create_envelope(context)?);
    }

    let mut session = UploadSession {
        db: &db,
        bucket: &bucket,
        storage,
        collection: schema::bucket_collection(&sequence_text(&bucket)),
        file_id,
        file_name,
        file_tmp_name,
        folder: Folder::normalize(&raw_folder),
        path,
        content_type,
        permissions,
        user_id,
        has_content_range,
        chunk,
        chunks,
        file_size,
        meta,
        created_in_request: false,
    };

    let lock_key = format!("storage:file:{}:{}:{}", context.project.id, bucket.id(), session.file_id);
    let lock = Distributed::new(context.state.lock.redis().clone(), lock_key, LOCK_TTL_SECONDS);
    let acquired = lock
        .acquire(Wait::For(Duration::from_secs(LOCK_WAIT_SECONDS)))
        .await
        .map_err(|e| upload::map_lock_error(context, e))?;
    if !acquired {
        return Err(upload_busy(context));
    }

    let result = session.run(context, &lock).await;

    if let Err(e) = lock.release().await {
        tracing::warn!(error = %e, "storage upload lock release failed");
    }

    result
}

impl UploadSession<'_> {
    async fn run(&mut self, context: &mut Context, lock: &Distributed) -> Result<Response> {
        if let Some(response) = self.prepare(context).await? {
            return Ok(*response);
        }

        // Out-of-order uploads take the type from the first chunk, whenever it arrives.
        if self.chunk == 1 {
            self.meta.insert("content_type".to_owned(), Json::String(self.content_type.clone()));
        }

        // Restart the lease so the transfer gets the full window.
        if !lock.refresh().await.map_err(|e| upload::map_lock_error(context, e))? {
            return Err(upload_busy(context));
        }

        let chunks_uploaded = self.upload_chunk(context).await?;

        // Never record completion under a lapsed lease.
        if !lock.is_held().await.map_err(|e| upload::map_lock_error(context, e))? {
            return Err(upload_busy(context));
        }

        self.finalize(context, chunks_uploaded).await
    }

    async fn prepare(&mut self, context: &mut Context) -> Result<Option<Box<Response>>> {
        let existing = self
            .db
            .authorization()
            .skip(self.db.get_document(&self.collection, &self.file_id, Vec::new(), false))
            .await?;
        // An unfinished upload whose key a project key wraps is PHP's to continue. Only the lock is taken so
        // far, and it is released before the refusal leaves.
        if encryption::project_keyed(&existing)
            && contents::int(&existing, file_attr::CHUNKS_UPLOADED, 0)
                != contents::int(&existing, file_attr::CHUNKS_TOTAL, 1)
        {
            return Err(refuse(context, ProjectKey));
        }
        // Past this point the storage device and database may be mutated: never fall back to PHP.
        context.commit();

        if !existing.is_empty() {
            self.chunks = contents::int(&existing, file_attr::CHUNKS_TOTAL, 1);
            let uploaded = contents::int(&existing, file_attr::CHUNKS_UPLOADED, 0);
            self.meta = metadata::doc_metadata(&existing);

            if uploaded == self.chunks && !self.has_content_range {
                return Err(Error::new(ErrorType::StorageFileAlreadyExists));
            }

            assert_resume_allowed(self.bucket, &existing, context, &self.user_id)?;

            if contents::int(&existing, file_attr::SIZE_ORIGINAL, 0) != self.file_size {
                return Err(Error::new(ErrorType::StorageInvalidContentRange));
            }

            if uploaded == self.chunks {
                context.events.event = Some(String::new());
                return Ok(Some(Box::new(model::respond(model::file(&existing)))));
            }
            return Ok(None);
        }

        let mut device_meta = metadata::to_device_metadata(&self.meta);
        let ct = self.meta.get("content_type").and_then(Json::as_str).unwrap_or_default().to_owned();
        self.storage.prepare(&self.path, &ct, self.chunks, &mut device_meta).await.map_err(contents::storage_error)?;
        metadata::apply_device_metadata(&mut self.meta, &device_meta);

        if self.has_content_range {
            let mut pending_meta = self.meta.clone();
            pending_meta.insert(UPLOADER_ID.to_owned(), Json::String(self.user_id.clone()));
            let mut doc = Document::empty();
            doc.put("$id", Value::from(self.file_id.as_str()));
            doc.put("$permissions", list(self.permissions.iter().map(|p| Value::from(p.as_str()))));
            doc.put(file_attr::BUCKET_ID, Value::from(self.bucket.id()));
            doc.put(file_attr::BUCKET_INTERNAL_ID, Value::from(sequence_text(self.bucket).as_str()));
            doc.put(file_attr::NAME, Value::from(self.file_name.as_str()));
            doc.put(file_attr::FOLDER, Value::from(self.folder.as_str()));
            doc.put(file_attr::PATH, Value::from(self.path.as_str()));
            doc.put(file_attr::SIGNATURE, Value::from(""));
            doc.put(file_attr::MIME_TYPE, Value::from(""));
            doc.put(file_attr::SIZE_ORIGINAL, Value::from(self.file_size));
            doc.put(file_attr::SIZE_ACTUAL, Value::from(0i64));
            doc.put(file_attr::ALGORITHM, Value::from("none"));
            doc.put(file_attr::COMMENT, Value::from(""));
            doc.put(file_attr::CHUNKS_TOTAL, Value::from(self.chunks));
            doc.put(file_attr::CHUNKS_UPLOADED, Value::from(0i64));
            doc.put(file_attr::SEARCH, Value::from(format!("{} {}", self.file_id, self.file_name).as_str()));
            doc.put(file_attr::METADATA, Value::from_json(&Json::Object(pending_meta)));

            match self.db.create_document(&self.collection, doc).await {
                Ok(_) => self.created_in_request = true,
                Err(error) if error.is_a(utopia_database::error::Kind::Duplicate) => {
                    return Err(Error::new(ErrorType::StorageFileAlreadyExists));
                }
                Err(error) if error.is_a(utopia_database::error::Kind::NotFound) => {
                    return Err(Error::new(ErrorType::StorageBucketNotFound));
                }
                Err(error) => return Err(error.into()),
            }

            // Best-effort tracking of pending chunked uploads (`Uploads::track`).
            upload::track_pending_upload(context, self.bucket.id()).await;
        }

        Ok(None)
    }

    async fn upload_chunk(&mut self, context: &Context) -> Result<i64> {
        let raw_bytes =
            utopia_async::fs::read(&self.file_tmp_name).await.map_err(|e| Error::internal(e.to_string()))?;
        let upload_bytes = if let Some(envelope) = self.meta.get("encryption").filter(|v| !v.is_null()).cloned() {
            let cipher = encryption::unwrap_envelope(context, &envelope)?;
            encrypt_chunk(&cipher, &raw_bytes, self.chunk, self.chunks, &mut self.meta)?
        } else {
            raw_bytes
        };

        let mut device_meta = metadata::to_device_metadata(&self.meta);
        let ct = self.meta.get("content_type").and_then(Json::as_str).unwrap_or_default().to_owned();
        let chunks_uploaded = self
            .storage
            .upload(Body::from(upload_bytes), &self.path, &ct, self.chunk, self.chunks, &mut device_meta)
            .await
            .map_err(contents::storage_error)?;
        metadata::apply_device_metadata(&mut self.meta, &device_meta);
        Ok(chunks_uploaded)
    }

    async fn finalize(&mut self, context: &mut Context, chunks_uploaded: i64) -> Result<Response> {
        let existing = self
            .db
            .authorization()
            .skip(self.db.get_document(&self.collection, &self.file_id, Vec::new(), false))
            .await?;
        let mut uploaded: i64 = 0;

        if !existing.is_empty() {
            self.chunks = contents::int(&existing, file_attr::CHUNKS_TOTAL, 1);
            uploaded = contents::int(&existing, file_attr::CHUNKS_UPLOADED, 0);
            let stored_meta = metadata::doc_metadata(&existing);
            self.meta = metadata::merge(&stored_meta, &self.meta);

            if uploaded == self.chunks && !self.has_content_range {
                return Err(Error::new(ErrorType::StorageFileAlreadyExists));
            }

            if !self.created_in_request {
                assert_resume_allowed(self.bucket, &existing, context, &self.user_id)?;
            }

            if uploaded == self.chunks {
                context.events.event = Some(String::new());
                return Ok(model::respond(model::file(&existing)));
            }
        }

        if chunks_uploaded <= 0 {
            return Err(Error::with_message(ErrorType::GeneralServerError, "Failed uploading file"));
        }

        let part_count = self.meta.get("parts").and_then(Json::as_object).map(|m| m.len() as i64);
        let chunks_uploaded = uploaded.max(part_count.unwrap_or(chunks_uploaded));

        let file = if chunks_uploaded == self.chunks && uploaded < self.chunks {
            self.complete(context, &existing, chunks_uploaded).await?
        } else {
            let mut updates = Document::empty();
            updates.put(file_attr::CHUNKS_UPLOADED, Value::from(chunks_uploaded));
            updates.put(file_attr::METADATA, Value::from_json(&Json::Object(self.meta.clone())));
            match self.db.authorization().skip(self.db.update_document(&self.collection, &self.file_id, updates)).await
            {
                Ok(updated) => updated,
                Err(error) if error.is_a(utopia_database::error::Kind::NotFound) => {
                    return Err(Error::new(ErrorType::StorageBucketNotFound));
                }
                Err(error) => return Err(error.into()),
            }
        };

        if chunks_uploaded == self.chunks {
            context.events.params.push(("bucketId".to_owned(), self.bucket.id().to_owned()));
            context.events.params.push(("fileId".to_owned(), file.id().to_owned()));
            context.events.bucket = Some(Box::new(BucketContext {
                read: self.bucket.permissions_by_type(PermissionType::Read).unwrap_or_default(),
                file_security: self.bucket.get(bucket_attr::FILE_SECURITY).is_some_and(Value::truthy),
            }));
            Arc::clone(&context.state.hooks).file_created(context, &file);
        } else {
            context.events.event = Some(String::new());
        }

        let mut response = model::respond(model::file(&file));
        response.set_status(StatusCode::CREATED);
        Ok(response)
    }

    async fn complete(&mut self, context: &Context, existing: &Document, chunks_uploaded: i64) -> Result<Document> {
        let mut device_meta = metadata::to_device_metadata(&self.meta);
        self.storage.finalize(&self.path, self.chunks, &mut device_meta).await.map_err(contents::storage_error)?;
        metadata::apply_device_metadata(&mut self.meta, &device_meta);

        let info = self.storage.file_info(&self.path).await.map_err(contents::storage_error)?;
        let mut cipher = match self.meta.get("encryption").filter(|v| !v.is_null()) {
            Some(envelope) => Some(encryption::unwrap_envelope(context, envelope)?),
            None => None,
        };

        let has_existing = !existing.is_empty();
        let expected_size = match &cipher {
            None => self.file_size,
            Some(_) => Cipher::size(self.file_size),
        };
        if self.has_content_range && (info.size as i64) != expected_size {
            self.cleanup_rejected(has_existing).await?;
            return Err(Error::new(ErrorType::StorageInvalidContentRange));
        }

        self.run_antivirus_if_enabled(cipher.as_ref(), has_existing).await?;
        let mime_type = self.resolve_and_validate_mime(&info, cipher.is_some(), has_existing).await?;

        let mut file_hash = match &cipher {
            None => match info.etag {
                Some(etag) => etag,
                None => self.storage.file_hash(&self.path).await.map_err(contents::storage_error)?,
            },
            Some(c) if self.chunks > 1 && self.storage.kind() == DeviceType::Local => {
                upload::stream_decrypted_md5(c, self.storage.as_ref(), &self.path, self.file_size).await?
            }
            Some(_) => metadata::digests_signature(&self.meta),
        };

        let mut algorithm = self.bucket.string_or_empty(bucket_attr::COMPRESSION);
        if algorithm.is_empty() || self.file_size > contents::READ_BUFFER {
            algorithm = "none".to_owned();
        }
        let strip = bool_attr(self.bucket, bucket_attr::STRIP_METADATA, false)
            && self.file_size <= contents::READ_BUFFER
            && METADATA_MIME_TYPES.contains(&mime_type.as_str());
        let encrypt_now = cipher.is_none()
            && bool_attr(self.bucket, bucket_attr::ENCRYPTION, true)
            && self.file_size <= contents::READ_BUFFER;

        let mut written_size: Option<i64> = None;
        if strip || algorithm != "none" || encrypt_now {
            let initial_cipher = cipher.clone();
            if encrypt_now {
                let envelope = encryption::create_envelope(context)?;
                cipher = Some(encryption::unwrap_envelope(context, &envelope)?);
                self.meta.insert("encryption".to_owned(), envelope);
            }
            let stored = self
                .storage
                .read(&self.path, 0, None, None, None)
                .await
                .map_err(contents::storage_error)?
                .bytes()
                .await
                .map_err(|e| Error::internal(e.to_string()))?;

            let final_cipher = cipher.clone();
            let algo = algorithm.clone();
            let path_owned = self.path.clone();
            let finalized = utopia_async::spawn_blocking(move || {
                transform::finalize_bytes(stored, initial_cipher, final_cipher, strip, &algo, &path_owned)
            })
            .await
            .map_err(|e| Error::internal(e.to_string()))??;

            if let Some((stripped_size, stripped_hash)) = finalized.stripped {
                self.file_size = stripped_size;
                file_hash = stripped_hash;
            }
            let len = finalized.data.len() as i64;
            self.storage
                .write(&self.path, Body::from(finalized.data), &mime_type)
                .await
                .map_err(contents::storage_error)?;
            written_size = Some(len);
        }

        let size_actual = written_size.unwrap_or(info.size as i64);
        let (openssl_version, openssl_cipher) = match (&cipher, self.meta.get("encryption")) {
            (Some(_), Some(env)) => {
                let ver = env.get("version").and_then(Json::as_str).map(str::to_owned);
                (ver, Some(Cipher::NAME.to_owned()))
            }
            _ => (None, None),
        };

        if existing.is_empty() {
            let mut stored_meta = self.meta.clone();
            stored_meta.insert(UPLOADER_ID.to_owned(), Json::String(self.user_id.clone()));
            let mut doc = Document::empty();
            doc.put("$id", Value::from(self.file_id.as_str()));
            doc.put("$permissions", list(self.permissions.iter().map(|p| Value::from(p.as_str()))));
            doc.put(file_attr::BUCKET_ID, Value::from(self.bucket.id()));
            doc.put(file_attr::BUCKET_INTERNAL_ID, Value::from(sequence_text(self.bucket).as_str()));
            doc.put(file_attr::NAME, Value::from(self.file_name.as_str()));
            doc.put(file_attr::FOLDER, Value::from(self.folder.as_str()));
            doc.put(file_attr::PATH, Value::from(self.path.as_str()));
            doc.put(file_attr::SIGNATURE, Value::from(file_hash.as_str()));
            doc.put(file_attr::MIME_TYPE, Value::from(mime_type.as_str()));
            doc.put(file_attr::SIZE_ORIGINAL, Value::from(self.file_size));
            doc.put(file_attr::SIZE_ACTUAL, Value::from(size_actual));
            doc.put(file_attr::ALGORITHM, Value::from(algorithm.as_str()));
            doc.put(file_attr::COMMENT, Value::from(""));
            doc.put(file_attr::CHUNKS_TOTAL, Value::from(self.chunks));
            doc.put(file_attr::CHUNKS_UPLOADED, Value::from(chunks_uploaded));
            doc.put(file_attr::OPENSSL_VERSION, openssl_version.as_deref().map(Value::from).unwrap_or(Value::Null));
            doc.put(file_attr::OPENSSL_CIPHER, openssl_cipher.as_deref().map(Value::from).unwrap_or(Value::Null));
            doc.put(file_attr::OPENSSL_TAG, Value::Null);
            doc.put(file_attr::OPENSSL_IV, Value::Null);
            doc.put(file_attr::SEARCH, Value::from(format!("{} {}", self.file_id, self.file_name).as_str()));
            doc.put(file_attr::METADATA, Value::from_json(&Json::Object(stored_meta)));

            match self.db.create_document(&self.collection, doc).await {
                Ok(created) => Ok(created),
                Err(error) if error.is_a(utopia_database::error::Kind::Duplicate) => {
                    Err(Error::new(ErrorType::StorageFileAlreadyExists))
                }
                Err(error) if error.is_a(utopia_database::error::Kind::NotFound) => {
                    Err(Error::new(ErrorType::StorageBucketNotFound))
                }
                Err(error) => Err(error.into()),
            }
        } else {
            let mut updates = Document::empty();
            updates.put(file_attr::SIGNATURE, Value::from(file_hash.as_str()));
            updates.put(file_attr::MIME_TYPE, Value::from(mime_type.as_str()));
            updates.put(file_attr::SIZE_ORIGINAL, Value::from(self.file_size));
            updates.put(file_attr::SIZE_ACTUAL, Value::from(size_actual));
            updates.put(file_attr::ALGORITHM, Value::from(algorithm.as_str()));
            updates.put(file_attr::OPENSSL_VERSION, openssl_version.as_deref().map(Value::from).unwrap_or(Value::Null));
            updates.put(file_attr::OPENSSL_CIPHER, openssl_cipher.as_deref().map(Value::from).unwrap_or(Value::Null));
            updates.put(file_attr::OPENSSL_TAG, Value::Null);
            updates.put(file_attr::OPENSSL_IV, Value::Null);
            updates.put(file_attr::METADATA, Value::from_json(&Json::Object(self.meta.clone())));
            updates.put(file_attr::CHUNKS_UPLOADED, Value::from(chunks_uploaded));
            Ok(self.db.authorization().skip(self.db.update_document(&self.collection, &self.file_id, updates)).await?)
        }
    }

    async fn run_antivirus_if_enabled(&self, cipher: Option<&Cipher>, has_existing: bool) -> Result<()> {
        if utopia_system::env("_APP_STORAGE_ANTIVIRUS").as_deref() != Some("enabled")
            || !bool_attr(self.bucket, bucket_attr::ANTIVIRUS, true)
            || self.file_size > ANTIVIRUS_LIMIT
            || self.storage.kind() != DeviceType::Local
        {
            return Ok(());
        }

        let scan_bytes = match cipher {
            None => utopia_async::fs::read(&self.path).await.map_err(|e| Error::internal(e.to_string()))?,
            Some(cipher) => {
                let stored = self
                    .storage
                    .read(&self.path, 0, None, None, None)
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
        match clamav::scan(&host, port, &scan_bytes).await {
            ScanOutcome::Clean => Ok(()),
            ScanOutcome::Infected => {
                self.cleanup_rejected(has_existing).await?;
                Err(Error::new(ErrorType::StorageInvalidFile))
            }
            ScanOutcome::Failed(reply) => {
                self.cleanup_rejected(has_existing).await?;
                Err(Error::with_message(
                    ErrorType::GeneralServerError,
                    format!("Unable to scan the uploaded file: {reply}"),
                ))
            }
        }
    }

    async fn resolve_and_validate_mime(
        &self,
        info: &utopia_storage::FileInfo,
        is_encrypted: bool,
        has_existing: bool,
    ) -> Result<String> {
        let meta_ct = self.meta.get("content_type").and_then(Json::as_str).unwrap_or_default();
        let mut mime_type = if !is_encrypted {
            if !meta_ct.is_empty() {
                meta_ct.to_owned()
            } else if let Some(info_mime) = info.mime_type.as_deref().filter(|m| !m.is_empty()) {
                info_mime.to_owned()
            } else {
                self.storage.file_mime_type(&self.path).await.map_err(contents::storage_error)?
            }
        } else {
            meta_ct.to_owned()
        };

        let ext_lower = upload::path_extension(&self.file_name).to_ascii_lowercase();
        let allowed_extensions = self.bucket.strings(bucket_attr::ALLOWED_FILE_EXTENSIONS);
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
                self.cleanup_rejected(has_existing).await?;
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

        Ok(mime_type)
    }

    async fn cleanup_rejected(&self, has_existing: bool) -> Result<()> {
        upload::cleanup_rejected_file(self.db, &self.storage, &self.collection, &self.file_id, &self.path, has_existing)
            .await
    }
}

fn resolve_maximum_file_size(context: &Context, bucket: &Document) -> Result<i64> {
    let storage_limit = utopia_system::env("_APP_STORAGE_LIMIT").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let bucket_max = contents::int(bucket, bucket_attr::MAXIMUM_FILE_SIZE, 0);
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
    Ok(maximum_file_size)
}

fn parse_content_range(
    context: &Context,
    raw_file_id: String,
    file_size: &mut Option<i64>,
) -> Result<(String, bool, i64, i64)> {
    let content_range_header = context.request.header_line("content-range").unwrap_or_default();
    let has_content_range = !content_range_header.is_empty() && content_range_header != "0";

    let mut file_id = if raw_file_id == "unique()" { appwrite_core::database::unique_id() } else { raw_file_id };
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
        *file_size = Some(range_size);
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

    Ok((file_id, has_content_range, chunk, chunks))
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
    validate_caller_roles(context, &permissions)?;
    Ok(permissions)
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
        map.insert(chunk.to_string(), Json::String(metadata::md5_hex(data)));
    }
    let segment_index = (chunk - 1) * (UPLOAD_CHUNK_SIZE / Cipher::SEGMENT);
    cipher.encrypt(data, segment_index, chunk == chunks).map_err(contents::storage_error)
}

fn assert_resume_allowed(bucket: &Document, file: &Document, context: &Context, user_id: &str) -> Result<()> {
    let bucket_update = bucket.permissions_by_type(PermissionType::Update).unwrap_or_default();
    if utopia_database::Authorization::is_valid(
        &context.authorization,
        &AuthInput::new(PermissionType::Update, bucket_update),
    ) {
        return Ok(());
    }
    let file_security = bucket.get(bucket_attr::FILE_SECURITY).is_some_and(Value::truthy);
    if file_security {
        let file_update = file.permissions_by_type(PermissionType::Update).unwrap_or_default();
        if utopia_database::Authorization::is_valid(
            &context.authorization,
            &AuthInput::new(PermissionType::Update, file_update),
        ) {
            return Ok(());
        }
    }
    let meta = metadata::doc_metadata(file);
    let uploader_id = meta.get(UPLOADER_ID).and_then(Json::as_str).unwrap_or_default();
    if !uploader_id.is_empty() && uploader_id == user_id {
        return Ok(());
    }
    Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()))
}

fn upload_busy(context: &mut Context) -> Error {
    context.response_headers.push(("Retry-After", "5".to_owned()));
    Error::with_message(ErrorType::GeneralRateLimitExceeded, "File upload is busy. Try again.")
}
