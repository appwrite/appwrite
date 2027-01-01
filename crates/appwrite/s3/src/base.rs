//! Shared S3 gateway operations (`Modules/S3/Http/S3/Base.php`):
//! path/query parsing, bucket & object lookups, multipart upload state in Cache,
//! distributed locks, content-type/constraint validation, events, audits and errors.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::sync::Arc;

use bytes::Bytes;
use http::StatusCode;
use indexmap::IndexMap;
use php_std::types::Value as Php;
use serde_json::{Map, Value as Json, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utopia_database::value::{list, to_long, to_text};
use utopia_database::{Database, Document, PermissionType, Query, Value};
use utopia_http::{Request, Response};
use utopia_lock::{Distributed, Error as LockError, Lock, Wait};
use utopia_storage::{Body, Device, DeviceType};
use utopia_validators::object::Validator;

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::database::unique_id;
use appwrite_core::event::{self, BucketContext};
use appwrite_core::platform::{Context, Emission};
use appwrite_core::resend::Resend;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType};
use appwrite_storage::schema::{self, bucket as bucket_attr, file as file_attr};
use appwrite_storage::{
    Folder, UnrestrictedFilename, apply_device_metadata, files_collection, formats, insert_bucket_after_root,
    max_file_size_limit, md5_hex, model, path_extension, to_device_metadata,
};

use crate::auth;
use crate::requests::AwsChunked;
use crate::xml::{self, MultipartPartEntry, MultipartUploadEntry};

pub const PREFIX: &str = "/v1/s3";
pub const MULTIPART_TTL: i64 = 86_400;
/// Cached state outlives `MULTIPART_TTL` until purged, so expired staging can still be found and aborted.
pub const MULTIPART_RETENTION: i64 = 100 * 365 * 86_400;
pub const MULTIPART_MAX_PARTS: i64 = 10_000;
pub const FIND_OBJECT_PAGE: i64 = 100;
pub const LOCK_TTL_SECS: i64 = 600;
pub const LOCK_TIMEOUT_SECS: f64 = 120.0;
const APP_LIMIT_ANTIVIRUS: usize = 20_000_000;
const DELETE_TYPE_CACHE_BY_RESOURCE: &str = "cacheByResource";
const DELETE_TYPE_FILES: &str = "files";

/// Failure inside an S3 handler, rendered as S3 XML by [`run_s3`].
#[derive(Debug)]
pub enum S3Error {
    /// Lock contention (`Utopia\Lock\Exception\Contention`) -> 503 `SlowDown`.
    Contention,
    /// Domain/validation error mapped via [`map_error`] and [`map_status`].
    Appwrite(Error),
    /// Unexpected internal error -> 500 `InternalError`.
    Internal(String),
}

impl From<Error> for S3Error {
    fn from(err: Error) -> Self {
        S3Error::Appwrite(err)
    }
}

impl From<utopia_database::Error> for S3Error {
    fn from(err: utopia_database::Error) -> Self {
        S3Error::Appwrite(Error::from(err))
    }
}

impl From<utopia_storage::Error> for S3Error {
    fn from(err: utopia_storage::Error) -> Self {
        match err {
            utopia_storage::Error::NotFound { .. } => {
                S3Error::Appwrite(Error::with_message(ErrorType::StorageFileNotFound, "File not found."))
            }
            other => S3Error::Internal(other.to_string()),
        }
    }
}

impl From<std::io::Error> for S3Error {
    fn from(err: std::io::Error) -> Self {
        S3Error::Internal(err.to_string())
    }
}

impl std::fmt::Display for S3Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            S3Error::Contention => f.write_str("The object is busy. Please retry."),
            S3Error::Appwrite(err) => std::fmt::Display::fmt(err, f),
            S3Error::Internal(msg) => f.write_str(msg),
        }
    }
}

pub type S3Result<T> = std::result::Result<T, S3Error>;

/// Translates an [`S3Result`] into an S3 XML error response when it failed (`Base::action()`).
pub fn into_s3_response(uri: &str, result: S3Result<Response>) -> appwrite_core::Result<Response> {
    match result {
        Ok(response) => Ok(response),
        Err(S3Error::Contention) => {
            Ok(send_error("SlowDown", "The object is busy. Please retry.", uri, StatusCode::SERVICE_UNAVAILABLE))
        }
        Err(S3Error::Appwrite(err)) => {
            let status = map_status(&err);
            if status.is_server_error() {
                tracing::error!(error = %err, kind = err.kind.name(), status = status.as_u16(), uri, "s3 server error");
            }
            Ok(send_error(map_error(&err), err.public_message(), uri, status))
        }
        Err(S3Error::Internal(msg)) => {
            tracing::error!(error = %msg, uri, "s3 internal error");
            Ok(send_error("InternalError", &msg, uri, StatusCode::INTERNAL_SERVER_ERROR))
        }
    }
}

/// The signing API key actor recorded in events and audits (`Base::authorize()`).
#[derive(Debug, Clone)]
pub struct Actor {
    pub id: String,
    pub sequence: String,
    pub name: String,
    pub email: String,
}

impl Actor {
    pub fn audit_payload(&self) -> Json {
        let mut map = Map::new();
        if !self.id.is_empty() {
            map.insert("$id".into(), Json::String(self.id.clone()));
        }
        if !self.sequence.is_empty() {
            map.insert("$sequence".into(), Json::String(self.sequence.clone()));
        }
        if !self.name.is_empty() {
            map.insert("name".into(), Json::String(self.name.clone()));
        }
        if !self.email.is_empty() {
            map.insert("email".into(), Json::String(self.email.clone()));
        }
        map.insert("type".into(), Json::String("keyProject".into()));
        Json::Object(map)
    }

    pub fn event_user_payload(&self) -> Json {
        json!({
            "$id": "",
            "status": true,
            "type": "keyProject",
            "email": self.email,
            "password": "",
            "name": self.name,
        })
    }
}

/// Verifies AWS Signature V4 and installs the signing key as the event actor.
///
/// Caches the verified credentials on `context.extensions` so operations that check
/// multiple scopes (e.g. `CopyObject` checking `files.write` then `files.read`)
/// verify the signature and payload hash at most once per request.
pub async fn authorize(context: &mut Context, scopes: &[&str]) -> S3Result<Actor> {
    let verified = if let Some(cached) = context.extensions.get::<auth::Verified>() {
        if !scopes.iter().any(|req| cached.scopes.iter().any(|s| s == req)) {
            return Err(S3Error::Appwrite(Error::with_message(
                ErrorType::GeneralUnauthorizedScope,
                "API key is missing required S3 storage scopes.",
            )));
        }
        cached.clone()
    } else {
        let verified = auth::verify(&context.request, &context.project, scopes).await?;
        context.extensions.insert(verified.clone());
        verified
    };
    let email = format!("app.{}@service.{}", context.project.id, context.hostname);
    let actor = Actor { id: verified.key.id, sequence: verified.key.sequence, name: verified.key.name, email };
    context.events.actor = Some(actor.event_user_payload());
    Ok(actor)
}

/// Splits `/v1/s3[/<bucket>[/<key>]]` into `(bucket_id, key)` after `rawurldecode`.
pub fn parts(request: &Request) -> (String, String) {
    let raw_path = php_std::url::parse_url(request.uri().as_bytes())
        .and_then(|u| u.path().map(|p| String::from_utf8_lossy(p.as_ref()).into_owned()))
        .unwrap_or_default();
    let decoded = auth::rawurldecode_str(&raw_path);
    if decoded == PREFIX {
        return (String::new(), String::new());
    }
    let tail = decoded.strip_prefix(PREFIX).unwrap_or(&decoded).trim_start_matches('/');
    match tail.split_once('/') {
        Some((bucket, key)) => (bucket.to_owned(), key.to_owned()),
        None => (tail.to_owned(), String::new()),
    }
}

/// Parses query string the way PHP's `parse_str` does (last value wins, `+` decoded as space).
pub fn parse_query_map(request: &Request) -> HashMap<String, String> {
    let raw = auth::raw_query_string(request);
    if raw.is_empty() {
        return HashMap::new();
    }
    let mut map = HashMap::new();
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let key = urldecode_plus(k);
        let val = urldecode_plus(v);
        map.insert(key, val);
    }
    map
}

fn urldecode_plus(s: &str) -> String {
    let replaced = s.replace('+', " ");
    auth::rawurldecode_str(&replaced)
}

pub fn query(request: &Request, key: &str, default: &str) -> String {
    parse_query_map(request).get(key).cloned().unwrap_or_else(|| default.to_owned())
}

pub fn has_query(request: &Request, key: &str) -> bool {
    parse_query_map(request).contains_key(key)
}

const ALLOWED_SUBRESOURCES: &[&str] = &[
    "X-Amz-Algorithm",
    "X-Amz-Content-Sha256",
    "X-Amz-Credential",
    "X-Amz-Date",
    "X-Amz-Expires",
    "X-Amz-Signature",
    "X-Amz-SignedHeaders",
    "acl",
    "continuation-token",
    "delete",
    "delimiter",
    "encoding-type",
    "fetch-owner",
    "list-type",
    "location",
    "marker",
    "max-keys",
    "partNumber",
    "prefix",
    "response-cache-control",
    "response-content-disposition",
    "response-content-encoding",
    "response-content-language",
    "response-content-type",
    "response-expires",
    "start-after",
    "uploadId",
    "uploads",
    "versionId",
    "x-id",
];

pub fn unsupported_subresource(request: &Request) -> bool {
    parse_query_map(request).keys().any(|k| !ALLOWED_SUBRESOURCES.contains(&k.as_str()))
}

