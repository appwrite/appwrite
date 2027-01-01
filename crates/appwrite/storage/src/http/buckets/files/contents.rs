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

use std::io::{self, Read};
use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use sha2::{Digest, Sha256};
use utopia_async::sync::OwnedSemaphorePermit;
use utopia_compression::{Algorithm, Gzip, Zstd};
use utopia_database::validator::authorization::Input;
use utopia_database::{Database, Document, PermissionType, Value};
use utopia_http::{Aborted, Response};
use utopia_storage::{Cipher, Device, DeviceType, Sink};
use utopia_validators::object::Text;

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::Context;
use appwrite_core::process::peak;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::encryption::{self, WholeCipher};
use crate::schema::{self, bucket as bucket_attr, file as file_attr};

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

#[derive(Clone, Copy)]
enum CompressionKind {
    Zstd,
    Gzip,
}

/// A file's bytes, ready to [`stage`].
pub enum Contents {
    /// Read whole.
    Whole(Bytes),
    /// Read as the client takes it: the first chunk, and the rest.
    Streamed { first: Bytes, rest: Rest, length: i64 },
}

pub type Rest = utopia_async::sync::mpsc::Receiver<Result<Bytes>>;

/// Serves the file's bytes for `kind`.
pub async fn serve(context: &mut Context, kind: Kind) -> Result<Response> {
    let bucket_id = context.required_str("bucketId", &uid())?;
    let file_id = context.required_str("fileId", &uid())?;
    // Read by the `resourceToken` resource; validated as declared.
    context.optional_str("token", "", &Text::new(512))?;

    let db = context.db()?;
    let file = file(context, &db, &bucket_id, &file_id, false).await?.1;

    let device = crate::device::files(&context.project.id)?;
    let size = int(&file, file_attr::SIZE_ORIGINAL, 0);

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

    let contents = original(context, device, &file, range).await?;
    if context.state.is_shadow()
        && context.request.header_line(DIGEST_REQUEST_HEADER).is_some_and(|value| value.eq_ignore_ascii_case("sha256"))
    {
        return digest(response, contents).await;
    }
    stage(&mut response, contents);
    Ok(response)
}

/// Read a file using the format recorded at upload time. A range addresses the original bytes.
pub async fn original(
    context: &Context,
    device: Arc<dyn Device>,
    file: &Document,
    range: Option<(i64, i64)>,
) -> Result<Contents> {
    let path = file.string_or_empty(file_attr::PATH);
    let size = int(file, file_attr::SIZE_ORIGINAL, 0);
    contents(context, device, file, &path, size, range, None).await
}

/// Stages `contents` as `response`'s body.
pub fn stage(response: &mut Response, contents: Contents) {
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
    let bucket = db.authorization().skip(db.get_document(schema::BUCKETS, bucket_id, Vec::new(), false)).await?;
    let enabled = bucket.get(bucket_attr::ENABLED).is_some_and(Value::truthy);
    if bucket.is_empty() || (!enabled && !context.is_key() && !context.is_privileged()) {
        return Err(Error::new(ErrorType::StorageBucketNotFound));
    }
    // `getAttribute('transformations', true)`: unset (or `null`) is on.
    if transformations
        && bucket
            .get(bucket_attr::TRANSFORMATIONS)
            .is_some_and(|value| !matches!(value, Value::Null) && !value.truthy())
        && !context.is_key()
        && !context.is_privileged()
    {
        return Err(Error::new(ErrorType::StorageBucketTransformationsDisabled));
    }
    appwrite_core::platform::remember(&context.project.id, schema::BUCKETS, &bucket);
    let sequence = sequence_text(&bucket);
    let token = context.resource_token.as_ref();
    let is_token = token.is_some_and(|token| token.bucket_internal_id == sequence);
    let file_security = bucket.get(bucket_attr::FILE_SECURITY).is_some_and(Value::truthy);
    let read = bucket.permissions_by_type(PermissionType::Read).unwrap_or_default();
    let valid = context.authorization.is_valid(&Input::new(PermissionType::Read, read));
    if !file_security && !valid && !is_token {
        return Err(Error::with_message(ErrorType::UserUnauthorized, context.authorization.description()));
    }
    let collection = schema::bucket_collection(&sequence);
    let read = db.get_document(&collection, file_id, Vec::new(), false);
    let file = if file_security && !valid && !is_token { read.await? } else { db.authorization().skip(read).await? };
    // An empty file has no sequence (`null`), which no token's matches.
    if token.is_some_and(|token| file.is_empty() || token.file_internal_id != sequence_text(&file)) {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }
    // A file stays incomplete until its final chunk is joined and scanned.
    if file.is_empty() || int(&file, file_attr::CHUNKS_UPLOADED, 0) < int(&file, file_attr::CHUNKS_TOTAL, 1) {
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }
    Ok((bucket, file))
}

/// The bounds and reservation for a preview's input, including a decoder that
/// may finish after the request disconnects.
#[derive(Clone)]
pub(super) struct PreviewRead {
    pub decoded_limit: usize,
    pub stored_limit: usize,
    pub retry_at_limit: bool,
    pub permit: Arc<OwnedSemaphorePermit>,
}

