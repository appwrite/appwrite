//! AWS Signature V4 verifier (`Modules/S3/Auth/SignatureV4.php`).

use std::collections::{BTreeMap, HashMap};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, OnceLock};

use aws_lc_rs::{constant_time, digest, hmac};
use bytes::Bytes;
use lru::LruCache;
use time::format_description::well_known::Rfc2822;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time};
use utopia_async::sync::Semaphore;
use utopia_http::Request;

use appwrite_core::auth::{ApiKey, Owners, roles};
use appwrite_core::database::Project;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project::Key;
use appwrite_core::{Error, ErrorType, Result};

const MAX_CLOCK_SKEW: i64 = 900;
const MAX_PRESIGNED_EXPIRY: i64 = 604_800;
/// Bodies at or above this size are hashed on the blocking pool so large uploads
/// do not stall the Tokio executor thread.
pub(crate) const BLOCKING_HASH_THRESHOLD: usize = 256 * 1024;
const SIGNING_KEY_CACHE_CAPACITY: usize = 4096;
const MAX_CREDENTIAL_REGION_LEN: usize = 64;

#[derive(Hash, PartialEq, Eq)]
struct SigningKeyCacheKey {
    secret_hash: [u8; 32],
    date: [u8; 8],
    region: String,
}

static SIGNING_KEY_CACHE: OnceLock<Mutex<LruCache<SigningKeyCacheKey, [u8; 32]>>> = OnceLock::new();
/// Caps concurrent S3 blocking-pool hash jobs to at most half the shared Tokio
/// blocking pool so upload floods cannot starve logins, disk I/O, or previews.
static BLOCKING_HASH_LIMIT: OnceLock<Arc<Semaphore>> = OnceLock::new();

/// Result of verifying AWS Signature V4 authentication for a request.
#[derive(Debug, Clone)]
pub struct Verified {
    pub key: Key,
    pub scopes: Vec<String>,
    /// Verified lowercase 64-char hex SHA-256 of the raw request body when
    /// computed/verified during SigV4 checks (absent for `UNSIGNED-PAYLOAD`,
    /// presigned URLs, and `STREAMING-UNSIGNED-PAYLOAD-TRAILER`).
    pub payload_sha256: Option<String>,
}

const AUTH_QUERY_PARAMS: [&str; 6] =
    ["X-Amz-Algorithm", "X-Amz-Credential", "X-Amz-Date", "X-Amz-Expires", "X-Amz-Signature", "X-Amz-SignedHeaders"];