pub fn request_body(request: &Request) -> S3Result<Bytes> {
    let payload = request.body();
    let content_sha256 = request.header_line_or("x-amz-content-sha256", "").trim().to_ascii_uppercase();
    if content_sha256.starts_with("STREAMING-") && content_sha256 != "STREAMING-UNSIGNED-PAYLOAD-TRAILER" {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Signed aws-chunked payloads are not supported.",
        )));
    }
    let content_encoding = request.header_line_or("content-encoding", "");
    if !AwsChunked::applies(&content_sha256, &content_encoding) {
        return Ok(payload.clone());
    }
    let declared = request.header_line_or("x-amz-decoded-content-length", "");
    let declared_len = if declared.is_empty() {
        None
    } else {
        Some(declared.trim().parse::<usize>().map_err(|_| {
            S3Error::Appwrite(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                "Invalid x-amz-decoded-content-length header.",
            ))
        })?)
    };
    Ok(Bytes::from(AwsChunked::decode(payload, declared_len)?))
}

/// Returns the decoded request body alongside the verified lowercase hex SHA-256
/// digest when the raw body was already verified by SigV4 (never for `aws-chunked`
/// payloads, whose decoded bytes differ from the wire payload).
pub fn request_body_with_sha256(context: &Context) -> S3Result<(Bytes, Option<String>)> {
    let content_sha256 = context.request.header_line_or("x-amz-content-sha256", "").trim().to_ascii_uppercase();
    let content_encoding = context.request.header_line_or("content-encoding", "");
    let chunked = AwsChunked::applies(&content_sha256, &content_encoding);
    let body = request_body(&context.request)?;
    let verified =
        if chunked { None } else { context.extensions.get::<auth::Verified>().and_then(|v| v.payload_sha256.clone()) };
    Ok((body, verified))
}

fn body_for_device(body: Bytes, sha256: Option<String>) -> Body {
    match sha256 {
        Some(hash) => Body::from_bytes_with_sha256(body, hash),
        None => Body::from(body),
    }
}

pub async fn hash_md5_async(body: &Bytes) -> S3Result<String> {
    if body.len() < auth::BLOCKING_HASH_THRESHOLD {
        return Ok(md5_hex(body));
    }
    let owned = body.clone();
    Ok(auth::run_blocking_hash(move || md5_hex(&owned), "object MD5").await?)
}

/// Computes `(etag_md5, checksum_sha256)` for a multipart part, reusing any
/// pre-verified SHA-256 and offloading large parts to the blocking pool.
pub async fn hash_part_digests(body: &Bytes, verified_sha256: Option<String>) -> S3Result<(String, String)> {
    if body.len() < auth::BLOCKING_HASH_THRESHOLD {
        let etag = md5_hex(body);
        let checksum = verified_sha256.unwrap_or_else(|| auth::sha256_hex(body));
        return Ok((etag, checksum));
    }
    let owned = body.clone();
    Ok(auth::run_blocking_hash(
        move || {
            let etag = md5_hex(&owned);
            let checksum = verified_sha256.unwrap_or_else(|| auth::sha256_hex(&owned));
            (etag, checksum)
        },
        "multipart part",
    )
    .await?)
}

pub fn is_folder_marker(key: &str) -> bool {
    !key.is_empty() && key.ends_with('/')
}

pub fn object_path(key: &str) -> S3Result<(String, String)> {
    let (folder, name) = match key.rfind('/') {
        Some(idx) => (&key[..=idx], &key[idx + 1..]),
        None => ("", key),
    };
    let validator = Folder;
    if name.is_empty() || !validator.is_valid(&Json::String(folder.to_owned())) {
        return Err(S3Error::Appwrite(Error::with_message(ErrorType::GeneralArgumentInvalid, validator.description())));
    }
    Ok((Folder::normalize(folder), name.to_owned()))
}

pub fn new_object_path(key: &str) -> S3Result<(String, String)> {
    let (folder, name) = object_path(key)?;
    let validator = UnrestrictedFilename;
    if !validator.is_valid(&Json::String(name.clone())) {
        return Err(S3Error::Appwrite(Error::with_message(ErrorType::GeneralArgumentInvalid, validator.description())));
    }
    Ok((folder, name))
}

pub fn object_key(file: &Document) -> String {
    let folder = file.string_or_empty(file_attr::FOLDER);
    let name = file.get(file_attr::NAME).map(to_text).filter(|s| !s.is_empty()).unwrap_or_else(|| file.id().to_owned());
    format!("{folder}{name}")
}

/// Validates and loads an enabled S3-compatible bucket (`Base::bucket()`).
pub async fn bucket(db: &Database, bucket_id: &str) -> S3Result<Document> {
    if !uid().is_valid(&Value::from(bucket_id)) {
        return Err(S3Error::Appwrite(Error::new(ErrorType::StorageBucketNotFound)));
    }
    let doc = db.authorization().skip(db.get_document(schema::BUCKETS, bucket_id, Vec::new(), false)).await?;
    if doc.is_empty() || !bool_attr(&doc, bucket_attr::ENABLED, true) {
        return Err(S3Error::Appwrite(Error::new(ErrorType::StorageBucketNotFound)));
    }
    if bool_attr(&doc, bucket_attr::ENCRYPTION, true)
        || doc.string(bucket_attr::COMPRESSION).as_deref().unwrap_or("none") != "none"
        || bool_attr(&doc, bucket_attr::STRIP_METADATA, false)
    {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "S3 access requires a bucket with encryption, compression and metadata stripping disabled.",
        )));
    }
    Ok(doc)
}

pub fn bool_attr(doc: &Document, key: &str, default: bool) -> bool {
    match doc.get(key) {
        None | Some(Value::Null) => default,
        Some(v) => v.truthy(),
    }
}

pub fn int_attr(doc: &Document, key: &str, default: i64) -> i64 {
    match doc.get(key) {
        None | Some(Value::Null) => default,
        Some(v) => to_long(v),
    }
}

/// Storage path `<root>/<bucketId>/<sharded fileId.ext>` (`Base::path()`).
pub fn storage_path(device: &dyn Device, bucket: &Document, file_id: &str, key: &str) -> String {
    let ext = path_extension(key);
    let ext = if ext.is_empty() { "bin" } else { ext };
    let base_path = device.path(&format!("{file_id}.{ext}"));
    insert_bucket_after_root(&base_path, device.root(), bucket.id())
}

/// Resolves content type from client header, extension table, `storage-formats` and content sniffing.
pub fn content_type(name: &str, raw_content_type: &str, body: &[u8]) -> String {
    let mut ct = raw_content_type.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    if ct == "binary/octet-stream" {
        ct = "application/octet-stream".to_owned();
    }

    let ext = path_extension(name).to_ascii_lowercase();
    let format = formats::extension_mime(&ext);

    if !ct.is_empty() && ct != "application/octet-stream" {
        if let Some(fmt) = format
            && formats::AMBIGUOUS.contains(&ct.as_str())
        {
            return fmt.to_owned();
        }
        return ct;
    }

    if let Some(mapped) = mime_by_extension(&ext) {
        return mapped.to_owned();
    }

    if !body.is_empty() {
        let detected = utopia_storage::mime::detect(body);
        if !detected.is_empty() {
            if let Some(fmt) = format
                && formats::AMBIGUOUS.contains(&detected)
            {
                return fmt.to_owned();
            }
            return detected.to_owned();
        }
    }

    format.unwrap_or("application/octet-stream").to_owned()
}

fn mime_by_extension(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "css" => "text/css",
        "csv" => "text/csv",
        "gif" => "image/gif",
        "htm" | "html" => "text/html",
        "ico" => "image/x-icon",
        "jpeg" | "jpg" => "image/jpeg",
        "js" => "text/javascript",
        "json" => "application/json",
        "m4v" => "video/x-m4v",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "txt" => "text/plain",
        "wasm" => "application/wasm",
        "webm" => "video/webm",
        "webp" => "image/webp",
        "xml" => "application/xml",
        "zip" => "application/zip",
        _ => return None,
    })
}

/// Plan per-file limit or platform `_APP_STORAGE_LIMIT` (`Base::maximumFileSize()`).
pub fn maximum_file_size(context: &Context) -> i64 {
    max_file_size_limit(context)
}

/// Effective bucket per-file limit (`Base::bucketFileSize()`).
pub fn bucket_file_size(context: &Context, bucket: &Document) -> i64 {
    let bucket_max = int_attr(bucket, bucket_attr::MAXIMUM_FILE_SIZE, 0);
    if bucket_max != 0 {
        return bucket_max;
    }
    let platform = utopia_system::env("_APP_STORAGE_LIMIT").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    maximum_file_size(context).min(platform)
}

pub fn validate_file_constraints(context: &Context, bucket: &Document, name: &str, size: usize) -> S3Result<()> {
    let max_size = bucket_file_size(context, bucket);
    if max_size > 0 && (size as i64) > max_size {
        return Err(S3Error::Appwrite(Error::with_message(ErrorType::StorageInvalidFileSize, "File size not allowed")));
    }

    let allowed = allowed_extensions(bucket);
    if !allowed.is_empty() {
        let ext = path_extension(name).to_ascii_lowercase();
        if ext.is_empty() || !allowed.iter().any(|a| a == &ext) {
            return Err(S3Error::Appwrite(Error::with_message(
                ErrorType::StorageFileTypeUnsupported,
                "File extension not allowed",
            )));
        }
    }
    Ok(())
}

