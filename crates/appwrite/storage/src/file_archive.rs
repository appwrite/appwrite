//! Process-local archive of the public getFile projection, after authorization.
//! The database still owns the PHP-compatible document, TTL and invalidation.
//! A slot is usable only while the exact immutable source array is shared.

use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, LazyLock, Mutex};

use appwrite_core::platform::Context;
use bytes::Bytes;
use http::StatusCode;
use php_std::{Array, Value, WeakArray, json};
use rkyv::{Archive, Serialize, rancor::Error, util::AlignedVec};
use serde::ser::SerializeStruct;
use utopia_database::{Document, value::Ext};
use utopia_http::Response;

use crate::model;

const SLOTS: usize = 256;
const LIMIT: usize = 8192;

struct Entry {
    source: WeakArray<Ext>,
    archive: Arc<AlignedVec>,
}
static CACHE: [Mutex<Option<Entry>>; SLOTS] = [const { Mutex::new(None) }; SLOTS];
static HASH: LazyLock<RandomState> = LazyLock::new(RandomState::new);

// Only the public response fields. Never retain paths, keys used for
// encryption, or arbitrary document metadata.
#[derive(Archive, Serialize)]
struct File {
    id: String,
    bucket: String,
    created: String,
    updated: String,
    permissions: Vec<String>,
    name: String,
    folder: String,
    key: String,
    signature: String,
    mime: String,
    original: i64,
    actual: i64,
    total: i64,
    uploaded: i64,
    encryption: bool,
    compression: String,
}

fn archive(model: &Array) -> Option<AlignedVec> {
    let text = |key: &str| match model.get_str(key)? {
        Value::Str(s) => Some(s.as_str()?.to_owned()),
        _ => None,
    };
    let number = |key: &str| match model.get_str(key)? {
        Value::Int(n) => Some(*n),
        _ => None,
    };
    let Value::Bool(encryption) = model.get_str("encryption")? else { return None };
    let Value::Array(permissions) = model.get_str("$permissions")? else { return None };
    if !permissions.is_list() || permissions.len() > 128 {
        return None;
    }
    let file = File {
        id: text("$id")?,
        bucket: text("bucketId")?,
        created: text("$createdAt")?,
        updated: text("$updatedAt")?,
        permissions: permissions
            .values()
            .map(|p| match p {
                Value::Str(s) => Some(s.as_str()?.to_owned()),
                _ => None,
            })
            .collect::<Option<_>>()?,
        name: text("name")?,
        folder: text("folder")?,
        key: text("key")?,
        signature: text("signature")?,
        mime: text("mimeType")?,
        original: number("sizeOriginal")?,
        actual: number("sizeActual")?,
        total: number("chunksTotal")?,
        uploaded: number("chunksUploaded")?,
        encryption: *encryption,
        compression: text("compression")?,
    };
    rkyv::to_bytes::<Error>(&file).ok().filter(|b| b.len() <= LIMIT)
}

impl serde::Serialize for ArchivedFile {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("File", 16)?;
        out.serialize_field("$id", self.id.as_str())?;
        out.serialize_field("bucketId", self.bucket.as_str())?;
        out.serialize_field("$createdAt", self.created.as_str())?;
        out.serialize_field("$updatedAt", self.updated.as_str())?;
        out.serialize_field("$permissions", &self.permissions.iter().map(|s| s.as_str()).collect::<Vec<_>>())?;
        out.serialize_field("name", self.name.as_str())?;
        out.serialize_field("folder", self.folder.as_str())?;
        out.serialize_field("key", self.key.as_str())?;
        out.serialize_field("signature", self.signature.as_str())?;
        out.serialize_field("mimeType", self.mime.as_str())?;
        out.serialize_field("sizeOriginal", &self.original.to_native())?;
        out.serialize_field("sizeActual", &self.actual.to_native())?;
        out.serialize_field("chunksTotal", &self.total.to_native())?;
        out.serialize_field("chunksUploaded", &self.uploaded.to_native())?;
        out.serialize_field("encryption", &self.encryption)?;
        out.serialize_field("compression", self.compression.as_str())?;
        out.end()
    }
}

fn render(bytes: &[u8]) -> Option<Vec<u8>> {
    let file = rkyv::access::<ArchivedFile, Error>(bytes).ok()?;
    json::to_vec(file, json::Flags::UNESCAPED_UNICODE).ok()
}

pub(crate) fn respond(context: &Context, bucket: &str, file: &Document) -> Response {
    let mode = context.state.config.storage_file_archive.as_deref();
    if !matches!(mode, Some("compare" | "serve")) {
        return model::respond(model::file(file));
    }
    let index = HASH.hash_one((&context.project.id, bucket, file.id())) as usize % SLOTS;
    let slot = &CACHE[index];
    let count = |result: &'static str| {
        context
            .state
            .telemetry
            .counter("storage.file.archive", Some("{request}"), None)
            .add(1, &[("result", utopia_telemetry::Value::from(result))]);
    };
    if !file.as_array().is_shared() {
        count("unshared");
        return model::respond(model::file(file));
    }
    let cached = match slot.try_lock() {
        Ok(entry) => entry.as_ref().filter(|e| e.source.is(file.as_array())).map(|e| e.archive.clone()),
        Err(_) => {
            count("busy");
            return model::respond(model::file(file));
        }
    };
    let candidate = cached.as_deref().and_then(|b| render(b));
    if mode == Some("serve")
        && let Some(bytes) = candidate
    {
        count("hit");
        return Response::json_bytes(StatusCode::OK, Bytes::from(bytes));
    }

    let content = Value::Array(model::file(file));
    let baseline = json::encode(&content, json::Flags::UNESCAPED_UNICODE, json::DEFAULT_DEPTH);
    if let Ok(ref body) = baseline {
        if cached.is_some() && candidate.is_none() {
            count("invalid");
        } else if let Some(bytes) = candidate {
            count(if bytes == body.as_bytes() { "match" } else { "mismatch" });
        } else if body.len() <= LIMIT
            && let Value::Array(ref fields) = content
            && let Some(bytes) = archive(fields)
        {
            // Never admit a new projection until its checked JSON is byte-identical.
            if render(&bytes).as_deref() == Some(body.as_bytes()) {
                if let Ok(mut entry) = slot.try_lock() {
                    *entry = Some(Entry { source: file.as_array().downgrade(), archive: Arc::new(bytes) });
                    drop(entry);
                    count("fill");
                } else {
                    count("busy");
                }
            } else {
                count("mismatch");
            }
        } else {
            count("unsupported");
        }
    } else {
        count("encode_error");
    }
    Response::json_bytes(StatusCode::OK, Bytes::from(baseline.unwrap_or_else(|_| "{}".to_owned())))
}