/// Verifies AWS Signature V4 (header or presigned query) against `project`'s API keys
/// and returns the matching key document, decoded scopes, and any verified payload SHA-256.
///
/// The AWS access key ID is the Appwrite project ID, or `<projectId>/<environmentId>` for an
/// environment of the project; the AWS secret is an Appwrite API key secret.
pub async fn verify(request: &Request, project: &Project, required_scopes: &[&str]) -> Result<Verified> {
    let authorization = request.header_line_or("authorization", "");
    let query_auth = query_authentication(request)?;

    if !authorization.is_empty() && query_auth.is_some() {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "Multiple AWS Signature V4 authentication methods were provided.",
        ));
    }

    let (credential, signed_headers, signature, date, expires, presigned) = if let Some(qa) = query_auth {
        let algorithm = qa.get("X-Amz-Algorithm").map(String::as_str).unwrap_or("");
        if algorithm != "AWS4-HMAC-SHA256" {
            return Err(Error::with_message(ErrorType::UserUnauthorized, "Unsupported AWS Signature V4 algorithm."));
        }
        let credential: Vec<String> =
            qa.get("X-Amz-Credential").map(|s| s.split('/').map(str::to_owned).collect()).unwrap_or_default();
        let signed_headers: Vec<String> =
            qa.get("X-Amz-SignedHeaders").map(|s| s.split(';').map(str::to_owned).collect()).unwrap_or_default();
        let signature = qa.get("X-Amz-Signature").cloned().unwrap_or_default();
        let date = qa.get("X-Amz-Date").cloned().unwrap_or_default();
        let expires = qa.get("X-Amz-Expires").cloned().unwrap_or_default();
        (credential, signed_headers, signature, date, Some(expires), true)
    } else {
        if !authorization.starts_with("AWS4-HMAC-SHA256 ") {
            return Err(Error::with_message(ErrorType::UserUnauthorized, "Missing AWS Signature V4 authentication."));
        }
        let parts = parse_authorization(&authorization);
        let credential: Vec<String> =
            parts.get("Credential").map(|s| s.split('/').map(str::to_owned).collect()).unwrap_or_default();
        let signed_headers: Vec<String> =
            parts.get("SignedHeaders").map(|s| s.split(';').map(str::to_owned).collect()).unwrap_or_default();
        let signature = parts.get("Signature").cloned().unwrap_or_default();
        let date = {
            let amz = request.header_line_or("x-amz-date", "");
            if !amz.is_empty() { amz } else { request.header_line_or("date", "") }
        };
        (credential, signed_headers, signature, date, None, false)
    };

    // The scope is the last four parts: the access key of an environment has a slash of its own.
    let (access_key, credential) = credential.split_at(credential.len().saturating_sub(4));
    let access_key = access_key.join("/");

    if credential.len() != 4
        || credential[0].is_empty()
        || !is_valid_region(&credential[1])
        || credential[2] != "s3"
        || credential[3] != "aws4_request"
    {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 credential scope."));
    }

    if access_key.is_empty() {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "Missing AWS credential project ID."));
    }
    let parent_id = project.document.string("parentId").unwrap_or_default();
    let environment_id = project.document.string("environmentId").unwrap_or_default();
    if access_key != project.id && (parent_id.is_empty() || access_key != format!("{parent_id}/{environment_id}")) {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "AWS credential project ID does not belong to the selected project.",
        ));
    }

    let normalized_signed_headers: Vec<String> =
        signed_headers.iter().map(|h| h.trim().to_ascii_lowercase()).filter(|h| !h.is_empty()).collect();
    let mut sorted_signed_headers = normalized_signed_headers.clone();
    sorted_signed_headers.sort();

    if signature.is_empty()
        || date.is_empty()
        || !is_lower_hex_64(&signature)
        || (presigned && !normalized_signed_headers.iter().any(|h| h == "host"))
        || (presigned && normalized_signed_headers != sorted_signed_headers)
    {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "Incomplete AWS Signature V4 authentication."));
    }

    verify_signed_amz_headers(request, &normalized_signed_headers)?;

    if presigned {
        validate_presigned_date(&date, &credential[0], expires.as_deref().unwrap_or(""))?;
    } else {
        validate_date(&date, &credential[0])?;
    }
    let cred_date: [u8; 8] = credential[0]
        .as_bytes()
        .try_into()
        .map_err(|_| Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 credential scope."))?;

    let scope = credential.join("/");
    let mut methods = vec![request.method().to_ascii_uppercase()];
    // Fastly may rewrite HeadObject/HeadBucket to GET while forwarding the
    // HEAD signature. Only retry HEAD when the SDK named that operation, so
    // a presigned HEAD URL cannot be replayed as GetObject.
    let op = operation(request);
    if methods[0] == "GET" && matches!(op.as_str(), "HeadObject" | "HeadBucket") {
        methods.push("HEAD".to_owned());
    }

    let (canonical_payload_hash, computed_body_sha256) = if presigned {
        ("UNSIGNED-PAYLOAD".to_owned(), None)
    } else {
        let header = request.header_line_or("x-amz-content-sha256", "");
        if header.is_empty() {
            let hash = sha256_hex_async(request.body()).await?;
            (hash.clone(), Some(hash))
        } else {
            (header, None)
        }
    };

    for method in &methods {
        let canonical =
            canonical_request(request, &normalized_signed_headers, presigned, method, &canonical_payload_hash);
        let canonical_hash = sha256_hex(canonical.as_bytes());
        let string_to_sign = format!("AWS4-HMAC-SHA256\n{date}\n{scope}\n{canonical_hash}");

        for key in &project.keys {
            if key.secret.is_empty() {
                continue;
            }
            let (cache_key, signing_key, was_cached) =
                signing_key(&key.secret, cred_date, &credential[1], &credential[2]);
            let expected = hmac_hex(&signing_key, string_to_sign.as_bytes());
            if !constant_time_eq(expected.as_bytes(), signature.as_bytes()) {
                continue;
            }
            // Only populate the global LRU after verifying the signature so unauthenticated
            // requests cannot evict other tenants' entries or amplify heap memory.
            if !was_cached {
                cache_signing_key(cache_key, signing_key);
            }

            let payload_sha256 = match verify_payload(request, presigned).await? {
                Some(hash) => Some(hash),
                None => computed_body_sha256,
            };

            let decoded = ApiKey::decode(project, &key.secret, &[], &Owners::default());
            let Some(api_key) = decoded else {
                return Err(Error::with_message(ErrorType::UserUnauthorized, "Invalid or expired API key."));
            };
            if api_key.role != roles::KEYS || api_key.expired {
                return Err(Error::with_message(ErrorType::UserUnauthorized, "Invalid or expired API key."));
            }

            if !required_scopes.iter().any(|req| api_key.scopes.iter().any(|s| s == req)) {
                return Err(Error::with_message(
                    ErrorType::GeneralUnauthorizedScope,
                    "API key is missing required S3 storage scopes.",
                ));
            }

            return Ok(Verified { key: key.clone(), scopes: api_key.scopes, payload_sha256 });
        }
    }

    Err(Error::with_message(ErrorType::UserUnauthorized, "Signature does not match."))
}

/// `x-amz-content-sha256` may stay unsigned: the canonical payload line binds it,
/// and presigned requests ignore it.
fn verify_signed_amz_headers(request: &Request, signed_headers: &[String]) -> Result<()> {
    for (name, _) in request.headers().iter() {
        let lower = name.to_ascii_lowercase();
        if lower.starts_with("x-amz-") && lower != "x-amz-content-sha256" && !signed_headers.iter().any(|h| h == &lower)
        {
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                "There were headers present in the request which were not signed.",
            ));
        }
    }
    Ok(())
}

