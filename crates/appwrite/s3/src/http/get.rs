//! `GET` and `HEAD` `/v1/s3` & `/v1/s3/*` (`Modules/S3/Http/S3/Get.php`).

use std::io;
use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use http::StatusCode;
use serde_json::Value as Json;
use utopia_database::value::to_text;
use utopia_database::{Document, PermissionType, Query};
use utopia_http::{Aborted, Request, Response};
use utopia_storage::{Device, DeviceType, Sink};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::{BoxFuture, Context, Route};
use appwrite_core::{Error, ErrorType};
use appwrite_storage::schema::{self, file as file_attr};
use appwrite_storage::{MAX_OUTPUT_CHUNK_SIZE, device, disposition, mimes};
use utopia_http::Method;

use crate::base::{
    self, LOCK_TIMEOUT_SECS, LOCK_TTL_SECS, S3Error, S3Result, authorize, bucket, doc_metadata, get_multipart_parts,
    get_multipart_uploads, get_object, has_query, int_attr, into_s3_response, multipart_upload_for_bucket,
    object_lock_key, parts, query, send_xml, unique_objects, unsupported_subresource, with_lock,
};
use crate::xml;

const LIST_BATCH_SIZE: i64 = 1000;
const READ_AHEAD: usize = 4;
const LOCAL_STREAM_CHUNK_SIZE: usize = 512 * 1024;

