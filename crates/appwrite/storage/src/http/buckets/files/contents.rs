//! What `Download/Get.php` and `View/Get.php` share: the bucket, token and
//! file checks, the `Range` header, and the file's bytes as stored on the
//! device, decrypted and decompressed.
//!
//! The bytes are sent as PHP sends them. A range, a file that is encrypted
//! or compressed, and any other file up to `APP_STORAGE_READ_BUFFER` are
//! read whole and sent in one piece (so the response is compressed when the
//! client accepts it, as `send()` does). A larger plain or segmented file is
//! streamed, uncompressed, as `chunk()` streams it: read from the device as
//! the client takes it, never held in memory.
//!
//! PHP sends a decrypted or decompressed file that is empty, or is the text
//! `0`, as its stored bytes (`if (!empty($source))`). Here such a file is
//! sent as it is, and PHP is fixed the same way.

use std::io;
use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use sha2::{Digest, Sha256};
use utopia_compression::{Algorithm, Gzip, Zstd};
use utopia_database::validator::authorization::Input;
use utopia_database::{Database, Document, PermissionType, Value};
use utopia_http::{Aborted, Response};
use utopia_storage::{Cipher, Device, DeviceType, Sink};
use utopia_validators::object::Text;

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::database::project_keys;
use appwrite_core::platform::Context;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

/// `APP_STORAGE_READ_BUFFER`: the most of a file read whole, and the widest
/// range served as asked.
pub const READ_BUFFER: i64 = 20 * 1000 * 1000;

/// `MAX_OUTPUT_CHUNK_SIZE`: a download's range when the one asked for is
/// open or wider than [`READ_BUFFER`].
pub const MAX_OUTPUT_CHUNK_SIZE: i64 = 10 * 1024 * 1024;

/// A shadow copy (`X-Appwrite-Shadow: 1`) that sends this header with
/// `sha256` is answered with the live answer's status and headers and an
/// empty body: the body's SHA-256 (hex) is in [`DIGEST_HEADER`] and its
/// length in [`LENGTH_HEADER`], in place of `Content-Length`. A tee compares
/// the file contents without copying them.
pub const DIGEST_REQUEST_HEADER: &str = "x-appwrite-shadow-digest";
pub const DIGEST_HEADER: &str = "X-Appwrite-Shadow-Digest";
pub const LENGTH_HEADER: &str = "X-Appwrite-Shadow-Length";

/// How many chunks a streamed file reads ahead of the client.
const READ_AHEAD: usize = 4;

/// Which action serves the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `Download/Get.php`: an attachment of the stored type.
    Download,
    /// `View/Get.php`: inline when the type is one browsers render safely.
    View,
}

/// A file's bytes, ready to send.
enum Contents {
    /// Read whole.
    Whole(Bytes),
    /// Read as the client takes it: the first chunk, and the rest.
    Streamed { first: Bytes, rest: Rest, length: i64 },
}

type Rest = utopia_async::sync::mpsc::Receiver<Result<Bytes>>;

/// Serves the file's bytes for `kind`.
pub async fn serve(context: &mut Context, kind: Kind) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let file_id = context.required_str("fileId", &uid())?;
    // Read by the `resourceToken` resource; validated as declared.
    context.optional_str("token", "", &Text::new(512))?;

    let db = context.db()?;
    let (bucket, file) = file(context, &db, &bucket_id, &file_id, false).await?;

    let path = file.string_or_empty("path");
    let device = crate::device::files(&context.project.id).map_err(storage_error)?;
    if !device.exists(&path).await.map_err(storage_error)? {
        return Err(Error::with_message(ErrorType::StorageFileNotFound, format!("File not found in {path}")));
    }
    let size = int(&file, "sizeOriginal", 0);

    let range = range(context, kind, size)?;
    let mut response = Response::new();
    if let Some((start, end)) = range {
        response
            .add_header("Accept-Ranges", "bytes")
            .add_header("Content-Range", format!("bytes {start}-{end}/{size}"))
            .add_header("Content-Length", (end - start + 1).to_string())
            .set_status(http::StatusCode::PARTIAL_CONTENT);
    }
    headers(&mut response, kind, &file);

    let contents = contents(context, device, &bucket, &file, &path, size, range).await?;
    if context.state.is_shadow()
        && context.request.header_line(DIGEST_REQUEST_HEADER).is_some_and(|value| value.eq_ignore_ascii_case("sha256"))
    {
        return digest(response, contents).await;
    }
    match contents {
        Contents::Whole(bytes) => response.stage(bytes),
        Contents::Streamed { first, rest, length } => {
            let chunks = futures_util::stream::unfold((Some(first), rest), |(first, mut rest)| async move {
                if let Some(first) = first {
                    return Some((Ok(first), (None, rest)));
                }
                match rest.recv().await? {
                    Ok(chunk) => Some((Ok(chunk), (None, rest))),
                    Err(error) => {
                        // `$response->abort()`: the client sees the body cut short.
                        tracing::warn!(error = %error, "storage file read failed after its first chunk");
                        Some((Err(Aborted), (None, rest)))
                    }
                }
            });
            response.stage_stream(chunks, length.max(0) as usize);
        }
    }
    Ok(response)
}