async fn verify_payload(request: &Request, presigned: bool) -> Result<Option<String>> {
    if presigned {
        return Ok(None);
    }
    let expected = request.header_line_or("x-amz-content-sha256", "").trim().to_ascii_lowercase();
    if expected.is_empty() || expected == "unsigned-payload" || expected == "streaming-unsigned-payload-trailer" {
        return Ok(None);
    }
    if expected.starts_with("streaming-") {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Signed aws-chunked payloads are not supported.",
        ));
    }
    if !is_lower_hex_64(&expected) {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "Payload hash does not match x-amz-content-sha256.",
        ));
    }
    let actual = sha256_hex_async(request.body()).await?;
    if !constant_time_eq(expected.as_bytes(), actual.as_bytes()) {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "Payload hash does not match x-amz-content-sha256.",
        ));
    }
    Ok(Some(actual))
}

fn validate_presigned_date(date: &str, credential_date: &str, expires: &str) -> Result<()> {
    if expires.is_empty() || !expires.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 presigned URL expiry."));
    }
    let expires: i64 = expires.parse().map_err(|_| {
        Error::with_message(
            ErrorType::UserUnauthorized,
            "AWS Signature V4 presigned URL expiry is outside the allowed range.",
        )
    })?;
    if !(1..=MAX_PRESIGNED_EXPIRY).contains(&expires) {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "AWS Signature V4 presigned URL expiry is outside the allowed range.",
        ));
    }

    let ts = parse_amz_timestamp(date)?;
    if format_ymd(ts) != credential_date {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "AWS Signature V4 credential date does not match request timestamp.",
        ));
    }

    let now = OffsetDateTime::now_utc().unix_timestamp();
    let req_ts = ts.unix_timestamp();
    if req_ts - now > MAX_CLOCK_SKEW {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "AWS Signature V4 timestamp is outside the allowed time window.",
        ));
    }
    if now > req_ts.saturating_add(expires) {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "AWS Signature V4 presigned URL has expired."));
    }
    Ok(())
}

fn validate_date(date: &str, credential_date: &str) -> Result<()> {
    let ts = match parse_amz_timestamp(date) {
        Ok(ts) => ts,
        Err(_) => OffsetDateTime::parse(date.trim(), &Rfc2822)
            .map_err(|_| Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 timestamp."))?,
    };
    if format_ymd(ts) != credential_date {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "AWS Signature V4 credential date does not match request timestamp.",
        ));
    }
    let now = OffsetDateTime::now_utc().unix_timestamp();
    if (now - ts.unix_timestamp()).abs() > MAX_CLOCK_SKEW {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "AWS Signature V4 timestamp is outside the allowed time window.",
        ));
    }
    Ok(())
}