pub fn validate_content(bucket: &Document, name: &str, body: &[u8]) -> S3Result<()> {
    let allowed = allowed_extensions(bucket);
    let ext = path_extension(name).to_ascii_lowercase();
    if allowed.is_empty() || formats::signature_mimes(&ext).is_none() {
        return Ok(());
    }
    let mime = utopia_storage::mime::detect(body);
    let mut allowed_mimes: Vec<&str> = Vec::new();
    for ext in &allowed {
        if let Some(sigs) = formats::signature_mimes(ext) {
            allowed_mimes.extend_from_slice(sigs);
        }
    }
    if !allowed_mimes.contains(&mime) {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::StorageFileTypeUnsupported,
            "File content type not allowed",
        )));
    }
    Ok(())
}

pub fn validate_antivirus(bucket: &Document, device: &dyn Device, size: usize) -> S3Result<()> {
    if utopia_system::env_or("_APP_STORAGE_ANTIVIRUS", "") == "enabled"
        && bool_attr(bucket, bucket_attr::ANTIVIRUS, true)
        && size <= APP_LIMIT_ANTIVIRUS
        && device.kind() == DeviceType::Local
    {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "S3 writes require a bucket with antivirus disabled.",
        )));
    }
    Ok(())
}

pub fn validate_copy_size(context: &Context, bucket: &Document, source_file: &Document) -> S3Result<()> {
    let max_size = bucket_file_size(context, bucket);
    let source_size = int_attr(source_file, file_attr::SIZE_ORIGINAL, 0);
    if max_size > 0 && source_size > max_size {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::StorageInvalidFileSize,
            "Copied file size not allowed",
        )));
    }
    Ok(())
}

fn allowed_extensions(bucket: &Document) -> Vec<String> {
    match bucket.get(bucket_attr::ALLOWED_FILE_EXTENSIONS) {
        Some(Value::Array(items)) => {
            items.values().map(|v| to_text(v).trim_start_matches('.').to_ascii_lowercase()).collect()
        }
        _ => Vec::new(),
    }
}

/// Extracts `x-amz-meta-*` and HTTP object metadata headers (`Base::requestObjectMetadata()`).
pub fn request_object_metadata(request: &Request) -> Map<String, Json> {
    let mut user_meta = Map::new();
    for (name, values) in request.headers().iter() {
        let lower = name.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("x-amz-meta-") {
            user_meta.insert(rest.to_owned(), Json::String(values.join(",")));
        }
    }

    let mut metadata = Map::new();
    metadata.insert("userMetadata".into(), Json::Object(user_meta));

    for (header, attr) in [
        ("cache-control", "cacheControl"),
        ("content-disposition", "contentDisposition"),
        ("content-language", "contentLanguage"),
        ("expires", "expires"),
    ] {
        let val = request.header_line_or(header, "");
        if !val.is_empty() {
            metadata.insert(attr.into(), Json::String(val));
        }
    }

    let encodings: Vec<String> = request
        .header_line_or("content-encoding", "")
        .split(',')
        .map(str::trim)
        .filter(|e| !e.is_empty() && !e.eq_ignore_ascii_case("aws-chunked"))
        .map(str::to_owned)
        .collect();
    if !encodings.is_empty() {
        metadata.insert("contentEncoding".into(), Json::String(encodings.join(", ")));
    }

    metadata
}

// A bucket can become S3-compatible after a native upload.
fn plain_format(file: &Document) -> bool {
    file.string_or_empty(file_attr::OPENSSL_CIPHER).is_empty()
        && matches!(file.string_or_empty(file_attr::ALGORITHM).as_str(), "" | "none")
}

pub async fn is_raw(device: &dyn Device, file: &Document) -> S3Result<bool> {
    if plain_format(file) {
        return Ok(true);
    }

    // Earlier S3 overwrites kept the format fields but wrote a new path.
    // Native uploads use the file ID. Key rotation can change the path,
    // but keeps an envelope. Compression can offset encryption overhead.
    let path = file.string_or_empty(file_attr::PATH);
    let Some((stem, _)) = path.rsplit('/').next().and_then(|name| name.rsplit_once('.')) else {
        return Ok(false);
    };
    if stem.is_empty() || file.id().is_empty() || stem == file.id() {
        return Ok(false);
    }
    if !file.string_or_empty(file_attr::OPENSSL_CIPHER).is_empty() && stored_metadata(file).contains_key("encryption") {
        return Ok(false);
    }

    // A missing Content-Length can appear as zero on S3.
    let size = int_attr(file, file_attr::SIZE_ORIGINAL, -1);
    Ok(size > 0 && device.file_size(&path).await? == size as u64)
}

pub async fn copy_bytes(
    context: &Context,
    device: &Arc<dyn Device>,
    file: &Document,
    range: Option<(i64, i64)>,
    raw: bool,
) -> S3Result<Bytes> {
    if raw {
        let path = file.string_or_empty(file_attr::PATH);
        let (offset, length) = range.map_or((0, None), |(start, end)| (start as u64, Some((end - start + 1) as u64)));
        return Ok(device.read(&path, offset, length, None, None).await?.bytes().await?);
    }

    let expected = range.map_or_else(|| int_attr(file, file_attr::SIZE_ORIGINAL, 0), |(start, end)| end - start + 1);
    let bytes = match appwrite_storage::original(context, device.clone(), file, range).await? {
        appwrite_storage::Contents::Whole(bytes) => bytes,
        appwrite_storage::Contents::Streamed { first, mut rest, .. } => {
            let mut data = first.to_vec();
            while let Some(chunk) = rest.recv().await {
                data.extend_from_slice(&chunk?);
            }
            Bytes::from(data)
        }
    };
    if bytes.len() as i64 != expected {
        return Err(S3Error::Internal("Unexpected copy source length.".into()));
    }
    Ok(bytes)
}

// S3 writes plain bytes even when replacing a native upload.
fn reset_storage_format(attrs: &mut Document) {
    attrs.put(file_attr::ALGORITHM, Value::from("none"));
    attrs.put(file_attr::OPENSSL_VERSION, Value::Null);
    attrs.put(file_attr::OPENSSL_CIPHER, Value::Null);
    attrs.put(file_attr::OPENSSL_TAG, Value::Null);
    attrs.put(file_attr::OPENSSL_IV, Value::Null);
}

fn stored_metadata(file: &Document) -> Map<String, Json> {
    match file.json(file_attr::METADATA) {
        Some(Json::Object(map)) => map,
        Some(Json::String(s)) => serde_json::from_str(&s).unwrap_or_default(),
        _ => Map::new(),
    }
}

pub fn doc_metadata(file: &Document) -> Map<String, Json> {
    let mut metadata = stored_metadata(file);
    metadata.remove("encryption");
    metadata
}

pub fn object_lock_key(project_id: &str, bucket_id: &str, key: &str) -> String {
    format!("s3:object:{project_id}:{bucket_id}:{}", auth::sha256_hex(key.as_bytes()))
}

pub fn multipart_lock_key(project_id: &str, upload_id: &str) -> String {
    format!("s3:multipart:{project_id}:{upload_id}")
}

struct LockReleaseGuard {
    lock: Option<Distributed<Resend>>,
    key: String,
}

impl Drop for LockReleaseGuard {
    fn drop(&mut self) {
        if let Some(lock) = self.lock.take() {
            let key = std::mem::take(&mut self.key);
            utopia_async::spawn(async move {
                if let Err(e) = lock.release().await {
                    tracing::warn!(key, error = %e, "s3 lock release failed after cancellation");
                }
            });
        }
    }
}

/// Acquires a distributed lock (`ttl` 600s, `timeout` 120s) matching PHP's `$locks(...)`.
pub async fn with_lock<F, Fut, T>(
    state: &appwrite_core::platform::State,
    key: &str,
    ttl: i64,
    timeout: f64,
    f: F,
) -> S3Result<T>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = S3Result<T>>,
{
    let lock = Distributed::new(state.lock.leases(), key, ttl);
    match lock.acquire(Wait::from_secs_f64(timeout)).await {
        Ok(true) => {}
        Ok(false) => return Err(S3Error::Contention),
        Err(LockError::Contention(_)) => return Err(S3Error::Contention),
        Err(e) => return Err(S3Error::Internal(format!("Lock error for {key}: {e}"))),
    }
    let mut guard = LockReleaseGuard { lock: Some(lock), key: key.to_owned() };
    let result = f().await;
    if let Some(lock) = guard.lock.as_ref()
        && let Err(e) = lock.release().await
    {
        tracing::warn!(key, error = %e, "s3 lock release failed");
    }
    guard.lock = None;
    result
}

/// Exact byte-for-byte object lookup by key (`Base::findObject()`).
pub async fn find_object(db: &Database, bucket: &Document, key: &str) -> S3Result<Option<Document>> {
    let collection = schema::bucket_collection(&sequence_text(bucket));
    let (folder, name) = object_path(key)?;
    let mut cursor: Option<Document> = None;

    loop {
        let mut queries = vec![
            Query::equal(file_attr::FOLDER, [folder.as_str()]),
            Query::equal(file_attr::NAME, [name.as_str()]),
            Query::order_asc("$sequence", None),
            Query::limit(FIND_OBJECT_PAGE),
        ];
        if let Some(after) = &cursor {
            queries.push(Query::cursor_after(after));
        }

        let files = db.authorization().skip(db.find(&collection, queries, PermissionType::Read)).await?;
        let count = files.len() as i64;
        for file in &files {
            if file.string_or_empty(file_attr::FOLDER) == folder && file.string_or_empty(file_attr::NAME) == name {
                return Ok(Some(file.clone()));
            }
        }
        if count < FIND_OBJECT_PAGE {
            return Ok(None);
        }
        cursor = files.into_iter().last();
    }
}