pub const ROUTE: Route = appwrite_core::route! {
    Method::GET, "/v1/s3",
    namespace: "",
    aliases: crate::ALIASES,
    name: "getS3",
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
    let x_id = query(&context.request, "x-id", "");
    let is_head = context.request.method() == "HEAD" || matches!(x_id.as_str(), "HeadObject" | "HeadBucket");
    let (bucket_id, key) = parts(&context.request);

    if bucket_id.is_empty() {
        authorize(context, &["buckets.read"]).await?;
        if is_head {
            return Ok(Response::with_body(StatusCode::OK, "", Bytes::new()));
        }
        let db = context.db()?;
        let buckets =
            db.authorization().skip(db.find(schema::BUCKETS, vec![Query::limit(1000)], PermissionType::Read)).await?;
        return Ok(send_xml(xml::list_buckets(&buckets), StatusCode::OK));
    }

    if key.is_empty() {
        let bucket_op = is_head
            || has_query(&context.request, "acl")
            || has_query(&context.request, "location")
            || unsupported_subresource(&context.request);
        authorize(context, &[if bucket_op { "buckets.read" } else { "files.read" }]).await?;
        let db = context.db()?;
        let bucket_doc = bucket(&db, &bucket_id).await?;

        if is_head {
            return Ok(Response::with_body(StatusCode::OK, "", Bytes::new()));
        }
        if has_query(&context.request, "acl") {
            return Ok(send_xml(xml::access_control_policy(), StatusCode::OK));
        }
        if has_query(&context.request, "location") {
            return Ok(send_xml(xml::bucket_location("us-east-1"), StatusCode::OK));
        }
        if unsupported_subresource(&context.request) {
            return Ok(base::send_error(
                "NotImplemented",
                "This S3 feature is not supported by Appwrite Storage.",
                context.request.uri(),
                StatusCode::NOT_IMPLEMENTED,
            ));
        }
        if has_query(&context.request, "uploads") {
            let storage = device::files(&context.project.id)?;
            let uploads = get_multipart_uploads(context, &db, &storage, &bucket_doc).await?;
            return Ok(send_xml(xml::list_multipart_uploads(&bucket_id, &uploads), StatusCode::OK));
        }

        let collection = schema::bucket_collection(&sequence_text(&bucket_doc));
        let mut all_files = Vec::new();
        let mut cursor: Option<Document> = None;
        loop {
            let mut queries = vec![Query::order_asc("$sequence", None), Query::limit(LIST_BATCH_SIZE)];
            if let Some(after) = &cursor {
                queries.push(Query::cursor_after(after));
            }
            let batch = db.authorization().skip(db.find(&collection, queries, PermissionType::Read)).await?;
            let len = batch.len() as i64;
            cursor = batch.last().cloned();
            all_files.extend(batch);
            if len < LIST_BATCH_SIZE {
                break;
            }
        }
        let files = unique_objects(all_files);

        let max_keys = parse_php_int(&query(&context.request, "max-keys", "1000"));
        let prefix = query(&context.request, "prefix", "");
        let delimiter = query(&context.request, "delimiter", "");

        if query(&context.request, "list-type", "") == "2" {
            let token = query(&context.request, "continuation-token", "");
            let start_after = query(&context.request, "start-after", "");
            return Ok(send_xml(
                xml::list_objects_v2(&bucket_id, &files, &prefix, &delimiter, max_keys, &token, &start_after),
                StatusCode::OK,
            ));
        }
        let marker = query(&context.request, "marker", "");
        return Ok(send_xml(
            xml::list_objects(&bucket_id, &files, &prefix, &delimiter, max_keys, &marker),
            StatusCode::OK,
        ));
    }

    authorize(context, &["files.read"]).await?;
    let db = context.db()?;
    let bucket_doc = bucket(&db, &bucket_id).await?;

    let upload_id = query(&context.request, "uploadId", "");
    if !upload_id.is_empty() {
        let upload = multipart_upload_for_bucket(context, &upload_id, &bucket_id, &key).await?;
        let parts_list = get_multipart_parts(&upload);
        return Ok(send_xml(xml::list_parts(&bucket_id, &key, &upload_id, &parts_list), StatusCode::OK));
    }

    let storage = device::files(&context.project.id)?;
    let is_acl = has_query(&context.request, "acl");
    let is_unsupported = unsupported_subresource(&context.request);
    let if_none_match = context.request.header_line_or("if-none-match", "");
    let if_match = context.request.header_line_or("if-match", "");

    for attempt in 0..=1 {
        // Local storage opens the file inside the per-object lock so an overwrite cannot unlink
        // it before the handle opens. Remote object stores (S3) never read inside the lock and
        // already handle concurrent version replacement via the retry loop below, so skip the
        // distributed Redis lock on non-Local devices to avoid serializing reads and 2 Redis RTTs.
        let (file, local_body) = if storage.kind() == DeviceType::Local {
            let lock_key = object_lock_key(&context.project.id, bucket_doc.id(), &key);
            with_lock(&context.state, &lock_key, LOCK_TTL_SECS, LOCK_TIMEOUT_SECS, || async {
                let file = get_object(&db, &bucket_doc, &key).await?;
                let path = file.string_or_empty(file_attr::PATH);
                let size = int_attr(&file, file_attr::SIZE_ORIGINAL, 0);
                let range = parse_range(&context.request, size);
                let etag = format!("\"{}\"", file.string_or_empty(file_attr::SIGNATURE));

                let body = if !is_head
                    && !is_acl
                    && !is_unsupported
                    && if_none_match != etag
                    && (if_match.is_empty() || if_match == etag)
                    && !matches!(range, RangeOutcome::Invalid)
                    && base::is_raw(storage.as_ref(), &file).await?
                {
                    let (offset, length) = match range {
                        RangeOutcome::None => (0, None),
                        RangeOutcome::Valid(start, end) => (start as u64, Some((end - start + 1) as u64)),
                        RangeOutcome::Invalid => unreachable!(),
                    };
                    Some(storage.read(&path, offset, length, None, None).await?)
                } else {
                    None
                };
                Ok((file, body))
            })
            .await?
        } else {
            (get_object(&db, &bucket_doc, &key).await?, None)
        };

        if is_acl {
            return Ok(send_xml(xml::access_control_policy(), StatusCode::OK));
        }
        if is_unsupported {
            return Ok(base::send_error(
                "NotImplemented",
                "This S3 feature is not supported by Appwrite Storage.",
                context.request.uri(),
                StatusCode::NOT_IMPLEMENTED,
            ));
        }

        let captured_path = file.string_or_empty(file_attr::PATH);
        let size = int_attr(&file, file_attr::SIZE_ORIGINAL, 0);
        let range = parse_range(&context.request, size);
        let etag = format!("\"{}\"", file.string_or_empty(file_attr::SIGNATURE));

        if if_none_match == etag {
            let mut response = Response::with_body(StatusCode::NOT_MODIFIED, "", Bytes::new());
            apply_content_headers(&mut response, &context.request, &file);
            response.add_header("ETag", etag);
            return Ok(response);
        }
        if !if_match.is_empty() && if_match != etag {
            return Ok(base::send_error(
                "PreconditionFailed",
                "At least one of the pre-conditions you specified did not hold.",
                context.request.uri(),
                StatusCode::PRECONDITION_FAILED,
            ));
        }

        let valid_range = match range {
            RangeOutcome::Invalid => {
                let mut response = base::send_error(
                    "InvalidRange",
                    "The requested range is not satisfiable.",
                    context.request.uri(),
                    StatusCode::RANGE_NOT_SATISFIABLE,
                );
                response.add_header("Content-Range", format!("bytes */{size}"));
                return Ok(response);
            }
            RangeOutcome::None => None,
            RangeOutcome::Valid(start, end) => Some((start, end)),
        };

        let mut response = Response::new();
        apply_content_headers(&mut response, &context.request, &file);
        response.add_header("ETag", etag).add_header("Accept-Ranges", "bytes");

        let last_mod_raw = file
            .get("$updatedAt")
            .map(to_text)
            .filter(|s| !s.is_empty())
            .or_else(|| file.get("$createdAt").map(to_text).filter(|s| !s.is_empty()));
        if let Some(dt) = last_mod_raw.as_deref().and_then(xml::parse_datetime) {
            response.add_header("Last-Modified", format_http_date(dt));
        }

        let metadata = doc_metadata(&file);
        if let Some(user_meta) = metadata.get("userMetadata").and_then(Json::as_object) {
            for (name, val) in user_meta {
                if let Some(text) = json_to_header(val) {
                    response.add_header(&format!("x-amz-meta-{name}"), text);
                }
            }
        }
        for (attr, header) in [
            ("cacheControl", "Cache-Control"),
            ("contentEncoding", "Content-Encoding"),
            ("contentLanguage", "Content-Language"),
            ("expires", "Expires"),
        ] {
            if let Some(val) = metadata.get(attr).and_then(Json::as_str).filter(|s| !s.is_empty()) {
                response.add_header(header, val);
            }
        }
        for (param, header) in [
            ("response-cache-control", "Cache-Control"),
            ("response-content-encoding", "Content-Encoding"),
            ("response-content-language", "Content-Language"),
            ("response-expires", "Expires"),
        ] {
            let val = query(&context.request, param, "");
            if !val.is_empty() {
                response.set_header(header, val);
            }
        }

        let length = match valid_range {
            Some((start, end)) => {
                response
                    .set_status(StatusCode::PARTIAL_CONTENT)
                    .add_header("Content-Range", format!("bytes {start}-{end}/{size}"));
                end - start + 1
            }
            None => size,
        };

        // S3 returns the original object representation verbatim (never HTTP-compressed by CompressionLayer),
        // including HEAD so Content-Length reflects the raw object size even with Accept-Encoding: gzip.
        response.disable_compression();

        if is_head {
            if context.request.method() == "HEAD" {
                response.add_header("Content-Length", length.to_string());
            } else {
                // Fastly rewrote HEAD to GET; declare length via custom header so the client
                // doesn't wait for body bytes.
                response.set_header("x-amz-meta-content-length", length.to_string());
            }
            response.stage(Bytes::new());
            return Ok(response);
        }

        let raw = if storage.kind() == DeviceType::Local {
            Ok(local_body.is_some())
        } else {
            base::is_raw(storage.as_ref(), &file).await
        };
        let delivery = match raw {
            Err(error) => Err(error),
            Ok(true) => deliver_object(storage.clone(), &captured_path, local_body, valid_range, length).await,
            Ok(false) => match appwrite_storage::original(context, storage.clone(), &file, valid_range).await {
                Ok(appwrite_storage::Contents::Whole(bytes)) if bytes.len() as i64 != length => {
                    Err(S3Error::Internal("Unexpected object length.".into()))
                }
                Ok(contents) => {
                    response.add_header("Content-Length", length.to_string());
                    appwrite_storage::stage(&mut response, contents);
                    return Ok(response);
                }
                Err(error) => Err(error.into()),
            },
        };
        match delivery {
            Ok(ObjectPayload::Whole(bytes)) => {
                response.add_header("Content-Length", length.to_string());
                response.stage(bytes);
                return Ok(response);
            }
            Ok(ObjectPayload::Streamed { first, rest, length }) => {
                let chunks = futures_util::stream::unfold((Some(first), rest), |(first, mut rest)| async move {
                    if let Some(first) = first {
                        return Some((Ok(first), (None, rest)));
                    }
                    match rest.recv().await? {
                        Ok(chunk) => Some((Ok(chunk), (None, rest))),
                        Err(err) => {
                            tracing::warn!(error = %err, "s3 object stream failed after first chunk");
                            Some((Err(Aborted), (None, rest)))
                        }
                    }
                });
                response.stage_stream(chunks, length);
                return Ok(response);
            }
            Err(err) => {
                if captured_path.is_empty() {
                    return Err(err);
                }
                let latest = get_object(&db, &bucket_doc, &key).await?;
                if latest.string_or_empty(file_attr::PATH) == captured_path {
                    return Err(err);
                }
                if attempt > 0 {
                    return Ok(base::send_error(
                        "SlowDown",
                        "The object changed repeatedly while it was being read. Please retry.",
                        context.request.uri(),
                        StatusCode::SERVICE_UNAVAILABLE,
                    ));
                }
                // A writer replaced the captured version before the backend GET opened: retry once.
            }
        }
    }

    Err(S3Error::Internal("Exhausted S3 read retries.".into()))
}