/// The file `file_id` of bucket `bucket_id` as the actions check it: the
/// bucket must exist and be enabled (but for a key or a privileged user);
/// the caller must read the bucket, hold a token for one of its files, or,
/// under file security, read the file itself; a token must grant this file;
/// and the file must have every chunk. With `transformations` (the preview), a bucket that
/// turns them off refuses all but a key or a privileged user. Returns the bucket and the file.
pub(crate) async fn file(
    context: &Context,
    db: &Database,
    bucket_id: &str,
    file_id: &str,
    transformations: bool,
) -> Result<(Document, Document)> {
    let bucket = db.authorization().skip(db.get_document("buckets", bucket_id, Vec::new(), false)).await?;
    let enabled = bucket.get("enabled").is_some_and(Value::truthy);
    if bucket.is_empty() || (!enabled && !context.is_key() && !context.is_privileged()) {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    // `getAttribute('transformations', true)`: unset (or `null`) is on.
    if transformations
        && bucket.get("transformations").is_some_and(|value| !matches!(value, Value::Null) && !value.truthy())
        && !context.is_key()
        && !context.is_privileged()
    {
        return Err(Error::new(ErrorType::StorageBucketTransformationsDisabled));
    }
    appwrite_core::platform::remember(&context.project.id, "buckets", &bucket);
    let sequence = sequence_text(&bucket);
    let token = context.resource_token.as_ref();
    let is_token = token.is_some_and(|token| token.bucket_internal_id == sequence);
    let file_security = bucket.get("fileSecurity").is_some_and(Value::truthy);
    let read = bucket.permissions_by_type(PermissionType::Read).unwrap_or_default();
    let valid = context.authorization.is_valid(&Input::new(PermissionType::Read, read));
    if !file_security && !valid && !is_token {
        return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
    }
    let collection = format!("bucket_{sequence}");
    let read = db.get_document(&collection, file_id, Vec::new(), false);
    let file = if file_security && !valid && !is_token { read.await? } else { db.authorization().skip(read).await? };
    // An empty file has no sequence (`null`), which no token's matches.
    if token.is_some_and(|token| file.is_empty() || token.file_internal_id != sequence_text(&file)) {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }
    // A file stays incomplete until its final chunk is joined and scanned.
    if file.is_empty() || int(&file, "chunksUploaded", 0) < int(&file, "chunksTotal", 1) {
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }
    Ok((bucket, file))
}

/// The file's whole bytes as stored at `path` on `device`, decrypted and decompressed, as
/// the preview reads them (`$deviceForFiles->read($path)`, then `decrypt()` and
/// `decompress()`). `bucket` is the bucket the file was read from.
pub(crate) async fn whole(
    context: &Context,
    device: Arc<dyn Device>,
    bucket: &Document,
    file: &Document,
    path: &str,
) -> Result<Bytes> {
    let size = int(file, "sizeOriginal", 0);
    match contents(context, device, bucket, file, path, size, None).await? {
        Contents::Whole(bytes) => Ok(bytes),
        Contents::Streamed { first, mut rest, .. } => {
            let mut out = first.to_vec();
            while let Some(chunk) = rest.recv().await {
                out.extend_from_slice(&chunk?);
            }
            Ok(out.into())
        }
    }
}

/// The bytes `start` to `end` the `Range` header asks for, `None` without
/// one. An open range, or one wider than [`READ_BUFFER`], is cut to a
/// download's [`MAX_OUTPUT_CHUNK_SIZE`] or a view's [`READ_BUFFER`]; an end
/// past the file is clamped to its last byte. A malformed header, a unit
/// other than `bytes` and a start past the end are `storage_invalid_range`.
fn range(context: &Context, kind: Kind, size: i64) -> Result<Option<(i64, i64)>> {
    let header = context.request.header_line("range").unwrap_or_default();
    // `empty($rangeHeader)`.
    if header.is_empty() || header == "0" {
        return Ok(None);
    }
    // `getRangeStart()`, `getRangeEnd()` and `getRangeUnit()`: `null` when malformed.
    let (unit, start, end) = match context.request.range() {
        Some(range) => (Some(range.unit), range.start, range.end),
        None => (None, 0, None),
    };
    let limit = match kind {
        Kind::Download => MAX_OUTPUT_CHUNK_SIZE,
        Kind::View => READ_BUFFER,
    };
    let end = match end {
        Some(end) if end - start <= READ_BUFFER => end,
        _ => start + limit - 1,
    };
    // RFC 9110: a last-byte-pos past the end of the file is clamped, not rejected.
    let end = end.min(size - 1);
    if unit.as_deref() != Some("bytes") || start > end {
        return Err(Error::new(ErrorType::StorageInvalidRange));
    }
    Ok(Some((start, end)))
}

/// The type, caching, security and disposition headers, in PHP's order.
fn headers(response: &mut Response, kind: Kind, file: &Document) {
    let mime = file.string_or_empty("mimeType");
    let name = file.string_or_empty("name");
    let cache = "private, max-age=3888000"; // 45 days
    match kind {
        Kind::Download => {
            response.set_content_type(&mime, "");
            response
                .add_header("Cache-Control", cache)
                .add_header("X-Peak", peak().to_string())
                .add_header("Content-Security-Policy", "sandbox; script-src 'none';")
                .set_header("X-Content-Type-Options", "nosniff")
                .set_header("Content-Disposition", disposition("attachment", &name));
        }
        Kind::View => {
            let content_type =
                if crate::mimes::VIEWABLE.contains(&mime.as_str()) { mime.as_str() } else { "text/plain" };
            // SVG is an executable document: a browser that navigates to it runs its scripts in
            // this origin, so it is only ever downloaded. `<img src>` still embeds it safely.
            let disposition_type = if content_type == "image/svg+xml" { "attachment" } else { "inline" };
            response.set_content_type(content_type, "");
            response
                .add_header("Content-Security-Policy", "script-src 'none';")
                .add_header("X-Content-Type-Options", "nosniff")
                .set_header("Content-Disposition", disposition(disposition_type, &name))
                .add_header("Cache-Control", cache)
                .add_header("X-Peak", peak().to_string());
        }
    }
}

/// `Response::setContentDisposition($type, $filename)`: an ASCII fallback
/// name (each byte from `0xC0` up becomes `_`; control bytes, bytes from
/// `0x7F`, `"`, `\` and `;` are dropped) and the RFC 5987 UTF-8 name, both
/// `download` when there is no name.
pub fn disposition(kind: &str, filename: &str) -> String {
    let mut fallback = String::new();
    for &byte in filename.as_bytes() {
        if byte >= 0xC0 {
            fallback.push('_');
        } else if (32..127).contains(&byte) && !matches!(byte, b'"' | b'\\' | b';') {
            fallback.push(byte as char);
        }
    }
    if fallback.is_empty() {
        fallback.push_str("download");
    }
    let encoded = php_std::encoding::rawurlencode(if filename.is_empty() { b"download" } else { filename.as_bytes() });
    format!("{kind}; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

/// `memory_get_peak_usage()`: here the process's peak resident memory, in bytes.
fn peak() -> i64 {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    // SAFETY: `getrusage` fills the struct it is given, which is zeroed and sized for it.
    let usage = unsafe {
        if libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) != 0 {
            return 0;
        }
        usage.assume_init()
    };
    (usage.ru_maxrss as i64).max(0) * 1024
}

/// The file's bytes, or the range `start` to `end` of them, as the actions read them.
async fn contents(
    context: &Context,
    device: Arc<dyn Device>,
    bucket: &Document,
    file: &Document,
    path: &str,
    size: i64,
    range: Option<(i64, i64)>,
) -> Result<Contents> {
    let cipher = file.string_or_empty("openSSLCipher");
    // `getAttribute('algorithm', Compression::NONE)`: absent is `none`, `null` is no algorithm.
    let algorithm = match file.get("algorithm") {
        None => Some("none".to_owned()),
        Some(Value::Null) => None,
        Some(_) => Some(file.string_or_empty("algorithm")),
    };

    // `Encryption::isSegmented()`: read by range and streamed, never held whole.
    if cipher == Cipher::NAME && algorithm.as_deref() == Some("none") {
        let key = file_key(context, bucket, file).await?;
        if let Some((start, end)) = range {
            let bytes = key.range(device.as_ref(), path, size, start, end).await.map_err(storage_error)?;
            return Ok(Contents::Whole(bytes.into()));
        }
        if size > READ_BUFFER {
            let path = path.to_owned();
            let read = move |mut sink: Channel| async move {
                (key.stream(device.as_ref(), &path, size, &mut sink).await, sink)
            };
            return stream(size, read, false).await;
        }
        // Sent from here even when empty, so a zero-byte file never falls through to the stored bytes.
        let stored = read(device.as_ref(), path, 0, None).await?;
        return Ok(Contents::Whole(key.decrypt(&stored, 0, true).map_err(storage_error)?.into()));
    }

    let mut source: Option<Vec<u8>> = None;
    if !cipher.is_empty() {
        let stored = read(device.as_ref(), path, 0, None).await?;
        source = Some(decrypt(context, bucket, file, &cipher, &stored).await?);
    }
    let decompressed = match algorithm.as_deref() {
        Some("zstd") => Some(Zstd::new().decompress(&stored_or(source.take(), device.as_ref(), path).await?)),
        Some("gzip") => Some(Gzip::new().decompress(&stored_or(source.take(), device.as_ref(), path).await?)),
        _ => None,
    };
    if let Some(decompressed) = decompressed {
        source = Some(decompressed.map_err(|error| Error::internal(error.to_string()))?);
    }

    if let Some(source) = source {
        return Ok(Contents::Whole(match range {
            Some((start, end)) => {
                Bytes::copy_from_slice(php_std::string::substr(&source, start, Some(end - start + 1)))
            }
            None => source.into(),
        }));
    }
    if let Some((start, end)) = range {
        return Ok(Contents::Whole(read(device.as_ref(), path, start as u64, Some((end - start + 1) as u64)).await?));
    }
    if size <= READ_BUFFER {
        return Ok(Contents::Whole(read(device.as_ref(), path, 0, None).await?));
    }
    // One backend read pins the representation, even if an S3 writer replaces and deletes its
    // path while this response is still being delivered.
    let path = path.to_owned();
    let read = move |mut sink: Channel| async move { (device.stream(&path, &mut sink, 0, None, None).await, sink) };
    stream(size, read, true).await
}

/// `$source`, else the stored bytes.
async fn stored_or(source: Option<Vec<u8>>, device: &dyn Device, path: &str) -> Result<Vec<u8>> {
    match source {
        Some(source) => Ok(source),
        None => Ok(read(device, path, 0, None).await?.to_vec()),
    }
}

/// `$deviceForFiles->read($path, $offset, $length)`. The local device reads a
/// whole file of more than 1 MiB in one call given its size, rather than a
/// megabyte per call; any other device streams the object into memory, where
/// its `read()` would spool what passes 2 MiB to a temporary file first.
async fn read(device: &dyn Device, path: &str, offset: u64, length: Option<u64>) -> Result<Bytes> {
    if device.kind() != DeviceType::Local {
        let mut out = Vec::with_capacity(length.unwrap_or(0).min(READ_BUFFER as u64) as usize);
        let mut sink = |chunk: Bytes| {
            out.extend_from_slice(&chunk);
            Ok(())
        };
        device.stream(path, &mut sink, offset, length, None).await.map_err(storage_error)?;
        return Ok(out.into());
    }
    let length = match length {
        None if offset == 0 => {
            Some(device.file_size(path).await.map_err(storage_error)?).filter(|size| *size > 1 << 20)
        }
        length => length,
    };
    let body = device.read(path, offset, length, None, None).await.map_err(storage_error)?;
    body.bytes().await.map_err(|error| Error::internal(error.to_string()))
}

/// `Encryption::decrypt($data)` of a whole stored file: a segmented one with
/// its own key, else the single AES-128-GCM envelope of files written before
/// segmented encryption, under `_APP_OPENSSL_KEY_V<openSSLVersion>`.
async fn decrypt(context: &Context, bucket: &Document, file: &Document, cipher: &str, data: &[u8]) -> Result<Vec<u8>> {
    if cipher == Cipher::NAME {
        return file_key(context, bucket, file).await?.decrypt(data, 0, true).map_err(storage_error);
    }
    let failed = || Error::with_message(ErrorType::GeneralServerError, format!("Failed to decrypt file {}", file.id()));
    if cipher != "aes-128-gcm" {
        return Err(failed());
    }
    let key = master(context, &file.string_or_empty("openSSLVersion"));
    let iv = hex::decode(file.string_or_empty("openSSLIV")).map_err(|_| failed())?;
    let tag = hex::decode(file.string_or_empty("openSSLTag")).map_err(|_| failed())?;
    appwrite_core::crypto::open_encoded(&key, data, &iv, &tag).ok_or_else(failed)
}

/// `EncryptionKey::get($version)`: `_APP_OPENSSL_KEY_V<version>`, empty when unset.
pub(crate) fn master(context: &Context, version: &str) -> String {
    if version == "1" {
        return context.state.config.openssl_key_v1.clone();
    }
    appwrite_core::crypto::env_key(version).unwrap_or_default()
}

/// `metadata.encryption`: the file's wrapped key, when it has one.
fn envelope(file: &Document) -> Option<serde_json::Value> {
    let metadata = match file.json("metadata") {
        Some(serde_json::Value::String(text)) => serde_json::from_str(&text).unwrap_or_default(),
        Some(json) => json,
        None => serde_json::Value::Null,
    };
    metadata.get("encryption").filter(|envelope| !envelope.is_null()).cloned()
}

/// `Encryption::open()`: the file's own key, unwrapped from its metadata
/// (`metadata.encryption`), as [`open_envelope`] opens it.
async fn file_key(context: &Context, bucket: &Document, file: &Document) -> Result<Cipher> {
    let Some(envelope) = envelope(file) else {
        return Err(Error::with_message(
            ErrorType::GeneralServerError,
            format!("File {} has no encryption key", file.id()),
        ));
    };
    open_envelope(context, bucket, file.id(), &envelope).await
}

/// `Encryption::cipher()`: the key of file `file_id` of `bucket`, unwrapped from its
/// `envelope`: `{"key": <base64>, "version": <master key version>}`, or
/// `{"key": <base64>, "projectKey": <id>}`, which only opens in the project, bucket and file
/// it was wrapped for.
pub(crate) async fn open_envelope(
    context: &Context,
    bucket: &Document,
    file_id: &str,
    envelope: &serde_json::Value,
) -> Result<Cipher> {
    // `isset($envelope['projectKey'])`.
    if envelope.get("projectKey").is_some_and(|key| !key.is_null()) {
        let fields = envelope.as_object().cloned().unwrap_or_default();
        let platform = context.platform_db()?;
        let key =
            project_keys::file_key(&platform, &fields, &context.project.sequence, &sequence_text(bucket), file_id)
                .await
                .map_err(|message| Error::with_message(ErrorType::GeneralServerError, message))?;
        return Cipher::new(&key).map_err(storage_error);
    }
    let text = |key: &str| match envelope.get(key) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let version = text("version");
    let master = master(context, &version);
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

/// The sink a streamed read writes to: a channel the response body reads,
/// with room for [`READ_AHEAD`] chunks, so the device reads no faster than
/// the client takes them. With `captured`, a read that runs past the size or
/// stops short of it fails, as PHP checks `$remaining`.
struct Channel {
    sender: utopia_async::sync::mpsc::Sender<Result<Bytes>>,
    remaining: i64,
    captured: bool,
}

#[async_trait]
impl Sink for Channel {
    async fn write(&mut self, chunk: Bytes) -> io::Result<()> {
        self.remaining -= chunk.len() as i64;
        if self.captured && self.remaining < 0 {
            return Err(io::Error::other("File read exceeded its captured size."));
        }
        if chunk.is_empty() {
            return Ok(());
        }
        self.sender.send(Ok(chunk)).await.map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "client went away"))
    }
}

/// Reads `size` bytes with `read` in a task of its own, and waits for the
/// first chunk: a read that fails before it is the request's error, as PHP
/// throws before it has sent anything; one that fails later cuts the body
/// short.
async fn stream<F, Fut>(size: i64, read: F, captured: bool) -> Result<Contents>
where
    F: FnOnce(Channel) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = (utopia_storage::Result<()>, Channel)> + Send + 'static,
{
    let (sender, mut receiver) = utopia_async::sync::mpsc::channel(READ_AHEAD);
    let channel = Channel { sender, remaining: size, captured };
    utopia_async::spawn(async move {
        let (result, channel) = read(channel).await;
        let error = match result {
            Ok(()) if channel.captured && channel.remaining != 0 => Some(Error::internal("Incomplete file read.")),
            Ok(()) => None,
            Err(error) => Some(storage_error(error)),
        };
        if let Some(error) = error {
            let _ = channel.sender.send(Err(error)).await;
        }
    });
    match receiver.recv().await {
        None => Ok(Contents::Whole(Bytes::new())),
        Some(Err(error)) => Err(error),
        Some(Ok(first)) => Ok(Contents::Streamed { first, rest: receiver, length: size }),
    }
}

/// The answer to a shadow copy that asked for a digest ([`DIGEST_REQUEST_HEADER`]).
async fn digest(mut response: Response, contents: Contents) -> Result<Response> {
    let mut hasher = Sha256::new();
    let length = match contents {
        Contents::Whole(bytes) => {
            hasher.update(&bytes);
            bytes.len()
        }
        Contents::Streamed { first, mut rest, .. } => {
            hasher.update(&first);
            let mut length = first.len();
            while let Some(chunk) = rest.recv().await {
                let chunk = chunk?;
                hasher.update(&chunk);
                length += chunk.len();
            }
            length
        }
    };
    response
        .remove_header("Content-Length")
        .add_header(DIGEST_HEADER, format!("sha256={}", hex::encode(hasher.finalize())))
        .add_header(LENGTH_HEADER, length.to_string());
    response.stage(Bytes::new());
    Ok(response)
}

/// After exists() succeeds, PHP's general error handler preserves a 404
/// from the object read while wrapping the exception as general_unknown.
pub(crate) fn storage_error(error: utopia_storage::Error) -> Error {
    match error {
        utopia_storage::Error::NotFound { message, code: 404 } => {
            Error::with_code(ErrorType::GeneralUnknown, message, 404)
        }
        other => Error::internal(other.to_string()),
    }
}

/// `getAttribute($key, $default)` of an integer attribute.
pub(crate) fn int(file: &Document, key: &str, default: i64) -> i64 {
    match file.get(key) {
        None => default,
        Some(value) => utopia_database::value::to_long(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Response::setContentDisposition()` as PHP's unit tests pin it.
    #[test]
    fn dispositions_keep_an_ascii_fallback() {
        assert_eq!(
            disposition("attachment", "logo.png"),
            "attachment; filename=\"logo.png\"; filename*=UTF-8''logo.png"
        );
        assert_eq!(disposition("inline", ""), "inline; filename=\"download\"; filename*=UTF-8''download");
        assert_eq!(
            disposition("attachment", "naïve \"x\";y\\z.txt"),
            "attachment; filename=\"na_ve xyz.txt\"; filename*=UTF-8''na%C3%AFve%20%22x%22%3By%5Cz.txt"
        );
        assert_eq!(disposition("inline", "日本"), "inline; filename=\"__\"; filename*=UTF-8''%E6%97%A5%E6%9C%AC");
        assert_eq!(disposition("inline", "\u{1}\u{7f}"), "inline; filename=\"download\"; filename*=UTF-8''%01%7F");
    }
}