pub async fn get_object(db: &Database, bucket: &Document, key: &str) -> S3Result<Document> {
    find_object(db, bucket, key).await?.ok_or_else(|| S3Error::Appwrite(Error::new(ErrorType::StorageFileNotFound)))
}

/// Keeps the oldest file per key (input ordered by `$sequence` asc).
pub fn unique_objects(files: Vec<Document>) -> Vec<Document> {
    let mut seen: IndexMap<String, Document> = IndexMap::new();
    for file in files {
        seen.entry(object_key(&file)).or_insert(file);
    }
    seen.into_values().collect()
}

pub async fn create_bucket(context: &Context, db: &Database, bucket_id: &str) -> S3Result<()> {
    let validator = uid();
    if !validator.is_valid(&Value::from(bucket_id)) {
        return Err(S3Error::Appwrite(Error::with_message(ErrorType::GeneralArgumentInvalid, validator.description())));
    }

    let mut doc = Document::empty();
    doc.put("$id", Value::from(bucket_id));
    doc.put("$collection", Value::from(schema::BUCKETS));
    doc.put("$permissions", list(std::iter::empty()));
    doc.put(bucket_attr::NAME, Value::from(bucket_id));
    doc.put(bucket_attr::MAXIMUM_FILE_SIZE, Value::Int(maximum_file_size(context)));
    doc.put(bucket_attr::ALLOWED_FILE_EXTENSIONS, list(std::iter::empty()));
    doc.put(bucket_attr::FILE_SECURITY, Value::Bool(false));
    doc.put(bucket_attr::ENABLED, Value::Bool(true));
    doc.put(bucket_attr::COMPRESSION, Value::from("none"));
    doc.put(bucket_attr::ENCRYPTION, Value::Bool(false));
    doc.put(bucket_attr::ANTIVIRUS, Value::Bool(false));
    doc.put(bucket_attr::TRANSFORMATIONS, Value::Bool(true));
    doc.put(bucket_attr::STRIP_METADATA, Value::Bool(false));
    doc.put(bucket_attr::SEARCH, Value::from(bucket_id));

    if let Err(err) = db.authorization().skip(db.create_document(schema::BUCKETS, doc)).await {
        if err.is_a(utopia_database::error::Kind::Duplicate) {
            return Err(S3Error::Appwrite(Error::new(ErrorType::StorageBucketAlreadyExists)));
        }
        return Err(err.into());
    }

    let bucket = db.authorization().skip(db.get_document(schema::BUCKETS, bucket_id, Vec::new(), false)).await?;
    let collection_id = schema::bucket_collection(&sequence_text(&bucket));
    let collection = files_collection(&collection_id, Vec::new(), false)?;
    if let Err(err) = db.authorization().skip(db.create_collection(collection)).await {
        let _ = db.authorization().skip(db.delete_document(schema::BUCKETS, bucket_id)).await;
        return Err(err.into());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn put_object_locked(
    context: &Context,
    db: &Database,
    device: &Arc<dyn Device>,
    bucket: &Document,
    key: &str,
    body: Bytes,
    verified_sha256: Option<String>,
    raw_content_type: &str,
    metadata: Map<String, Json>,
) -> S3Result<(Document, &'static str)> {
    validate_antivirus(bucket, device.as_ref(), body.len())?;
    let lock_key = object_lock_key(&context.project.id, bucket.id(), key);
    with_lock(&context.state, &lock_key, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
        let existing = find_object(db, bucket, key).await?;
        let is_create = existing.is_none();
        let file = put_object(
            context,
            db,
            device,
            bucket,
            key,
            existing.as_ref(),
            body,
            verified_sha256,
            raw_content_type,
            metadata,
        )
        .await?;
        Ok((file, if is_create { "create" } else { "update" }))
    })
    .await
}

/// Copies an existing object to `key`, preferring server-side `device.copy()` (zero bytes
/// buffered in Appwrite RAM) whenever the source is raw/unencoded and the destination bucket
/// does not require magic-byte content sniffing. Falls back to read+write otherwise.
///
/// When `same_object` is true (`source_bucket == bucket && source_key == key`), the source
/// document is re-resolved from `existing` *inside* the destination lock so concurrent
/// overwrites cannot be silently reverted by a stale pre-lock snapshot.
#[expect(
    clippy::too_many_arguments,
    reason = "CopyObject coordinates source resolution, metadata directive, and lock-scoped commit"
)]
pub async fn copy_object_locked(
    context: &Context,
    db: &Database,
    device: &Arc<dyn Device>,
    bucket: &Document,
    key: &str,
    source_file: &Document,
    same_object: bool,
    replace_metadata: bool,
    request_metadata: Map<String, Json>,
) -> S3Result<(Document, &'static str)> {
    let (_, target_name) = object_path(key)?;
    let needs_sniffing = !allowed_extensions(bucket).is_empty()
        && formats::signature_mimes(&path_extension(&target_name).to_ascii_lowercase()).is_some();

    let can_server_copy = |src: &Document, source_raw: bool| -> (String, String, i64, String, bool) {
        let source_path = src.string_or_empty(file_attr::PATH);
        let source_ct = src.string(file_attr::MIME_TYPE).unwrap_or_else(|| "application/octet-stream".to_owned());
        let source_size = int_attr(src, file_attr::SIZE_ORIGINAL, -1);
        let source_etag = src.string_or_empty(file_attr::SIGNATURE);
        let ct_known_without_body = {
            let normalized = source_ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
            let ext = path_extension(&target_name).to_ascii_lowercase();
            (!normalized.is_empty() && normalized != "application/octet-stream" && normalized != "binary/octet-stream")
                || mime_by_extension(&ext).is_some()
                || source_size == 0
        };
        let eligible =
            source_raw && !source_etag.is_empty() && source_size >= 0 && !needs_sniffing && ct_known_without_body;
        (source_path, source_ct, source_size, source_etag, eligible)
    };

    if same_object {
        let lock_key = object_lock_key(&context.project.id, bucket.id(), key);
        return with_lock(&context.state, &lock_key, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
            let existing = find_object(db, bucket, key).await?.ok_or_else(|| {
                S3Error::Appwrite(Error::with_message(ErrorType::StorageFileNotFound, "File not found."))
            })?;
            validate_copy_size(context, bucket, &existing)?;
            let metadata = if replace_metadata { request_metadata } else { doc_metadata(&existing) };
            let raw = is_raw(device.as_ref(), &existing).await?;
            let (source_path, source_ct, source_size, source_etag, eligible) = can_server_copy(&existing, raw);
            if eligible {
                let size_usize = source_size as usize;
                validate_antivirus(bucket, device.as_ref(), size_usize)?;
                let folder = existing.string_or_empty(file_attr::FOLDER);
                let name = existing.string_or_empty(file_attr::NAME);
                let file_id = if existing.id().is_empty() { unique_id() } else { existing.id().to_owned() };
                validate_file_constraints(context, bucket, &name, size_usize)?;

                let path = storage_path(device.as_ref(), bucket, &unique_id(), &name);
                let resolved_ct = content_type(&name, &source_ct, &[]);
                copy_blob_server_side(device.as_ref(), &source_path, &path).await?;
                let file = commit_object_document(
                    context,
                    db,
                    device,
                    bucket,
                    true,
                    &file_id,
                    &folder,
                    &name,
                    &path,
                    &source_path,
                    &source_etag,
                    &resolved_ct,
                    source_size,
                    metadata,
                )
                .await?;
                return Ok((file, "update"));
            }

            let source_bytes = copy_bytes(context, device, &existing, None, raw).await?;
            let file =
                put_object(context, db, device, bucket, key, Some(&existing), source_bytes, None, &source_ct, metadata)
                    .await?;
            Ok((file, "update"))
        })
        .await;
    }

    let metadata = if replace_metadata { request_metadata } else { doc_metadata(source_file) };
    let raw = is_raw(device.as_ref(), source_file).await?;
    let (source_path, source_ct, source_size, source_etag, eligible) = can_server_copy(source_file, raw);

    if eligible {
        let size_usize = source_size as usize;
        validate_antivirus(bucket, device.as_ref(), size_usize)?;
        let lock_key = object_lock_key(&context.project.id, bucket.id(), key);
        return with_lock(&context.state, &lock_key, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
            let existing = find_object(db, bucket, key).await?;
            let is_create = existing.is_none();
            let (folder, name) = match existing.as_ref() {
                None => new_object_path(key)?,
                Some(doc) => (doc.string_or_empty(file_attr::FOLDER), doc.string_or_empty(file_attr::NAME)),
            };
            let file_id =
                existing.as_ref().map(|d| d.id().to_owned()).filter(|id| !id.is_empty()).unwrap_or_else(unique_id);
            validate_file_constraints(context, bucket, &name, size_usize)?;

            let previous_path = existing.as_ref().map(|d| d.string_or_empty(file_attr::PATH)).unwrap_or_default();
            let path = match existing.as_ref() {
                None => storage_path(device.as_ref(), bucket, &file_id, &name),
                Some(_) => storage_path(device.as_ref(), bucket, &unique_id(), &name),
            };
            let resolved_ct = content_type(&name, &source_ct, &[]);
            copy_blob_server_side(device.as_ref(), &source_path, &path).await?;

            let file = commit_object_document(
                context,
                db,
                device,
                bucket,
                existing.is_some(),
                &file_id,
                &folder,
                &name,
                &path,
                &previous_path,
                &source_etag,
                &resolved_ct,
                source_size,
                metadata,
            )
            .await?;
            Ok((file, if is_create { "create" } else { "update" }))
        })
        .await;
    }

    let source_bytes = copy_bytes(context, device, source_file, None, raw).await?;
    put_object_locked(context, db, device, bucket, key, source_bytes, None, &source_ct, metadata).await
}