fn parse_amz_timestamp(raw: &str) -> Result<OffsetDateTime> {
    let b = raw.as_bytes();
    if !raw.is_ascii() || b.len() != 16 || b[8] != b'T' || b[15] != b'Z' {
        return Err(Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 timestamp."));
    }
    let parse_u = |range: std::ops::Range<usize>| -> Result<u32> {
        let s = &raw[range];
        if !s.bytes().all(|c| c.is_ascii_digit()) {
            return Err(Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 timestamp."));
        }
        s.parse::<u32>()
            .map_err(|_| Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 timestamp."))
    };
    let year = parse_u(0..4)? as i32;
    let month = Month::try_from(parse_u(4..6)? as u8)
        .map_err(|_| Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 timestamp."))?;
    let day = parse_u(6..8)? as u8;
    let hour = parse_u(9..11)? as u8;
    let minute = parse_u(11..13)? as u8;
    let second = parse_u(13..15)? as u8;
    let date = Date::from_calendar_date(year, month, day)
        .map_err(|_| Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 timestamp."))?;
    let time = Time::from_hms(hour, minute, second)
        .map_err(|_| Error::with_message(ErrorType::UserUnauthorized, "Invalid AWS Signature V4 timestamp."))?;
    Ok(PrimitiveDateTime::new(date, time).assume_utc())
}

fn format_ymd(dt: OffsetDateTime) -> String {
    let utc = dt.to_offset(time::UtcOffset::UTC);
    format!("{:04}{:02}{:02}", utc.year(), u8::from(utc.month()), utc.day())
}

fn parse_authorization(authorization: &str) -> HashMap<String, String> {
    let rest = authorization.strip_prefix("AWS4-HMAC-SHA256 ").unwrap_or("");
    let mut map = HashMap::new();
    for part in rest.split(',') {
        let (k, v) = part.trim().split_once('=').unwrap_or((part.trim(), ""));
        map.insert(k.to_owned(), v.to_owned());
    }
    map
}

fn query_authentication(request: &Request) -> Result<Option<HashMap<String, String>>> {
    let mut params = HashMap::new();
    let mut has_any = false;

    for (name, value) in query_pairs(request) {
        if !AUTH_QUERY_PARAMS.contains(&name.as_str()) {
            continue;
        }
        has_any = true;
        if params.contains_key(&name) {
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                "Duplicate AWS Signature V4 authentication parameter.",
            ));
        }
        params.insert(name, value);
    }

    if !has_any {
        return Ok(None);
    }

    for required in AUTH_QUERY_PARAMS {
        if !params.contains_key(required) {
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                "Incomplete AWS Signature V4 query authentication.",
            ));
        }
    }

    Ok(Some(params))
}

fn operation(request: &Request) -> String {
    let mut op = String::new();
    for (name, value) in query_pairs(request) {
        if name == "x-id" {
            op = value;
        }
    }
    op
}

fn canonical_request(
    request: &Request,
    signed_headers: &[String],
    presigned: bool,
    method: &str,
    payload_hash: &str,
) -> String {
    let mut headers: BTreeMap<String, String> = BTreeMap::new();
    for header in signed_headers {
        let header = header.trim().to_ascii_lowercase();
        if header.is_empty() {
            continue;
        }
        let value = if header == "accept-encoding" && request.has_header("fastly-orig-accept-encoding") {
            // Fastly normalizes Accept-Encoding before forwarding the request, but
            // preserves the value that the S3 client signed in this header.
            request.header_line_or("fastly-orig-accept-encoding", "")
        } else {
            request.header_line_or(&header, "")
        };
        headers.insert(header, collapse_whitespace(&value));
    }

    let mut canonical_headers = String::new();
    for (k, v) in &headers {
        canonical_headers.push_str(k);
        canonical_headers.push(':');
        canonical_headers.push_str(v);
        canonical_headers.push('\n');
    }
    let header_names: Vec<&str> = headers.keys().map(String::as_str).collect();

    format!(
        "{method}\n{}\n{}\n{canonical_headers}\n{}\n{payload_hash}",
        canonical_uri(request),
        canonical_query(request, presigned),
        header_names.join(";"),
    )
}

fn canonical_uri(request: &Request) -> String {
    let path = php_std::url::parse_url(request.uri().as_bytes())
        .and_then(|u| u.path().map(|p| String::from_utf8_lossy(p.as_ref()).into_owned()));
    match path {
        Some(p) if !p.is_empty() => p,
        _ => "/".to_owned(),
    }
}

fn canonical_query(request: &Request, presigned: bool) -> String {
    let mut pairs: Vec<(String, String)> = query_pairs(request)
        .into_iter()
        .filter(|(k, _)| !(presigned && k == "X-Amz-Signature"))
        .map(|(k, v)| (php_std::encoding::rawurlencode(k.as_bytes()), php_std::encoding::rawurlencode(v.as_bytes())))
        .collect();
    pairs.sort();
    pairs.into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&")
}

/// Raw query string pairs decoded with `rawurldecode` (preserving `+` as `+`, never space).
pub(crate) fn query_pairs(request: &Request) -> Vec<(String, String)> {
    let query = raw_query_string(request);
    if query.is_empty() {
        return Vec::new();
    }
    query
        .split('&')
        .map(|part| {
            let (name, value) = part.split_once('=').unwrap_or((part, ""));
            (rawurldecode_str(name), rawurldecode_str(value))
        })
        .collect()
}

pub(crate) fn raw_query_string(request: &Request) -> String {
    if let Some(q) = request.query_string()
        && !q.is_empty()
    {
        return q.to_owned();
    }
    php_std::url::parse_url(request.uri().as_bytes())
        .and_then(|u| u.query().map(|q| String::from_utf8_lossy(q.as_ref()).into_owned()))
        .unwrap_or_default()
}

pub(crate) fn rawurldecode_str(input: &str) -> String {
    String::from_utf8_lossy(&php_std::encoding::rawurldecode(input.as_bytes())).into_owned()
}

fn collapse_whitespace(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut prev_ws = false;
    for ch in value.trim().chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

pub(crate) fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let d = digest::digest(&digest::SHA256, data);
    let mut out = [0u8; 32];
    out.copy_from_slice(d.as_ref());
    out
}

pub(crate) fn sha256_hex(data: &[u8]) -> String {
    hex::encode(digest::digest(&digest::SHA256, data).as_ref())
}

pub(crate) async fn run_blocking_hash<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
    label: &'static str,
) -> Result<T> {
    let limiter = BLOCKING_HASH_LIMIT.get_or_init(|| {
        let workers = std::thread::available_parallelism().map(NonZeroUsize::get).unwrap_or(2);
        Arc::new(Semaphore::new((workers * 2).max(4)))
    });
    let permit = limiter
        .clone()
        .acquire_owned()
        .await
        .map_err(|err| Error::internal(format!("Failed to acquire {label}: {err}")))?;
    utopia_async::spawn_blocking(move || {
        let _permit = permit;
        f()
    })
    .await
    .map_err(|err| Error::internal(format!("Failed to hash {label}: {err}")))
}

pub(crate) async fn sha256_hex_async(data: &Bytes) -> Result<String> {
    if data.len() < BLOCKING_HASH_THRESHOLD {
        return Ok(sha256_hex(data.as_ref()));
    }
    let owned = data.clone();
    run_blocking_hash(move || sha256_hex(owned.as_ref()), "S3 payload").await
}

fn signing_key_cache() -> &'static Mutex<LruCache<SigningKeyCacheKey, [u8; 32]>> {
    SIGNING_KEY_CACHE.get_or_init(|| {
        Mutex::new(LruCache::new(NonZeroUsize::new(SIGNING_KEY_CACHE_CAPACITY).expect("non-zero cache capacity")))
    })
}

