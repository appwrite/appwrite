//! Upload helpers shared by `POST /v1/storage/buckets/:bucketId/files`.

pub(crate) mod clamav;
pub(crate) mod metadata;
pub(crate) mod transform;

use std::io;
use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use md5::{Digest, Md5};
use serde_json::Value as Json;
use utopia_async::io::AsyncReadExt;
use utopia_cache::redis;
use utopia_database::Database;
use utopia_lock::Error as LockError;
use utopia_storage::{Cipher, Device, Sink};
use utopia_validators::object::{Text, Type, Validator};

use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use super::contents;

/// `APP_STORAGE_UPLOAD_RETENTION`: 7 days in seconds.
const UPLOAD_RETENTION_SECONDS: i64 = 60 * 60 * 24 * 7;

/// `Folder::MAX_LENGTH`.
const FOLDER_MAX_LENGTH: usize = 2048;

/// `Appwrite\Utopia\Database\Validator\Folder`.
pub(crate) struct Folder;

impl Folder {
    pub(crate) fn normalize(value: &str) -> String {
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
pub(crate) struct UnrestrictedFilename;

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

pub(crate) fn extract_upload(value: &Json) -> Result<(String, String, Option<i64>)> {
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

pub(crate) fn path_extension(filename: &str) -> &str {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    match base.rsplit_once('.') {
        Some((_, ext)) => ext,
        None => "",
    }
}

pub(crate) fn insert_bucket_after_root(path: &str, root: &str, bucket_id: &str) -> String {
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

pub(crate) async fn sniff_file_mime(path: &str) -> io::Result<String> {
    let mut file = utopia_async::fs::File::open(Path::new(path)).await?;
    let mut buf = Vec::with_capacity(utopia_storage::mime::SNIFF_LENGTH);
    (&mut file).take(utopia_storage::mime::SNIFF_LENGTH as u64).read_to_end(&mut buf).await?;
    if utopia_storage::mime::needs_full_json_sniff(&buf) {
        let extra = (utopia_storage::mime::JSON_SNIFF_LENGTH - buf.len()) as u64;
        (&mut file).take(extra).read_to_end(&mut buf).await?;
    }
    Ok(utopia_storage::mime::detect(&buf).to_owned())
}

pub(crate) async fn track_pending_upload(context: &Context, bucket_id: &str) {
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

pub(crate) async fn cleanup_rejected_file(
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

struct Md5Sink(Md5);

#[async_trait]
impl Sink for Md5Sink {
    async fn write(&mut self, chunk: Bytes) -> io::Result<()> {
        self.0.update(&chunk);
        Ok(())
    }
}

pub(crate) async fn stream_decrypted_md5(
    cipher: &Cipher,
    device: &dyn Device,
    path: &str,
    size: i64,
) -> Result<String> {
    let mut sink = Md5Sink(Md5::new());
    cipher.stream(device, path, size, &mut sink).await.map_err(contents::storage_error)?;
    Ok(hex::encode(sink.0.finalize()))
}

pub(crate) fn map_lock_error(context: &mut Context, err: LockError) -> Error {
    match err {
        LockError::Contention(_) => {
            context.response_headers.push(("Retry-After", "5".to_owned()));
            Error::with_message(ErrorType::GeneralRateLimitExceeded, "File upload is busy. Try again.")
        }
        other => Error::internal(other.to_string()),
    }
}