impl PreviewRead {
    pub(super) fn check(&self, bytes: Bytes) -> Result<Bytes> {
        if bytes.len() > self.decoded_limit {
            return Err(Error::new(ErrorType::StorageInvalidFileSize));
        }
        Ok(bytes)
    }
}

/// The file's complete preview input, with bounded stored and decoded sizes.
pub(super) async fn whole(
    context: &Context,
    device: Arc<dyn Device>,
    file: &Document,
    path: &str,
    preview: &PreviewRead,
) -> Result<Bytes> {
    let size = int(file, file_attr::SIZE_ORIGINAL, 0);
    let contents = contents(context, device, file, path, size, None, Some(preview)).await.map_err(|error| {
        if error.kind == ErrorType::StorageFileNotFound { Error::new(ErrorType::StorageFileNotFound) } else { error }
    })?;
    match contents {
        Contents::Whole(bytes) => preview.check(bytes),
        Contents::Streamed { .. } => Err(Error::internal("Preview input must be buffered within its reservation")),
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
    let mime = file.string_or_empty(file_attr::MIME_TYPE);
    let name = file.string_or_empty(file_attr::NAME);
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

/// The file's bytes, or the range `start` to `end` of them, as the actions read them.
async fn contents(
    context: &Context,
    device: Arc<dyn Device>,
    file: &Document,
    path: &str,
    size: i64,
    range: Option<(i64, i64)>,
    preview: Option<&PreviewRead>,
) -> Result<Contents> {
    let cipher = file.string_or_empty(file_attr::OPENSSL_CIPHER);
    // `getAttribute('algorithm', Compression::NONE)`: absent is `none`, `null` is no algorithm.
    let algorithm = match file.get(file_attr::ALGORITHM) {
        None => Some("none".to_owned()),
        Some(Value::Null) => None,
        Some(_) => Some(file.string_or_empty(file_attr::ALGORITHM)),
    };

    // `Encryption::isSegmented()`: read by range and streamed, never held whole.
    if cipher == Cipher::NAME && algorithm.as_deref() == Some("none") {
        let key = encryption::open_file(context, file).await?;
        if let Some((start, end)) = range {
            let bytes = key.range(device.as_ref(), path, size, start, end).await.map_err(|e| read_error(path, e))?;
            return Ok(Contents::Whole(bytes.into()));
        }
        if size > READ_BUFFER && preview.is_none() {
            let stream_path = path.to_owned();
            let err_path = path.to_owned();
            let read = move |mut sink: Channel| async move {
                (key.stream(device.as_ref(), &stream_path, size, &mut sink).await, sink)
            };
            return stream(size, err_path, read, false).await;
        }
        // Sent from here even when empty, so a zero-byte file never falls through to the stored bytes.
        let stored = read_stored(device.as_ref(), path, preview).await?;
        return Ok(Contents::Whole(key.decrypt(&stored, 0, true)?.into()));
    }

    let whole_cipher =
        if !cipher.is_empty() { Some(encryption::whole_cipher(context, file, &cipher).await?) } else { None };
    let compression = match algorithm.as_deref() {
        Some("zstd") => Some(CompressionKind::Zstd),
        Some("gzip") => Some(CompressionKind::Gzip),
        _ => None,
    };

    if whole_cipher.is_some() || compression.is_some() {
        let stored = read_stored(device.as_ref(), path, preview).await?;
        let preview = preview.cloned();
        let source = utopia_async::spawn_blocking(move || decode_whole(&stored, whole_cipher, compression, preview))
            .await
            .map_err(|error| Error::internal(error.to_string()))??;
        return Ok(Contents::Whole(match range {
            Some((start, end)) => {
                Bytes::copy_from_slice(php_std::string::substr(&source, start, Some(end - start + 1)))
            }
            None => source.into(),
        }));
    }

    if preview.is_some() {
        return Ok(Contents::Whole(read_stored(device.as_ref(), path, preview).await?));
    }
    plain(device, path, size, range).await
}

/// The `size` bytes stored at `path`, or the range `start` to `end` of them, as they are: read
/// whole up to [`READ_BUFFER`], streamed past it. `storage_file_not_found` when there is no file.
pub async fn plain(device: Arc<dyn Device>, path: &str, size: i64, range: Option<(i64, i64)>) -> Result<Contents> {
    if let Some((start, end)) = range {
        return Ok(Contents::Whole(read(device.as_ref(), path, start as u64, Some((end - start + 1) as u64)).await?));
    }
    if size <= READ_BUFFER {
        return Ok(Contents::Whole(read(device.as_ref(), path, 0, None).await?));
    }
    // One backend read pins the representation, even if an S3 writer replaces and deletes its
    // path while this response is still being delivered.
    let stream_path = path.to_owned();
    let err_path = path.to_owned();
    let read =
        move |mut sink: Channel| async move { (device.stream(&stream_path, &mut sink, 0, None, None).await, sink) };
    stream(size, err_path, read, true).await
}

/// Decrypts and/or decompresses a whole stored file buffer on a blocking thread.
fn decode_whole(
    stored: &[u8],
    cipher: Option<WholeCipher>,
    compression: Option<CompressionKind>,
    preview: Option<PreviewRead>,
) -> Result<Vec<u8>> {
    let decrypted = match cipher {
        Some(cipher) => Some(cipher.decrypt(stored)?),
        None => None,
    };
    let input = decrypted.as_deref().unwrap_or(stored);
    if let (Some(preview), Some(compression)) = (&preview, &compression) {
        return match compression {
            CompressionKind::Gzip => decode_preview(flate2::bufread::GzDecoder::new(input), preview, false),
            CompressionKind::Zstd => {
                let reader = zstd::stream::read::Decoder::with_buffer(input)
                    .map_err(|error| Error::internal(error.to_string()))?;
                decode_preview(reader.single_frame(), preview, true)
            }
        };
    }
    match compression {
        Some(CompressionKind::Zstd) => {
            Zstd::new().decompress(input).map_err(|error| Error::internal(error.to_string()))
        }
        Some(CompressionKind::Gzip) => {
            Gzip::new().decompress(input).map_err(|error| Error::internal(error.to_string()))
        }
        None => Ok(decrypted.unwrap_or_else(|| stored.to_vec())),
    }
}

fn decode_preview(reader: impl Read, preview: &PreviewRead, allow_short_frame: bool) -> Result<Vec<u8>> {
    let max_read = preview.decoded_limit.saturating_add(1);
    let mut output = Vec::new();
    output.try_reserve_exact(max_read).map_err(|error| Error::internal(error.to_string()))?;
    let result = reader.take(max_read as u64).read_to_end(&mut output);
    if output.len() > preview.decoded_limit {
        return Err(Error::new(ErrorType::StorageInvalidFileSize));
    }
    if let Err(error) = result {
        // The PHP-compatible Zstd decoder returns the decoded prefix of a short first frame.
        if !(allow_short_frame && error.kind() == io::ErrorKind::UnexpectedEof && !output.is_empty()) {
            return Err(Error::internal(error.to_string()));
        }
    }
    Ok(output)
}

async fn read_stored(device: &dyn Device, path: &str, preview: Option<&PreviewRead>) -> Result<Bytes> {
    let Some(preview) = preview else { return read(device, path, 0, None).await };
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(preview.stored_limit).map_err(|error| Error::internal(error.to_string()))?;
    let mut exceeded = false;
    let mut sink = |chunk: Bytes| {
        if chunk.len() > preview.stored_limit - bytes.len() {
            exceeded = true;
            return Err(io::Error::other("Preview source exceeds its stored size bound"));
        }
        bytes.extend_from_slice(&chunk);
        Ok(())
    };
    let result = device.stream(path, &mut sink, 0, None, None).await;
    if exceeded {
        return Err(Error::new(ErrorType::StorageInvalidFileSize));
    }
    result.map_err(|error| read_error(path, error))?;
    Ok(bytes.into())
}

/// `$deviceForFiles->read($path, $offset, $length)`. The local device reads a
/// whole file of more than 1 MiB in one call given its size, rather than a
/// megabyte per call; any other device streams the object into memory, where
/// its `read()` would spool what passes 2 MiB to a temporary file first.
pub async fn read(device: &dyn Device, path: &str, offset: u64, length: Option<u64>) -> Result<Bytes> {
    if device.kind() != DeviceType::Local {
        let mut out = Vec::new();
        let hint = length.unwrap_or(0).min(READ_BUFFER as u64) as usize;
        let mut sink = |chunk: Bytes| {
            if out.is_empty() && hint > chunk.len() {
                out.reserve(hint);
            }
            out.extend_from_slice(&chunk);
            Ok(())
        };
        device.stream(path, &mut sink, offset, length, None).await.map_err(|e| read_error(path, e))?;
        return Ok(out.into());
    }
    let length = match length {
        None if offset == 0 => {
            Some(device.file_size(path).await.map_err(|e| read_error(path, e))?).filter(|size| *size > 1 << 20)
        }
        length => length,
    };
    let body = device.read(path, offset, length, None, None).await.map_err(|e| read_error(path, e))?;
    body.bytes().await.map_err(|error| Error::internal(error.to_string()))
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
async fn stream<F, Fut>(size: i64, path: String, read: F, captured: bool) -> Result<Contents>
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
            Err(error) => Some(read_error(&path, error)),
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

/// Maps a missing object directly from the single `GET`/`read` call to `StorageFileNotFound`,
/// avoiding a separate `HEAD` (`exists()`) round-trip on every file read.
fn read_error(path: &str, error: utopia_storage::Error) -> Error {
    match error {
        utopia_storage::Error::NotFound { .. } => {
            Error::with_message(ErrorType::StorageFileNotFound, format!("File not found in {path}"))
        }
        other => other.into(),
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