fn signing_key(secret: &str, date: [u8; 8], region: &str, service: &str) -> (SigningKeyCacheKey, [u8; 32], bool) {
    let cache_key =
        SigningKeyCacheKey { secret_hash: sha256_bytes(secret.as_bytes()), date, region: region.to_owned() };
    if let Ok(mut guard) = signing_key_cache().lock()
        && let Some(cached) = guard.get(&cache_key)
    {
        return (cache_key, *cached, true);
    }

    let k_date = hmac_bytes(format!("AWS4{secret}").as_bytes(), &date);
    let k_region = hmac_bytes(&k_date, region.as_bytes());
    let k_service = hmac_bytes(&k_region, service.as_bytes());
    let derived = hmac_bytes(&k_service, b"aws4_request");
    (cache_key, derived, false)
}

fn cache_signing_key(cache_key: SigningKeyCacheKey, derived: [u8; 32]) {
    if let Ok(mut guard) = signing_key_cache().lock() {
        guard.put(cache_key, derived);
    }
}

fn hmac_bytes(key: &[u8], data: &[u8]) -> [u8; 32] {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    let tag = hmac::sign(&key, data);
    let mut out = [0u8; 32];
    out.copy_from_slice(tag.as_ref());
    out
}

fn hmac_hex(key: &[u8], data: &[u8]) -> String {
    hex::encode(hmac_bytes(key, data))
}