async fn copy_blob_server_side(device: &dyn Device, source_path: &str, target_path: &str) -> S3Result<()> {
    match device.copy(source_path, target_path, None, utopia_storage::COPY_CHUNK_SIZE).await {
        Ok(true) => Ok(()),
        Ok(false) => {
            discard(device, target_path).await;
            Err(S3Error::Appwrite(Error::with_message(ErrorType::GeneralServerError, "Failed to save object.")))
        }
        Err(utopia_storage::Error::NotFound { .. }) => {
            Err(S3Error::Appwrite(Error::with_message(ErrorType::StorageFileNotFound, "File not found.")))
        }
        Err(err) => {
            tracing::error!(source = source_path, target = target_path, error = %err, "s3 server-side copy failed");
            discard(device, target_path).await;
            Err(S3Error::Appwrite(Error::with_message(ErrorType::GeneralServerError, "Failed to save object.")))
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn put_object(
    context: &Context,
    db: &Database,
    device: &Arc<dyn Device>,
    bucket: &Document,
    key: &str,
    existing: Option<&Document>,
    body: Bytes,
    verified_sha256: Option<String>,
    raw_content_type: &str,
    metadata: Map<String, Json>,
) -> S3Result<Document> {
    let (folder, name) = match existing {
        None => new_object_path(key)?,
        Some(doc) => (doc.string_or_empty(file_attr::FOLDER), doc.string_or_empty(file_attr::NAME)),
    };
    let file_id = existing.map(|d| d.id().to_owned()).filter(|id| !id.is_empty()).unwrap_or_else(unique_id);
    let body_len = body.len();
    validate_file_constraints(context, bucket, &name, body_len)?;
    validate_content(bucket, &name, &body)?;

    let previous_path = existing.map(|d| d.string_or_empty(file_attr::PATH)).unwrap_or_default();
    let path = match existing {
        None => storage_path(device.as_ref(), bucket, &file_id, &name),
        Some(_) => storage_path(device.as_ref(), bucket, &unique_id(), &name),
    };
    let resolved_ct = content_type(&name, raw_content_type, &body);
    let etag = hash_md5_async(&body).await?;

    device
        .write(&path, body_for_device(body, verified_sha256), &resolved_ct)
        .await
        .map_err(|_| S3Error::Appwrite(Error::with_message(ErrorType::GeneralServerError, "Failed to save object.")))?;

    commit_object_document(
        context,
        db,
        device,
        bucket,
        existing.is_some(),
        &file_id,
        &folder,
        &name,
        &path,
        &previous_path,
        &etag,
        &resolved_ct,
        body_len as i64,
        metadata,
    )
    .await
}

#[expect(
    clippy::too_many_arguments,
    reason = "Persisting an S3 object document takes the resolved attributes and reclaim path"
)]
async fn commit_object_document(
    context: &Context,
    db: &Database,
    device: &Arc<dyn Device>,
    bucket: &Document,
    is_update: bool,
    file_id: &str,
    folder: &str,
    name: &str,
    path: &str,
    previous_path: &str,
    etag: &str,
    resolved_ct: &str,
    size: i64,
    metadata: Map<String, Json>,
) -> S3Result<Document> {
    // S3 objects are stored uncompressed and unencrypted (`algorithm: "none"`), so the stored size
    // equals the uploaded byte count without needing an extra backend `HEAD` round-trip.
    let size_actual = size;
    let collection = schema::bucket_collection(&sequence_text(bucket));
    let search = format!("{file_id} {folder} {name}");
    let meta_val = Value::from_json(&Json::Object(metadata));

    let write_res = if is_update {
        let mut attrs = Document::empty();
        attrs.put(file_attr::NAME, Value::from(name));
        attrs.put(file_attr::FOLDER, Value::from(folder));
        attrs.put(file_attr::PATH, Value::from(path));
        attrs.put(file_attr::SIGNATURE, Value::from(etag));
        attrs.put(file_attr::MIME_TYPE, Value::from(resolved_ct));
        attrs.put(file_attr::SIZE_ORIGINAL, Value::Int(size));
        attrs.put(file_attr::SIZE_ACTUAL, Value::Int(size_actual));
        attrs.put(file_attr::SEARCH, Value::from(search.as_str()));
        attrs.put(file_attr::METADATA, meta_val);
        reset_storage_format(&mut attrs);
        db.authorization().skip(db.update_document(&collection, file_id, attrs)).await
    } else {
        let mut doc = Document::empty();
        doc.put("$id", Value::from(file_id));
        doc.put("$permissions", list(std::iter::empty()));
        doc.put(file_attr::BUCKET_ID, Value::from(bucket.id()));
        let bucket_seq = sequence_text(bucket);
        doc.put(file_attr::BUCKET_INTERNAL_ID, Value::from(bucket_seq.as_str()));
        doc.put(file_attr::NAME, Value::from(name));
        doc.put(file_attr::FOLDER, Value::from(folder));
        doc.put(file_attr::PATH, Value::from(path));
        doc.put(file_attr::SIGNATURE, Value::from(etag));
        doc.put(file_attr::MIME_TYPE, Value::from(resolved_ct));
        doc.put(file_attr::SIZE_ORIGINAL, Value::Int(size));
        doc.put(file_attr::SIZE_ACTUAL, Value::Int(size_actual));
        doc.put(file_attr::SEARCH, Value::from(search.as_str()));
        doc.put(file_attr::METADATA, meta_val);
        doc.put(file_attr::ALGORITHM, Value::from("none"));
        doc.put(file_attr::COMMENT, Value::from(""));
        doc.put(file_attr::CHUNKS_TOTAL, Value::Int(1));
        doc.put(file_attr::CHUNKS_UPLOADED, Value::Int(1));
        db.authorization().skip(db.create_document(&collection, doc)).await
    };

    let file = match write_res {
        Ok(file) => file,
        Err(err) => {
            discard(device.as_ref(), path).await;
            return Err(err.into());
        }
    };

    if !previous_path.is_empty() && previous_path != path {
        reclaim(context, device.as_ref(), previous_path).await;
    }

    Ok(file)
}

#[allow(clippy::too_many_arguments)]
async fn create_object_document(
    db: &Database,
    bucket: &Document,
    folder: &str,
    name: &str,
    file_id: &str,
    path: &str,
    etag: &str,
    raw_content_type: &str,
    size: i64,
    chunks_total: i64,
    metadata: Map<String, Json>,
) -> S3Result<Document> {
    let resolved_ct = content_type(name, raw_content_type, &[]);
    // Multipart S3 objects are stored uncompressed and unencrypted (`algorithm: "none"`), so
    // `size` (sum of part sizes) equals the stored size without an extra backend `HEAD`.
    let size_actual = size;
    let collection = schema::bucket_collection(&sequence_text(bucket));
    let search = format!("{file_id} {folder} {name}");
    let meta_val = Value::from_json(&Json::Object(metadata));

    let mut doc = Document::empty();
    doc.put("$id", Value::from(file_id));
    doc.put("$permissions", list(std::iter::empty()));
    doc.put(file_attr::BUCKET_ID, Value::from(bucket.id()));
    let bucket_seq = sequence_text(bucket);
    doc.put(file_attr::BUCKET_INTERNAL_ID, Value::from(bucket_seq.as_str()));
    doc.put(file_attr::NAME, Value::from(name));
    doc.put(file_attr::FOLDER, Value::from(folder));
    doc.put(file_attr::PATH, Value::from(path));
    doc.put(file_attr::SIGNATURE, Value::from(etag));
    doc.put(file_attr::MIME_TYPE, Value::from(resolved_ct.as_str()));
    doc.put(file_attr::SIZE_ORIGINAL, Value::Int(size));
    doc.put(file_attr::SIZE_ACTUAL, Value::Int(size_actual));
    doc.put(file_attr::ALGORITHM, Value::from("none"));
    doc.put(file_attr::COMMENT, Value::from(""));
    doc.put(file_attr::CHUNKS_TOTAL, Value::Int(chunks_total));
    doc.put(file_attr::CHUNKS_UPLOADED, Value::Int(chunks_total));
    doc.put(file_attr::SEARCH, Value::from(search.as_str()));
    doc.put(file_attr::METADATA, meta_val.clone());

    match db.authorization().skip(db.create_document(&collection, doc)).await {
        Ok(created) => Ok(created),
        Err(err) if err.is_a(utopia_database::error::Kind::Duplicate) => {
            let mut update = Document::empty();
            update.put(file_attr::NAME, Value::from(name));
            update.put(file_attr::FOLDER, Value::from(folder));
            update.put(file_attr::PATH, Value::from(path));
            update.put(file_attr::SIGNATURE, Value::from(etag));
            update.put(file_attr::MIME_TYPE, Value::from(resolved_ct.as_str()));
            update.put(file_attr::SIZE_ORIGINAL, Value::Int(size));
            update.put(file_attr::SIZE_ACTUAL, Value::Int(size_actual));
            update.put(file_attr::CHUNKS_TOTAL, Value::Int(chunks_total));
            update.put(file_attr::CHUNKS_UPLOADED, Value::Int(chunks_total));
            update.put(file_attr::SEARCH, Value::from(search.as_str()));
            update.put(file_attr::METADATA, meta_val);
            reset_storage_format(&mut update);
            Ok(db.authorization().skip(db.update_document(&collection, file_id, update)).await?)
        }
        Err(err) => Err(err.into()),
    }
}

pub async fn reclaim(context: &Context, device: &dyn Device, path: &str) {
    let msg = event::delete_resource_message(&context.project.message_payload(), DELETE_TYPE_FILES, path, "");
    if let Err(err) = context.state.publisher.publish(&context.state.config.queue_deletes, &msg).await {
        tracing::warn!(path, error = %err, "failed to queue deletion of replaced object version; deleting inline");
        discard(device, path).await;
    }
}

pub async fn discard(device: &dyn Device, path: &str) {
    match device.delete(path, false).await {
        Ok(true) => {}
        Ok(false) => {
            if matches!(device.exists(path).await, Ok(false)) {
                return;
            }
            tracing::error!(path, "orphaned object version: storage refused deletion");
        }
        Err(err) => {
            tracing::error!(path, error = %err, "orphaned object version");
        }
    }
}

// ---------------------------------------------------------------------------
// Multipart uploads (JSON state in `utopia-cache`, 100% wire-compatible with PHP)
// ---------------------------------------------------------------------------

fn multipart_state_key(project_id: &str, upload_id: &str) -> String {
    format!("s3.multipart.state.{project_id}.{upload_id}")
}

fn multipart_index_key(project_id: &str, bucket_id: &str) -> String {
    format!("s3.multipart.index.{project_id}.{bucket_id}")
}

async fn cache_load_string(context: &Context, key: &str, ttl: i64) -> Option<String> {
    match context.state.cache.load(key, ttl, "").await {
        Ok(Some(Php::Str(s))) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        _ => None,
    }
}

async fn save_multipart_upload(context: &Context, upload: &Map<String, Json>) -> S3Result<()> {
    let upload_id = upload.get("uploadId").and_then(Json::as_str).unwrap_or("");
    let encoded = serde_json::to_string(upload).map_err(|e| S3Error::Internal(e.to_string()))?;
    let key = multipart_state_key(&context.project.id, upload_id);
    context
        .state
        .cache
        .save(&key, &Php::from(encoded.as_str()), "", 0)
        .await
        .map_err(|e| S3Error::Internal(e.to_string()))?;
    Ok(())
}

pub async fn multipart_upload(context: &Context, upload_id: &str) -> S3Result<Map<String, Json>> {
    let key = multipart_state_key(&context.project.id, upload_id);
    let Some(raw) = cache_load_string(context, &key, MULTIPART_TTL).await else {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Multipart upload not found.",
        )));
    };
    match serde_json::from_str::<Json>(&raw) {
        Ok(Json::Object(map)) => Ok(map),
        _ => Err(S3Error::Internal("Corrupted multipart upload state in cache.".into())),
    }
}