enum ObjectPayload {
    Whole(Bytes),
    Streamed { first: Bytes, rest: utopia_async::sync::mpsc::Receiver<S3Result<Bytes>>, length: usize },
}

struct ChannelSink {
    tx: utopia_async::sync::mpsc::Sender<S3Result<Bytes>>,
    remaining: usize,
}

#[async_trait]
impl Sink for ChannelSink {
    async fn write(&mut self, chunk: Bytes) -> io::Result<()> {
        if chunk.len() > self.remaining {
            return Err(io::Error::other("Object read exceeded its captured size."));
        }
        self.remaining -= chunk.len();
        if chunk.is_empty() {
            return Ok(());
        }
        self.tx.send(Ok(chunk)).await.map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "client disconnected"))
    }
}

async fn deliver_object(
    storage: Arc<dyn Device>,
    path: &str,
    local_body: Option<utopia_storage::Body>,
    range: Option<(i64, i64)>,
    length: i64,
) -> S3Result<ObjectPayload> {
    let expected = length.max(0) as usize;
    let small = length <= MAX_OUTPUT_CHUNK_SIZE;

    if storage.kind() == DeviceType::Local {
        let mut body = local_body.ok_or_else(|| {
            S3Error::Appwrite(Error::with_message(ErrorType::GeneralServerError, "Missing object stream."))
        })?;
        if small {
            let bytes = body.bytes().await?;
            if bytes.len() != expected {
                return Err(S3Error::Appwrite(Error::with_message(
                    ErrorType::GeneralServerError,
                    "Incomplete object read.",
                )));
            }
            return Ok(ObjectPayload::Whole(bytes));
        }

        let (tx, mut rx) = utopia_async::sync::mpsc::channel::<S3Result<Bytes>>(READ_AHEAD);
        utopia_async::spawn(async move {
            let mut remaining = expected;
            while remaining > 0 {
                let to_read = remaining.min(LOCAL_STREAM_CHUNK_SIZE);
                match body.read(to_read).await {
                    Ok(chunk) if chunk.is_empty() => {
                        let _ = tx
                            .send(Err(S3Error::Appwrite(Error::with_message(
                                ErrorType::GeneralServerError,
                                "Incomplete object read.",
                            ))))
                            .await;
                        return;
                    }
                    Ok(chunk) if chunk.len() > remaining => {
                        let _ = tx
                            .send(Err(S3Error::Appwrite(Error::with_message(
                                ErrorType::GeneralServerError,
                                "Object read exceeded its captured size.",
                            ))))
                            .await;
                        return;
                    }
                    Ok(chunk) => {
                        remaining -= chunk.len();
                        if tx.send(Ok(chunk)).await.is_err() {
                            return;
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(Err(S3Error::from(err))).await;
                        return;
                    }
                }
            }
        });

        return match rx.recv().await {
            None => {
                Err(S3Error::Appwrite(Error::with_message(ErrorType::GeneralServerError, "Incomplete object read.")))
            }
            Some(Err(err)) => Err(err),
            Some(Ok(first)) => Ok(ObjectPayload::Streamed { first, rest: rx, length: expected }),
        };
    }

    let offset = range.map_or(0u64, |(start, _)| start as u64);
    let req_len = range.map(|_| expected as u64);

    if small {
        let mut buf = Vec::with_capacity(expected);
        let mut remaining = expected;
        let mut sink = |chunk: Bytes| -> io::Result<()> {
            if chunk.len() > remaining {
                return Err(io::Error::other("Object read exceeded its captured size."));
            }
            remaining -= chunk.len();
            buf.extend_from_slice(&chunk);
            Ok(())
        };
        storage.stream(path, &mut sink, offset, req_len, None).await?;
        if remaining != 0 {
            return Err(S3Error::Appwrite(Error::with_message(
                ErrorType::GeneralServerError,
                "Incomplete object read.",
            )));
        }
        return Ok(ObjectPayload::Whole(Bytes::from(buf)));
    }

    let (tx, mut rx) = utopia_async::sync::mpsc::channel::<S3Result<Bytes>>(READ_AHEAD);
    let path_owned = path.to_owned();
    utopia_async::spawn(async move {
        let mut sink = ChannelSink { tx: tx.clone(), remaining: expected };
        match storage.stream(&path_owned, &mut sink, offset, req_len, None).await {
            Ok(()) if sink.remaining == 0 => {}
            Ok(()) => {
                let _ = tx
                    .send(Err(S3Error::Appwrite(Error::with_message(
                        ErrorType::GeneralServerError,
                        "Incomplete object read.",
                    ))))
                    .await;
            }
            Err(err) => {
                let _ = tx.send(Err(S3Error::from(err))).await;
            }
        }
    });

    match rx.recv().await {
        None => {
            if expected == 0 {
                Ok(ObjectPayload::Whole(Bytes::new()))
            } else {
                Err(S3Error::Appwrite(Error::with_message(ErrorType::GeneralServerError, "Incomplete object read.")))
            }
        }
        Some(Err(err)) => Err(err),
        Some(Ok(first)) => Ok(ObjectPayload::Streamed { first, rest: rx, length: expected }),
    }
}

fn apply_content_headers(response: &mut Response, request: &Request, file: &Document) {
    let stored_type = file.string(file_attr::MIME_TYPE).unwrap_or_else(|| "application/octet-stream".to_owned());
    let override_type = query(request, "response-content-type", "");
    let content_type = if !override_type.is_empty() { override_type } else { stored_type.clone() };

    let metadata = doc_metadata(file);
    let stored_disposition = metadata.get("contentDisposition").and_then(Json::as_str).unwrap_or("").to_owned();
    let override_disposition = query(request, "response-content-disposition", "");
    let disp = if !override_disposition.is_empty() { override_disposition } else { stored_disposition };

    response
        .set_content_type(&content_type, "")
        .add_header("Content-Security-Policy", "script-src 'none';")
        .set_header("X-Content-Type-Options", "nosniff");

    if requires_attachment(&[&stored_type, &content_type]) {
        response.set_header("Content-Disposition", disposition("attachment", &file.string_or_empty(file_attr::NAME)));
    } else if !disp.is_empty() {
        response.set_header("Content-Disposition", disp);
    }
}

fn requires_attachment(types: &[&str]) -> bool {
    for ct in types {
        let base = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        if base.is_empty() || base == "image/svg+xml" || !mimes::VIEWABLE.iter().any(|m| m.eq_ignore_ascii_case(&base))
        {
            return true;
        }
    }
    false
}

enum RangeOutcome {
    None,
    Invalid,
    Valid(i64, i64),
}

fn parse_range(request: &Request, size: i64) -> RangeOutcome {
    let header = request.header_line_or("range", "");
    let header = header.trim();
    if header.is_empty() {
        return RangeOutcome::None;
    }
    let Some(spec) = header.strip_prefix("bytes=") else {
        return RangeOutcome::Invalid;
    };
    if size <= 0 {
        return RangeOutcome::Invalid;
    }
    let Some((start_str, end_str)) = spec.split_once('-') else {
        return RangeOutcome::Invalid;
    };
    if (start_str.is_empty() && end_str.is_empty())
        || !start_str.bytes().all(|b| b.is_ascii_digit())
        || !end_str.bytes().all(|b| b.is_ascii_digit())
    {
        return RangeOutcome::Invalid;
    }
    if start_str.is_empty() {
        let Ok(suffix) = end_str.parse::<i64>() else {
            return RangeOutcome::Invalid;
        };
        if suffix <= 0 {
            return RangeOutcome::Invalid;
        }
        return RangeOutcome::Valid((size - suffix).max(0), (size - 1).max(0));
    }
    let Ok(start) = start_str.parse::<i64>() else {
        return RangeOutcome::Invalid;
    };
    let end = if end_str.is_empty() {
        size - 1
    } else {
        let Ok(e) = end_str.parse::<i64>() else {
            return RangeOutcome::Invalid;
        };
        e
    };
    if start >= size || start > end {
        return RangeOutcome::Invalid;
    }
    RangeOutcome::Valid(start, end.min(size - 1))
}

fn format_http_date(dt: time::OffsetDateTime) -> String {
    let utc = dt.to_offset(time::UtcOffset::UTC);
    let weekday = match utc.weekday() {
        time::Weekday::Monday => "Mon",
        time::Weekday::Tuesday => "Tue",
        time::Weekday::Wednesday => "Wed",
        time::Weekday::Thursday => "Thu",
        time::Weekday::Friday => "Fri",
        time::Weekday::Saturday => "Sat",
        time::Weekday::Sunday => "Sun",
    };
    let month = match utc.month() {
        time::Month::January => "Jan",
        time::Month::February => "Feb",
        time::Month::March => "Mar",
        time::Month::April => "Apr",
        time::Month::May => "May",
        time::Month::June => "Jun",
        time::Month::July => "Jul",
        time::Month::August => "Aug",
        time::Month::September => "Sep",
        time::Month::October => "Oct",
        time::Month::November => "Nov",
        time::Month::December => "Dec",
    };
    format!(
        "{weekday}, {:02} {month} {:04} {:02}:{:02}:{:02} GMT",
        utc.day(),
        utc.year(),
        utc.hour(),
        utc.minute(),
        utc.second()
    )
}

fn json_to_header(val: &Json) -> Option<String> {
    match val {
        Json::String(s) => Some(s.clone()),
        Json::Number(n) => Some(n.to_string()),
        Json::Bool(b) => Some(if *b { "1".into() } else { String::new() }),
        Json::Null => Some(String::new()),
        _ => None,
    }
}

/// PHP `(int)` cast for query values like `max-keys`: parses leading signed ASCII digits,
/// returning `0` for non-numeric input such as `"oops"`.
fn parse_php_int(raw: &str) -> i64 {
    let s = raw.trim_start();
    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    let digits_len = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits_len == 0 {
        return 0;
    }
    let val = rest[..digits_len].parse::<i64>().unwrap_or(i64::MAX);
    if neg { val.saturating_neg() } else { val }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_php_int_matches_php_cast() {
        assert_eq!(parse_php_int("1000"), 1000);
        assert_eq!(parse_php_int("0"), 0);
        assert_eq!(parse_php_int("oops"), 0);
        assert_eq!(parse_php_int(""), 0);
        assert_eq!(parse_php_int(" 42abc"), 42);
        assert_eq!(parse_php_int("-5"), -5);
    }

    #[utopia_async::test]
    async fn deliver_object_streams_large_local_files_without_buffering_whole() {
        let len = (MAX_OUTPUT_CHUNK_SIZE as usize) + 1024;
        let data = Bytes::from(vec![b'x'; len]);
        let body = utopia_storage::Body::from(data.clone());
        let local = Arc::new(utopia_storage::Local::new("/tmp"));

        let payload = deliver_object(local, "/tmp/ignored", Some(body), None, len as i64).await.unwrap();
        let ObjectPayload::Streamed { first, mut rest, length } = payload else {
            panic!("expected streamed payload for local object above MAX_OUTPUT_CHUNK_SIZE");
        };
        assert_eq!(length, len);
        assert!(first.len() <= LOCAL_STREAM_CHUNK_SIZE);
        let mut received = first.len();
        while let Some(chunk) = rest.recv().await {
            received += chunk.unwrap().len();
        }
        assert_eq!(received, len);
    }
}