fn is_valid_region(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_CREDENTIAL_REGION_LEN
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_lower_hex_64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    constant_time::verify_slices_are_equal(a, b).is_ok()
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use utopia_database::Document;

    use super::*;

    fn test_project(keys: Vec<Key>) -> Project {
        let mut project = Project::empty();
        project.id = "project-test".into();
        project.keys = keys;
        project.document = Document::empty();
        project
    }

    fn key(id: &str, name: &str, secret: &str, scopes: &[&str]) -> Key {
        Key {
            id: id.into(),
            sequence: "1".into(),
            name: name.into(),
            secret: secret.into(),
            scopes: scopes.iter().map(|s| (*s).to_owned()).collect(),
            expire: None,
            accessed_at: None,
            sdks: Vec::new(),
        }
    }

    fn amz_now(offset_secs: i64) -> String {
        let dt = OffsetDateTime::from_unix_timestamp(OffsetDateTime::now_utc().unix_timestamp() + offset_secs).unwrap();
        format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
            dt.year(),
            u8::from(dt.month()),
            dt.day(),
            dt.hour(),
            dt.minute(),
            dt.second()
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn signed_request(
        method: &str,
        uri: &str,
        body: &[u8],
        secret: &str,
        payload_hash: Option<&str>,
        query: &str,
        date: Option<String>,
        extra: &[(&str, &str)],
    ) -> Request {
        let date = date.unwrap_or_else(|| amz_now(0));
        let short_date = &date[..8];
        let hash = payload_hash.map(str::to_owned).unwrap_or_else(|| sha256_hex(body));

        let mut hdrs: BTreeMap<String, String> = BTreeMap::new();
        hdrs.insert("host".into(), "cloud.appwrite.test".into());
        hdrs.insert("x-amz-content-sha256".into(), hash.clone());
        hdrs.insert("x-amz-date".into(), date.clone());
        for (k, v) in extra {
            hdrs.insert(k.to_ascii_lowercase(), (*v).to_owned());
        }

        let signed_headers: Vec<&str> = hdrs.keys().map(String::as_str).collect();
        let signed_headers_str = signed_headers.join(";");
        let mut canonical_headers = String::new();
        for (k, v) in &hdrs {
            canonical_headers.push_str(&format!("{k}:{}\n", collapse_whitespace(v)));
        }

        let canonical = format!("{method}\n{uri}\n{query}\n{canonical_headers}\n{signed_headers_str}\n{hash}");
        let scope = format!("{short_date}/us-east-1/s3/aws4_request");
        let sts = format!("AWS4-HMAC-SHA256\n{date}\n{scope}\n{}", sha256_hex(canonical.as_bytes()));
        let date_bytes: [u8; 8] = short_date.as_bytes().try_into().unwrap();
        let (_, derived, _) = signing_key(secret, date_bytes, "us-east-1", "s3");
        let sig = hmac_hex(&derived, sts.as_bytes());
        let auth = format!(
            "AWS4-HMAC-SHA256 Credential=project-test/{scope}, SignedHeaders={signed_headers_str}, Signature={sig}"
        );

        let target = if query.is_empty() { uri.to_owned() } else { format!("{uri}?{query}") };
        let mut builder = http::Request::builder().method(method).uri(target);
        for (k, v) in &hdrs {
            builder = builder.header(k.as_str(), v.as_str());
        }
        builder = builder.header("authorization", auth);
        let (parts, ()) = builder.body(()).unwrap().into_parts();
        Request::from_http(&parts, Bytes::copy_from_slice(body), None)
    }

    fn presigned_request(access_key: &str, method: &str, uri: &str, secret: &str, date: &str, expires: i64) -> Request {
        let short_date = &date[..8];
        let scope = format!("{short_date}/us-east-1/s3/aws4_request");
        let cred = format!("{access_key}/{scope}");
        let expires_str = expires.to_string();
        let params = [
            ("X-Amz-Algorithm", "AWS4-HMAC-SHA256"),
            ("X-Amz-Credential", cred.as_str()),
            ("X-Amz-Date", date),
            ("X-Amz-Expires", expires_str.as_str()),
            ("X-Amz-SignedHeaders", "host"),
        ];
        let mut encoded: Vec<String> = params
            .iter()
            .map(|(k, v)| {
                format!(
                    "{}={}",
                    php_std::encoding::rawurlencode(k.as_bytes()),
                    php_std::encoding::rawurlencode(v.as_bytes())
                )
            })
            .collect();
        encoded.sort();
        let canonical_query = encoded.join("&");
        let canonical =
            format!("{method}\n{uri}\n{canonical_query}\nhost:cloud.appwrite.test\n\nhost\nUNSIGNED-PAYLOAD");
        let sts = format!("AWS4-HMAC-SHA256\n{date}\n{scope}\n{}", sha256_hex(canonical.as_bytes()));
        let date_bytes: [u8; 8] = short_date.as_bytes().try_into().unwrap();
        let (_, derived, _) = signing_key(secret, date_bytes, "us-east-1", "s3");
        let sig = hmac_hex(&derived, sts.as_bytes());
        let query = format!("{canonical_query}&X-Amz-Signature={sig}");
        let (parts, ()) = http::Request::builder()
            .method(method)
            .uri(format!("{uri}?{query}"))
            .header("host", "cloud.appwrite.test")
            .body(())
            .unwrap()
            .into_parts();
        Request::from_http(&parts, Bytes::new(), None)
    }

    #[utopia_async::test]
    async fn verifies_valid_header_and_presigned_requests() {
        let secret = "test-api-key-secret";
        let project = test_project(vec![key("key-test", "S3 Key", secret, &["files.read", "files.write"])]);

        let req = signed_request("GET", "/v1/s3/bucket/object.txt", b"", secret, None, "", None, &[]);
        let verified = verify(&req, &project, &["files.read"]).await.unwrap();
        assert_eq!(verified.key.id, "key-test");
        assert_eq!(verified.payload_sha256.as_deref(), Some(sha256_hex(b"").as_str()));

        let unsigned = signed_request(
            "GET",
            "/v1/s3/bucket",
            b"",
            secret,
            Some("UNSIGNED-PAYLOAD"),
            "delimiter=%2F&list-type=2&max-keys=100",
            None,
            &[],
        );
        let verified_unsigned = verify(&unsigned, &project, &["files.read"]).await.unwrap();
        assert_eq!(verified_unsigned.key.id, "key-test");
        assert_eq!(verified_unsigned.payload_sha256, None);

        let pre = presigned_request("project-test", "PUT", "/v1/s3/bucket/object.txt", secret, &amz_now(0), 60);
        let verified_pre = verify(&pre, &project, &["files.write"]).await.unwrap();
        assert_eq!(verified_pre.key.id, "key-test");
        assert_eq!(verified_pre.payload_sha256, None);
    }

    #[utopia_async::test]
    async fn matches_the_access_key_to_the_project_or_environment() {
        let secret = "test-api-key-secret";
        let project = test_project(vec![key("key-test", "S3 Key", secret, &["files.read"])]);
        let mut environment = test_project(vec![key("key-test", "S3 Key", secret, &["files.read"])]);
        environment.id = "environment-test".into();
        environment.document.put("parentId", "project-test".into());
        environment.document.put("environmentId", "staging".into());

        for (access_key, resolved, accepted) in [
            ("project-test/staging", &environment, true),
            ("project-test/staging", &project, false),
            ("project-test", &environment, false),
            ("project-test/other", &environment, false),
        ] {
            // The access key is not part of what a header signature covers.
            let signed = signed_request("GET", "/v1/s3/bucket/object.txt", b"", secret, None, "", None, &[]);
            let mut builder = http::Request::builder().method("GET").uri("/v1/s3/bucket/object.txt");
            for (name, values) in signed.headers().iter() {
                for v in values {
                    builder = builder
                        .header(name, v.replace("Credential=project-test/", &format!("Credential={access_key}/")));
                }
            }
            let (parts, ()) = builder.body(()).unwrap().into_parts();
            let header = Request::from_http(&parts, Bytes::new(), None);
            assert_eq!(
                verify(&header, resolved, &["files.read"]).await.is_ok(),
                accepted,
                "{access_key} in {}",
                resolved.id
            );

            let presigned = presigned_request(access_key, "GET", "/v1/s3/bucket/object.txt", secret, &amz_now(0), 60);
            assert_eq!(
                verify(&presigned, resolved, &["files.read"]).await.is_ok(),
                accepted,
                "presigned {access_key} in {}",
                resolved.id
            );
        }
    }

    #[utopia_async::test]
    async fn verifies_fastly_head_rewrite_and_orig_accept_encoding() {
        let secret = "test-api-key-secret";
        let project = test_project(vec![key("key-test", "S3 Key", secret, &["files.read", "buckets.read"])]);

        // HeadObject signed as HEAD, forwarded as GET with x-id=HeadObject.
        let head = signed_request("HEAD", "/v1/s3/bucket/object.txt", b"", secret, None, "x-id=HeadObject", None, &[]);
        let mut builder = http::Request::builder().method("GET").uri("/v1/s3/bucket/object.txt?x-id=HeadObject");
        for (name, values) in head.headers().iter() {
            for v in values {
                builder = builder.header(name, v.as_str());
            }
        }
        let (parts, ()) = builder.body(()).unwrap().into_parts();
        let rewritten = Request::from_http(&parts, Bytes::new(), None);
        assert_eq!(verify(&rewritten, &project, &["files.read"]).await.unwrap().key.id, "key-test");

        // HEAD without x-id=HeadObject must NOT verify as GET.
        let plain_head = signed_request("HEAD", "/v1/s3/bucket/object.txt", b"", secret, None, "", None, &[]);
        let mut builder = http::Request::builder().method("GET").uri("/v1/s3/bucket/object.txt");
        for (name, values) in plain_head.headers().iter() {
            for v in values {
                builder = builder.header(name, v.as_str());
            }
        }
        let (parts, ()) = builder.body(()).unwrap().into_parts();
        let replayed = Request::from_http(&parts, Bytes::new(), None);
        assert!(verify(&replayed, &project, &["files.read"]).await.is_err());

        // Fastly orig accept-encoding substitution.
        let orig = signed_request("GET", "/v1/s3", b"", secret, None, "", None, &[("accept-encoding", "identity")]);
        let mut builder = http::Request::builder().method("GET").uri("/v1/s3");
        for (name, values) in orig.headers().iter() {
            if name.eq_ignore_ascii_case("accept-encoding") {
                builder = builder.header("accept-encoding", "");
                builder = builder.header("fastly-orig-accept-encoding", "identity");
            } else {
                for v in values {
                    builder = builder.header(name, v.as_str());
                }
            }
        }
        let (parts, ()) = builder.body(()).unwrap().into_parts();
        let forwarded = Request::from_http(&parts, Bytes::new(), None);
        assert_eq!(verify(&forwarded, &project, &["buckets.read"]).await.unwrap().key.id, "key-test");
    }

    #[utopia_async::test]
    async fn rejects_expired_unsigned_amz_tampered_and_missing_scope() {
        let secret = "test-api-key-secret";
        let project = test_project(vec![key("key-test", "S3 Key", secret, &["files.read"])]);

        // Expired presigned URL.
        let expired = presigned_request("project-test", "GET", "/v1/s3/bucket/object.txt", secret, &amz_now(-120), 60);
        assert!(verify(&expired, &project, &["files.read"]).await.is_err());

        // Missing scope.
        let put = signed_request("PUT", "/v1/s3/bucket/object.txt", b"body", secret, None, "", None, &[]);
        let err = verify(&put, &project, &["files.write"]).await.unwrap_err();
        assert_eq!(err.kind, ErrorType::GeneralUnauthorizedScope);

        // Tampered body.
        let ok = signed_request("PUT", "/v1/s3/bucket/object.txt", b"original", secret, None, "", None, &[]);
        let mut builder = http::Request::builder().method("PUT").uri("/v1/s3/bucket/object.txt");
        for (name, values) in ok.headers().iter() {
            for v in values {
                builder = builder.header(name, v.as_str());
            }
        }
        let (parts, ()) = builder.body(()).unwrap().into_parts();
        let tampered = Request::from_http(&parts, Bytes::from_static(b"tampered"), None);
        assert!(verify(&tampered, &project, &["files.read"]).await.is_err());

        // Unsigned x-amz-* header.
        let mut builder = http::Request::builder().method("PUT").uri("/v1/s3/bucket/object.txt");
        for (name, values) in ok.headers().iter() {
            for v in values {
                builder = builder.header(name, v.as_str());
            }
        }
        builder = builder.header("x-amz-copy-source", "bucket/other.txt");
        let (parts, ()) = builder.body(()).unwrap().into_parts();
        let unsigned_amz = Request::from_http(&parts, Bytes::from_static(b"original"), None);
        assert!(verify(&unsigned_amz, &project, &["files.read"]).await.is_err());

        // Clock skew > 900s.
        let old = signed_request("GET", "/v1/s3/bucket/object.txt", b"", secret, None, "", Some(amz_now(-901)), &[]);
        assert!(verify(&old, &project, &["files.read"]).await.is_err());
        let future = signed_request("GET", "/v1/s3/bucket/object.txt", b"", secret, None, "", Some(amz_now(901)), &[]);
        assert!(verify(&future, &project, &["files.read"]).await.is_err());

        // Malformed 16-byte UTF-8 multibyte X-Amz-Date must return Unauthorized without panicking.
        let utf8_date = "20260101T0000\u{00E9}Z";
        assert_eq!(utf8_date.len(), 16);
        assert!(parse_amz_timestamp(utf8_date).is_err());

        // Signed aws-chunked streaming payloads (anything other than STREAMING-UNSIGNED-PAYLOAD-TRAILER)
        // must be rejected rather than silently accepted.
        let streaming_ecdsa = signed_request(
            "PUT",
            "/v1/s3/bucket/object.txt",
            b"body",
            secret,
            Some("STREAMING-AWS4-ECDSA-P256-SHA256-PAYLOAD"),
            "",
            None,
            &[],
        );
        let err = verify(&streaming_ecdsa, &project, &["files.read"]).await.unwrap_err();
        assert_eq!(err.kind, ErrorType::GeneralArgumentInvalid);

        // Single-byte `"0"` payload must hash `"0"` (not empty string).
        let zero_req = signed_request("PUT", "/v1/s3/bucket/zero.txt", b"0", secret, None, "", None, &[]);
        let zero_verified = verify(&zero_req, &project, &["files.read"]).await.unwrap();
        assert_eq!(zero_verified.key.id, "key-test");
        assert_eq!(zero_verified.payload_sha256.as_deref(), Some(sha256_hex(b"0").as_str()));

        // Duplicate `x-id` query parameters must resolve to the LAST value (matching `base::parse_query_map`),
        // so a HEAD signature cannot be replayed as GET via `?x-id=HeadObject&x-id=GetObject`.
        let head_dup = signed_request(
            "HEAD",
            "/v1/s3/bucket/object.txt",
            b"",
            secret,
            None,
            "x-id=GetObject&x-id=HeadObject",
            None,
            &[],
        );
        let mut builder =
            http::Request::builder().method("GET").uri("/v1/s3/bucket/object.txt?x-id=HeadObject&x-id=GetObject");
        for (name, values) in head_dup.headers().iter() {
            for v in values {
                builder = builder.header(name, v.as_str());
            }
        }
        let (parts, ()) = builder.body(()).unwrap().into_parts();
        let replayed_dup = Request::from_http(&parts, Bytes::new(), None);
        assert_eq!(operation(&replayed_dup), "GetObject");
        assert!(verify(&replayed_dup, &project, &["files.read"]).await.is_err());
    }

    #[test]
    fn signing_key_cache_returns_consistent_and_isolated_keys() {
        let (k1, a1, _) = signing_key("secret-a", *b"20261223", "us-east-1", "s3");
        cache_signing_key(k1, a1);
        let (_, a2, hit) = signing_key("secret-a", *b"20261223", "us-east-1", "s3");
        let (_, b, _) = signing_key("secret-b", *b"20261223", "us-east-1", "s3");
        let (_, next_day, _) = signing_key("secret-a", *b"20261224", "us-east-1", "s3");
        assert!(hit);
        assert_eq!(a1, a2);
        assert_ne!(a1, b);
        assert_ne!(a1, next_day);
    }

    #[utopia_async::test]
    async fn unauthenticated_requests_cannot_poison_cache_or_pass_invalid_region() {
        let secret = "unauth-cache-secret";
        let project = test_project(vec![key("k1", "K1", secret, &["files.read"])]);
        let unique_region = "r-unauth-401-probe";
        let now = amz_now(0);
        let date_stamp: [u8; 8] = now.as_bytes()[..8].try_into().unwrap();
        let bad_sig = "0".repeat(64);
        let auth_hdr = format!(
            "AWS4-HMAC-SHA256 Credential=project-test/{}/{unique_region}/s3/aws4_request, SignedHeaders=host;x-amz-date, Signature={bad_sig}",
            &now[..8]
        );
        let (parts, ()) = http::Request::builder()
            .method("GET")
            .uri("/v1/s3/bucket/object.txt")
            .header("host", "cloud.appwrite.test")
            .header("x-amz-date", &now)
            .header("x-amz-content-sha256", "UNSIGNED-PAYLOAD")
            .header("authorization", auth_hdr)
            .body(())
            .unwrap()
            .into_parts();
        let req = Request::from_http(&parts, Bytes::new(), None);
        assert!(verify(&req, &project, &["files.read"]).await.is_err());

        // Failed signature must NOT have inserted into SIGNING_KEY_CACHE.
        let (_, _, was_cached) = signing_key(secret, date_stamp, unique_region, "s3");
        assert!(!was_cached, "failed 401 request must never populate signing key cache");

        // Oversized region (>64 chars) and malformed header signature must be rejected up front.
        let long_region = "a".repeat(MAX_CREDENTIAL_REGION_LEN + 1);
        let bad_region_hdr = format!(
            "AWS4-HMAC-SHA256 Credential=project-test/{}/{long_region}/s3/aws4_request, SignedHeaders=host;x-amz-date, Signature={bad_sig}",
            &now[..8]
        );
        let (parts, ()) = http::Request::builder()
            .method("GET")
            .uri("/v1/s3/bucket/object.txt")
            .header("host", "cloud.appwrite.test")
            .header("x-amz-date", &now)
            .header("authorization", bad_region_hdr)
            .body(())
            .unwrap()
            .into_parts();
        let bad_region_req = Request::from_http(&parts, Bytes::new(), None);
        assert!(verify(&bad_region_req, &project, &["files.read"]).await.is_err());

        let non_hex_hdr = format!(
            "AWS4-HMAC-SHA256 Credential=project-test/{}/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-date, Signature=not-64-hex",
            &now[..8]
        );
        let (parts, ()) = http::Request::builder()
            .method("GET")
            .uri("/v1/s3/bucket/object.txt")
            .header("host", "cloud.appwrite.test")
            .header("x-amz-date", &now)
            .header("authorization", non_hex_hdr)
            .body(())
            .unwrap()
            .into_parts();
        let non_hex_req = Request::from_http(&parts, Bytes::new(), None);
        assert!(verify(&non_hex_req, &project, &["files.read"]).await.is_err());
    }
}