pub async fn multipart_upload_for_bucket(
    context: &Context,
    upload_id: &str,
    bucket_id: &str,
    key: &str,
) -> S3Result<Map<String, Json>> {
    let upload = multipart_upload(context, upload_id).await?;
    let stored_bucket = upload.get("bucketId").and_then(Json::as_str).unwrap_or("");
    let stored_key = upload.get("requestedKey").and_then(Json::as_str);
    if stored_bucket != bucket_id || (!key.is_empty() && stored_key.is_some_and(|k| k != key)) {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Multipart upload not found.",
        )));
    }
    Ok(upload)
}

#[allow(clippy::too_many_arguments)]
pub async fn create_multipart_upload(
    context: &Context,
    db: &Database,
    device: &Arc<dyn Device>,
    bucket: &Document,
    key: &str,
    upload_id: &str,
    raw_content_type: &str,
    object_metadata: Map<String, Json>,
) -> S3Result<Map<String, Json>> {
    // Listing aborts the bucket's expired staging before more is created.
    let _ = get_multipart_uploads(context, db, device, bucket).await?;
    let existing = find_object(db, bucket, key).await?;
    let (folder, name) = match &existing {
        None => new_object_path(key)?,
        Some(doc) => (doc.string_or_empty(file_attr::FOLDER), doc.string_or_empty(file_attr::NAME)),
    };
    let file_id = unique_id();
    validate_file_constraints(context, bucket, &name, 0)?;
    let path = storage_path(device.as_ref(), bucket, &file_id, &name);
    let resolved_ct = content_type(&name, raw_content_type, &[]);
    let mut device_meta = utopia_storage::Metadata::default();
    device.prepare(&path, &resolved_ct, 2, &mut device_meta).await?;

    let mut device_json = Map::new();
    apply_device_metadata(&mut device_json, &device_meta);
    let initiated = OffsetDateTime::now_utc().format(&Rfc3339).unwrap_or_else(|_| xml::date(None));

    let mut upload = Map::new();
    upload.insert("uploadId".into(), Json::String(upload_id.to_owned()));
    upload.insert("bucketId".into(), Json::String(bucket.id().to_owned()));
    upload.insert("key".into(), Json::String(key.to_owned()));
    upload.insert("requestedKey".into(), Json::String(key.to_owned()));
    upload.insert("folder".into(), Json::String(folder));
    upload.insert("name".into(), Json::String(name));
    upload.insert("fileId".into(), Json::String(file_id));
    upload.insert("path".into(), Json::String(path));
    upload.insert("contentType".into(), Json::String(resolved_ct));
    upload.insert("metadata".into(), json!({ "object": object_metadata, "device": device_json }));
    upload.insert("parts".into(), Json::Object(Map::new()));
    upload.insert("initiated".into(), Json::String(initiated));

    save_multipart_upload(context, &upload).await?;
    let index_key = multipart_index_key(&context.project.id, bucket.id());
    context
        .state
        .cache
        .save(&index_key, &Php::from(upload_id), upload_id, 0)
        .await
        .map_err(|e| S3Error::Internal(e.to_string()))?;

    Ok(upload)
}

#[allow(clippy::too_many_arguments)]
pub async fn upload_multipart_part(
    context: &Context,
    device: &Arc<dyn Device>,
    bucket: &Document,
    mut upload: Map<String, Json>,
    part_number: i64,
    body: Bytes,
    etag: &str,
    checksum: &str,
) -> S3Result<Map<String, Json>> {
    if !(1..=MULTIPART_MAX_PARTS).contains(&part_number) {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            format!("Part number must be an integer between 1 and {MULTIPART_MAX_PARTS}."),
        )));
    }

    let part_key = part_number.to_string();
    if let Some(staged) = upload.get("parts").and_then(Json::as_object).and_then(|p| p.get(&part_key))
        && staged.get("checksum").and_then(Json::as_str) != Some(checksum)
    {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            format!(
                "Part {part_number} was already uploaded with different content. Start a new multipart upload to change it."
            ),
        )));
    }

    let mut total_size = body.len();
    if let Some(parts) = upload.get("parts").and_then(Json::as_object) {
        for (num_str, part) in parts {
            if num_str.parse::<i64>().ok() != Some(part_number) {
                total_size = total_size.saturating_add(part.get("size").and_then(Json::as_u64).unwrap_or(0) as usize);
            }
        }
    }
    let name = upload.get("name").or_else(|| upload.get("key")).and_then(Json::as_str).unwrap_or("").to_owned();
    validate_file_constraints(context, bucket, &name, total_size)?;
    if part_number == 1 {
        validate_content(bucket, &name, &body)?;
    }

    let mut meta_obj = upload.get("metadata").and_then(Json::as_object).cloned().unwrap_or_default();
    let mut device_json = meta_obj.get("device").and_then(Json::as_object).cloned().unwrap_or_default();
    let mut device_meta = to_device_metadata(&device_json);
    let existing_chunks = device_meta.chunks.unwrap_or(0);
    let chunks = 2_i64.max(existing_chunks + 2).max(part_number + 1);

    let path = upload.get("path").and_then(Json::as_str).unwrap_or("").to_owned();
    let ct = upload.get("contentType").and_then(Json::as_str).unwrap_or("application/octet-stream").to_owned();
    let body_len = body.len();
    device
        .upload(body_for_device(body, Some(checksum.to_owned())), &path, &ct, part_number, chunks, &mut device_meta)
        .await?;

    // Expiry may have aborted the staging while this part was written.
    let upload_id = upload.get("uploadId").and_then(Json::as_str).unwrap_or("").to_owned();
    if cache_load_string(context, &multipart_state_key(&context.project.id, &upload_id), MULTIPART_TTL).await.is_none()
    {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Multipart upload not found.",
        )));
    }

    apply_device_metadata(&mut device_json, &device_meta);
    meta_obj.insert("device".into(), Json::Object(device_json));
    upload.insert("metadata".into(), Json::Object(meta_obj));

    // PHP's `json_encode(['parts' => []])` encodes an empty parts map as JSON `[]`; coerce any
    // non-object value to an empty object so uploads initiated on PHP can continue on Rust.
    let parts_entry = upload.entry("parts").or_insert_with(|| Json::Object(Map::new()));
    if !parts_entry.is_object() {
        *parts_entry = Json::Object(Map::new());
    }
    let parts_map = parts_entry.as_object_mut().expect("parts coerced to object");
    parts_map.insert(part_key, json!({ "etag": etag, "checksum": checksum, "size": body_len }));

    save_multipart_upload(context, &upload).await?;
    Ok(upload)
}

pub fn get_multipart_parts(upload: &Map<String, Json>) -> Vec<MultipartPartEntry> {
    let mut sorted: BTreeMap<i64, MultipartPartEntry> = BTreeMap::new();
    if let Some(parts) = upload.get("parts").and_then(Json::as_object) {
        for (num_str, part) in parts {
            if let Ok(num) = num_str.parse::<i64>() {
                sorted.insert(
                    num,
                    MultipartPartEntry {
                        part_number: num,
                        etag: part.get("etag").and_then(Json::as_str).unwrap_or("").to_owned(),
                        size: part.get("size").and_then(Json::as_u64).unwrap_or(0),
                    },
                );
            }
        }
    }
    sorted.into_values().collect()
}

pub async fn get_multipart_uploads(
    context: &Context,
    db: &Database,
    device: &Arc<dyn Device>,
    bucket: &Document,
) -> S3Result<Vec<MultipartUploadEntry>> {
    let index_key = multipart_index_key(&context.project.id, bucket.id());
    let ids = context.state.cache.list(&index_key).await.unwrap_or_default();
    let mut uploads = Vec::new();
    for upload_id in ids {
        let state_key = multipart_state_key(&context.project.id, &upload_id);
        let Some(state) = cache_load_string(context, &state_key, MULTIPART_TTL).await else {
            expire_multipart_upload(context, db, device, bucket, &upload_id).await;
            continue;
        };
        if let Ok(Json::Object(upload)) = serde_json::from_str::<Json>(&state) {
            let key = upload
                .get("requestedKey")
                .or_else(|| upload.get("key"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_owned();
            let initiated = upload.get("initiated").and_then(Json::as_str).unwrap_or("").to_owned();
            uploads.push(MultipartUploadEntry { key, upload_id, initiated });
        }
    }
    Ok(uploads)
}

#[allow(clippy::too_many_arguments)]
pub async fn complete_multipart_upload(
    context: &Context,
    db: &Database,
    device: &Arc<dyn Device>,
    bucket: &Document,
    upload: Map<String, Json>,
    selected: BTreeMap<i64, String>,
) -> S3Result<(Document, Option<&'static str>)> {
    let parts = get_multipart_parts(&upload);
    let mut parts_by_num: HashMap<i64, MultipartPartEntry> = HashMap::new();
    for part in parts {
        parts_by_num.insert(part.part_number, part);
    }

    if selected.is_empty() {
        return Err(S3Error::Appwrite(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Multipart upload has no parts.",
        )));
    }

    let mut total_size: u64 = 0;
    let mut etag_bytes: Vec<u8> = Vec::new();
    for (expected, (&part_num, submitted_etag)) in (1i64..).zip(selected.iter()) {
        let Some(staged) = parts_by_num.get(&part_num) else {
            return Err(S3Error::Appwrite(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                "Multipart parts must be contiguous and start at part 1.",
            )));
        };
        if part_num != expected {
            return Err(S3Error::Appwrite(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                "Multipart parts must be contiguous and start at part 1.",
            )));
        }
        if staged.etag.as_bytes() != submitted_etag.as_bytes() {
            return Err(S3Error::Appwrite(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                format!("Multipart ETag does not match part {part_num}."),
            )));
        }
        if let Ok(raw) = hex::decode(&staged.etag) {
            etag_bytes.extend_from_slice(&raw);
        }
        total_size = total_size.saturating_add(staged.size);
    }

    let name = upload.get("name").or_else(|| upload.get("key")).and_then(Json::as_str).unwrap_or("").to_owned();
    validate_file_constraints(context, bucket, &name, total_size as usize)?;
    validate_antivirus(bucket, device.as_ref(), total_size as usize)?;

    let final_etag = format!("{}-{}", md5_hex(&etag_bytes), selected.len());
    let key = upload.get("requestedKey").or_else(|| upload.get("key")).and_then(Json::as_str).unwrap_or("").to_owned();
    let path = upload.get("path").and_then(Json::as_str).unwrap_or("").to_owned();
    let folder = upload.get("folder").and_then(Json::as_str).unwrap_or("").to_owned();
    let file_id_default = upload.get("fileId").and_then(Json::as_str).unwrap_or("").to_owned();
    let ct = upload.get("contentType").and_then(Json::as_str).unwrap_or("application/octet-stream").to_owned();
    let object_meta = upload
        .get("metadata")
        .and_then(Json::as_object)
        .and_then(|m| m.get("object"))
        .and_then(Json::as_object)
        .cloned()
        .unwrap_or_default();
    let device_json = upload
        .get("metadata")
        .and_then(Json::as_object)
        .and_then(|m| m.get("device"))
        .and_then(Json::as_object)
        .cloned()
        .unwrap_or_default();

    let lock_key = object_lock_key(&context.project.id, bucket.id(), &key);
    let result = with_lock(&context.state, &lock_key, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
        if let Some(committed) = find_object(db, bucket, &key).await?
            && committed.string_or_empty(file_attr::PATH) == path
        {
            return Ok((committed, None));
        }

        let mut device_meta = to_device_metadata(&device_json);
        if let Some(parts_map) = &mut device_meta.parts {
            parts_map.retain(|k, _| selected.contains_key(k));
        }

        let mut cleanup = true;
        let outcome: S3Result<(Document, Option<&'static str>)> = async {
            let finalized = device.finalize(&path, selected.len() as i64, &mut device_meta).await?;
            if !finalized {
                return Err(S3Error::Appwrite(Error::with_message(
                    ErrorType::GeneralServerError,
                    "Failed to finalize multipart upload.",
                )));
            }

            let existing = find_object(db, bucket, &key).await?;
            if existing.is_none() {
                new_object_path(&key)?;
            }
            let previous_path = existing.as_ref().map(|d| d.string_or_empty(file_attr::PATH)).unwrap_or_default();
            cleanup = previous_path != path;

            let target_id = existing.as_ref().map(|d| d.id().to_owned()).unwrap_or_else(|| file_id_default.clone());
            let file = create_object_document(
                db,
                bucket,
                &folder,
                &name,
                &target_id,
                &path,
                &final_etag,
                &ct,
                total_size as i64,
                selected.len() as i64,
                object_meta,
            )
            .await?;
            cleanup = false;

            if !previous_path.is_empty() && previous_path != path {
                reclaim(context, device.as_ref(), &previous_path).await;
            }
            Ok((file, Some(if existing.is_none() { "create" } else { "update" })))
        }
        .await;

        if outcome.is_err() && cleanup {
            discard(device.as_ref(), &path).await;
        }
        outcome
    })
    .await?;

    purge_multipart_upload(context, bucket.id(), upload.get("uploadId").and_then(Json::as_str).unwrap_or("")).await;
    Ok(result)
}

pub async fn delete_multipart_upload(
    context: &Context,
    device: &dyn Device,
    bucket: &Document,
    upload: &Map<String, Json>,
) -> S3Result<()> {
    let path = upload.get("path").and_then(Json::as_str).unwrap_or("");
    let device_upload_id = upload
        .get("metadata")
        .and_then(Json::as_object)
        .and_then(|m| m.get("device"))
        .and_then(Json::as_object)
        .and_then(|d| d.get("uploadId"))
        .and_then(Json::as_str)
        .unwrap_or("");
    if !path.is_empty() {
        let _ = device.abort(path, device_upload_id).await?;
    }
    purge_multipart_upload(context, bucket.id(), upload.get("uploadId").and_then(Json::as_str).unwrap_or("")).await;
    Ok(())
}

async fn expire_multipart_upload(
    context: &Context,
    db: &Database,
    device: &Arc<dyn Device>,
    bucket: &Document,
    upload_id: &str,
) {
    let state_key = multipart_state_key(&context.project.id, upload_id);
    let Some(raw) = cache_load_string(context, &state_key, MULTIPART_RETENTION).await else {
        purge_multipart_upload(context, bucket.id(), upload_id).await;
        return;
    };
    let Ok(Json::Object(upload)) = serde_json::from_str::<Json>(&raw) else {
        purge_multipart_upload(context, bucket.id(), upload_id).await;
        return;
    };
    let path = upload.get("path").and_then(Json::as_str).unwrap_or("").to_owned();
    if path.is_empty() {
        purge_multipart_upload(context, bucket.id(), upload_id).await;
        return;
    }

    let key = upload.get("requestedKey").or_else(|| upload.get("key")).and_then(Json::as_str).unwrap_or("").to_owned();
    let mp_lock = multipart_lock_key(&context.project.id, upload_id);
    let obj_lock = object_lock_key(&context.project.id, bucket.id(), &key);

    let _ = with_lock(&context.state, &mp_lock, LOCK_TTL_SECS, 0.0, || async {
        with_lock(&context.state, &obj_lock, LOCK_TTL_SECS, 0.0, || async {
            if cache_load_string(context, &state_key, MULTIPART_TTL).await.is_some() {
                return Ok(());
            }
            let collection = schema::bucket_collection(&sequence_text(bucket));
            let folder = upload.get("folder").and_then(Json::as_str).unwrap_or("");
            let name = upload.get("name").and_then(Json::as_str).unwrap_or("");
            let committed = db
                .authorization()
                .skip(db.find_one(
                    &collection,
                    vec![
                        Query::equal(file_attr::FOLDER, [folder]),
                        Query::equal(file_attr::NAME, [name]),
                        Query::equal(file_attr::PATH, [path.as_str()]),
                    ],
                ))
                .await?;
            if committed.is_empty() {
                let device_upload_id = upload
                    .get("metadata")
                    .and_then(Json::as_object)
                    .and_then(|m| m.get("device"))
                    .and_then(Json::as_object)
                    .and_then(|d| d.get("uploadId"))
                    .and_then(Json::as_str)
                    .unwrap_or("");
                let aborted = match device.abort(&path, device_upload_id).await {
                    Ok(ok) => ok,
                    Err(utopia_storage::Error::NotFound { .. }) => true,
                    Err(err) => {
                        tracing::warn!(upload_id, error = %err, "failed to abort expired S3 multipart upload");
                        false
                    }
                };
                if !aborted {
                    return Ok(());
                }
            }
            purge_multipart_upload(context, bucket.id(), upload_id).await;
            Ok(())
        })
        .await
    })
    .await;
}

pub async fn purge_multipart_upload(context: &Context, bucket_id: &str, upload_id: &str) {
    if upload_id.is_empty() {
        return;
    }
    let _ = context.state.cache.purge(&multipart_state_key(&context.project.id, upload_id), "").await;
    let _ = context.state.cache.purge(&multipart_index_key(&context.project.id, bucket_id), upload_id).await;
}

// ---------------------------------------------------------------------------
// Events, cache deletes & audits
// ---------------------------------------------------------------------------

pub fn bucket_context(bucket: &Document) -> Box<BucketContext> {
    Box::new(BucketContext {
        read: bucket.permissions_by_type(PermissionType::Read).unwrap_or_default(),
        file_security: bool_attr(bucket, bucket_attr::FILE_SECURITY, false),
    })
}

pub fn queue_file_event(context: &mut Context, bucket: &Document, file: &Document, action: &str) {
    context.events.event = Some(format!("buckets.[bucketId].files.[fileId].{action}"));
    context.events.params.push(("bucketId".into(), bucket.id().to_owned()));
    context.events.params.push(("fileId".into(), file.id().to_owned()));
    context.events.bucket = Some(bucket_context(bucket));
    context.events.payload = Some(Bytes::from(model::encode(model::file(file))));
}

pub fn push_batch_file_event(context: &mut Context, bucket: &Document, file: &Document, action: &str) {
    context.events.batch.push(Emission {
        event: format!("buckets.[bucketId].files.[fileId].{action}"),
        params: vec![("bucketId".into(), bucket.id().to_owned()), ("fileId".into(), file.id().to_owned())],
        payload: Bytes::from(model::encode(model::file(file))),
        sensitive: Vec::new(),
        database: None,
        bucket: Some(bucket_context(bucket)),
    });
}

pub fn queue_bucket_event(context: &mut Context, bucket: &Document, action: &str) {
    context.events.event = Some(format!("buckets.[bucketId].{action}"));
    context.events.params.push(("bucketId".into(), bucket.id().to_owned()));
    context.events.bucket = Some(bucket_context(bucket));
    context.events.payload = Some(Bytes::from(model::encode(model::bucket(bucket))));
}

pub fn enqueue_file_cache_delete(context: &mut Context, bucket: &Document, file: &Document) {
    context.events.deletes.push(event::delete_resource_message(
        &context.project.message_payload(),
        DELETE_TYPE_CACHE_BY_RESOURCE,
        &format!("file/{}", file.id()),
        &format!("bucket/{}", bucket.id()),
    ));
}

pub fn enqueue_audit(context: &mut Context, actor: &Actor, event_name: &str, resource: &Document, resource_type: &str) {
    if context.state.config.edition == "self-hosted" {
        return;
    }
    let message = json!({
        "project": context.project.message_payload(),
        "user": actor.audit_payload(),
        "impersonatorUser": event::empty_user(),
        "resource": format!("{resource_type}/{}", resource.id()),
        "mode": "api",
        "ip": context.ip,
        "userAgent": context.request.user_agent(""),
        "event": event_name,
        "hostname": context.hostname,
        "payload": [],
    });
    context.events.queued.push((context.state.config.queue_audits.clone(), message));
}

// ---------------------------------------------------------------------------
// XML & error responses
// ---------------------------------------------------------------------------

pub fn send_xml(xml_body: String, status: StatusCode) -> Response {
    Response::with_body(status, "application/xml", xml_body)
}

pub fn send_error(code: &str, message: &str, resource: &str, status: StatusCode) -> Response {
    send_xml(xml::error(code, message, resource, ""), status)
}

pub fn map_error(err: &Error) -> &'static str {
    match err.kind {
        ErrorType::StorageBucketNotFound => "NoSuchBucket",
        ErrorType::StorageFileNotFound => "NoSuchKey",
        ErrorType::StorageBucketAlreadyExists => "BucketAlreadyOwnedByYou",
        ErrorType::GeneralUnauthorizedScope | ErrorType::UserUnauthorized => "AccessDenied",
        _ if err.status() == StatusCode::SERVICE_UNAVAILABLE.as_u16() => "SlowDown",
        _ if err.status() >= StatusCode::INTERNAL_SERVER_ERROR.as_u16() => "InternalError",
        _ => "InvalidRequest",
    }
}

pub fn map_status(err: &Error) -> StatusCode {
    match err.kind {
        ErrorType::StorageBucketNotFound | ErrorType::StorageFileNotFound => StatusCode::NOT_FOUND,
        ErrorType::StorageBucketAlreadyExists => StatusCode::CONFLICT,
        ErrorType::GeneralUnauthorizedScope | ErrorType::UserUnauthorized => StatusCode::FORBIDDEN,
        _ if err.status() == StatusCode::SERVICE_UNAVAILABLE.as_u16() => StatusCode::SERVICE_UNAVAILABLE,
        _ if err.status() >= StatusCode::INTERNAL_SERVER_ERROR.as_u16() => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::BAD_REQUEST,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_s3_paths_with_percent_decoding() {
        let req = |uri: &str| {
            let (parts, ()) = http::Request::builder().method("GET").uri(uri).body(()).unwrap().into_parts();
            Request::from_http(&parts, Bytes::new(), None)
        };
        assert_eq!(parts(&req("/v1/s3")), (String::new(), String::new()));
        assert_eq!(parts(&req("/v1/s3/my-bucket")), ("my-bucket".into(), String::new()));
        assert_eq!(parts(&req("/v1/s3/my-bucket/")), ("my-bucket".into(), String::new()));
        assert_eq!(parts(&req("/v1/s3/my-bucket/a/b%20c.txt")), ("my-bucket".into(), "a/b c.txt".into()));
    }

    #[test]
    fn detects_unsupported_subresources() {
        let req = |uri: &str| {
            let (parts, ()) = http::Request::builder().method("GET").uri(uri).body(()).unwrap().into_parts();
            Request::from_http(&parts, Bytes::new(), None)
        };
        assert!(!unsupported_subresource(&req("/v1/s3/b?list-type=2&prefix=a/&max-keys=10")));
        assert!(!unsupported_subresource(&req("/v1/s3/b/k?uploadId=abc&partNumber=1")));
        assert!(unsupported_subresource(&req("/v1/s3/b?tagging")));
        assert!(unsupported_subresource(&req("/v1/s3/b/k?legal-hold")));
    }

    #[test]
    fn content_type_resolution_matches_php() {
        assert_eq!(content_type("photo.png", "application/octet-stream", &[]), "image/png");
        assert_eq!(content_type("doc.pdf", "binary/octet-stream", &[]), "application/pdf");
        assert_eq!(content_type("font.otf", "font/sfnt", &[]), "font/otf");
        assert_eq!(content_type("data.bin", "text/plain; charset=utf-8", &[]), "text/plain");
    }

    #[test]
    fn request_object_metadata_strips_aws_chunked() {
        let (parts, ()) = http::Request::builder()
            .method("PUT")
            .uri("/v1/s3/b/k")
            .header("x-amz-meta-author", "alice")
            .header("cache-control", "max-age=60")
            .header("content-encoding", "gzip, aws-chunked")
            .body(())
            .unwrap()
            .into_parts();
        let req = Request::from_http(&parts, Bytes::new(), None);
        let meta = request_object_metadata(&req);
        assert_eq!(meta["userMetadata"]["author"], "alice");
        assert_eq!(meta["cacheControl"], "max-age=60");
        assert_eq!(meta["contentEncoding"], "gzip");
    }

    #[test]
    fn maps_5xx_and_503_errors_to_server_s3_codes() {
        let server_err = Error::new(ErrorType::GeneralServerError);
        assert_eq!(map_error(&server_err), "InternalError");
        assert_eq!(map_status(&server_err), StatusCode::INTERNAL_SERVER_ERROR);

        let unavailable = Error::new(ErrorType::GeneralCacheUnavailable);
        assert_eq!(map_error(&unavailable), "SlowDown");
        assert_eq!(map_status(&unavailable), StatusCode::SERVICE_UNAVAILABLE);

        let bad = Error::new(ErrorType::GeneralArgumentInvalid);
        assert_eq!(map_error(&bad), "InvalidRequest");
        assert_eq!(map_status(&bad), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn request_body_preserves_zero_byte_and_validates_streaming_headers() {
        let req = |headers: &[(&str, &str)], body: &'static [u8]| {
            let mut b = http::Request::builder().method("PUT").uri("/v1/s3/b/k");
            for (k, v) in headers {
                b = b.header(*k, *v);
            }
            let (parts, ()) = b.body(()).unwrap().into_parts();
            Request::from_http(&parts, Bytes::from_static(body), None)
        };

        // Single-byte `"0"` must not be treated as empty.
        assert_eq!(request_body(&req(&[], b"0")).unwrap(), Bytes::from_static(b"0"));

        // Non-trailer STREAMING-* header must be rejected.
        let err = request_body(&req(&[("x-amz-content-sha256", "STREAMING-AWS4-ECDSA-P256-SHA256-PAYLOAD")], b"abc"))
            .unwrap_err();
        assert!(matches!(err, S3Error::Appwrite(e) if e.kind == ErrorType::GeneralArgumentInvalid));

        // Invalid or negative x-amz-decoded-content-length on chunked upload must be rejected.
        for bad_len in ["-1", "abc", "12.5"] {
            let err = request_body(&req(
                &[
                    ("x-amz-content-sha256", "STREAMING-UNSIGNED-PAYLOAD-TRAILER"),
                    ("x-amz-decoded-content-length", bad_len),
                ],
                b"0\r\n\r\n",
            ))
            .unwrap_err();
            assert!(matches!(err, S3Error::Appwrite(e) if e.kind == ErrorType::GeneralArgumentInvalid), "{bad_len}");
        }
    }
}
