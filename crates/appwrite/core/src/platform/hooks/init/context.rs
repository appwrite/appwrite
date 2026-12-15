//! Events, audit context and response cache (PHP:
//! `app/controllers/shared/api.php`, the `api` group's init hook that sets
//! the events queue and the audit context and reads the `cache` label;
//! hooks.json `context`). The events and audit context are read from the
//! route by the shutdown hooks; this module holds the cache read.

use http::StatusCode;
use serde_json::Value;
use utopia_database::datetime::Timestamp;
use utopia_database::validator::authorization::Input;
use utopia_database::{Document, PermissionType};
use utopia_http::Response;

use crate::Result;
use crate::auth::roles;
use crate::database::documents::Attributes;
use crate::error::{Error, ErrorType};
use crate::platform::context::Context;
use crate::platform::hooks::resources::resource_token::resource_token;
use crate::platform::hooks::shutdown::cache_write;

/// `APP_LIMIT_AUDIT_REASON_LENGTH`.
const REASON_LENGTH: usize = 256;

/// `Appwrite\Event\Validator\Reason`: one line of UTF-8 text of at most
/// [`REASON_LENGTH`] characters, without control characters, line or
/// paragraph separators or bidirectional overrides.
fn reason_valid(value: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(value) else { return false };
    if text.chars().count() > REASON_LENGTH {
        return false;
    }
    text.chars().all(|c| {
        let c = c as u32;
        !(c < 0x20
            || (0x7F..=0x9F).contains(&c)
            || c == 0x2028
            || c == 0x2029
            || (0x202A..=0x202E).contains(&c)
            || (0x2066..=0x2069).contains(&c))
    })
}

/// How long a cached response is served (180 days).
const CACHE_TTL: i64 = 60 * 60 * 24 * 180;
/// `APP_CACHE_UPDATE`: a hit refreshes the cache entry this often.
const CACHE_UPDATE: i64 = 24 * 60 * 60;
/// `APP_PROJECT_ACCESS`: a file's `transformedAt` is refreshed this often.
const PROJECT_ACCESS: i64 = 24 * 60 * 60;
/// The image preview route, whose cache the plan's image transformations
/// switch also governs.
const PREVIEW: &str = "/v1/storage/buckets/:bucketId/files/:fileId/preview";

/// The `api` group's context hook, after the events and audit context
/// (which the shutdown reads from the route): resolves the resource token,
/// and for routes labelled `cache` serves a stored response (`hit`, after
/// the bucket, file and token checks) or marks a `miss` for the action to
/// fill. Shadow mode neither reads nor writes the response cache: a hit
/// refreshes the entry and a stale one is deleted.
pub(in crate::platform) async fn context(context: &mut Context) -> Result<()> {
    let token = resource_token(context).await?;
    // Why the caller made this request, shown next to it in Activity. Always
    // percent-decoded, so clients that cannot send non-ASCII header bytes can
    // send any language. Validated before trimming, so an encoded line break
    // or NUL at either end is refused rather than dropped.
    let raw = context.request.header_line_or("x-appwrite-reason", "");
    let reason = php_std::encoding::rawurldecode(raw.as_bytes());
    if !reason_valid(&reason) {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            format!(
                "Invalid X-Appwrite-Reason header value: Value must be one line of UTF-8 text of at most {REASON_LENGTH} characters, without control characters. Percent-encode it with encodeURIComponent."
            ),
        ));
    }
    // Download, view and preview read the token after this hook. A cache
    // miss returns before the action, so keep it on the context either way.
    context.resource_token = token.clone();
    if !context.route.labels.cache || context.state.is_shadow() {
        return Ok(());
    }
    let roles = context.roles.clone();
    let key_user = roles::is_key(&roles);
    let privileged = context.is_privileged();
    let preview = context.route.path == PREVIEW;
    // `$plan['imageTransformations'] === -1`.
    let disabled = context.state.hooks.plan(context).is_some_and(|plan| {
        plan.get("imageTransformations").and_then(Value::as_i64) == Some(-1)
            && plan.get("imageTransformations").is_some_and(Value::is_i64)
    }) && !privileged;

    // `auto` params resolved from the Accept header: the response varies by Accept.
    let negotiated = context.negotiated_params();
    let key = cache_write::identifier(
        context.request.uri(),
        &cache_write::keyed(context.request.params(), &negotiated),
        context.route.labels.cache_params,
        context.request.header_or_empty("x-appwrite-project"),
    );
    let db = context.db()?;
    let authorization = db.authorization();
    let log = authorization.skip(db.get_document("cache", &key, Vec::new(), false)).await?;
    let root = context.state.config.storage_cache.join(format!("app-{}", context.project.id));
    let cache = utopia_cache::Cache::new(utopia_cache::Filesystem::new(root));
    let data = cache
        .load(&key, CACHE_TTL, "")
        .await
        .map_err(|e| Error::with_message(ErrorType::GeneralUnknown, e.to_string()))?;
    // `!empty($data)`.
    let data = match data {
        Some(php_std::Value::Str(s)) if !s.as_bytes().is_empty() && s.as_bytes() != b"0" => Some(s.as_bytes().to_vec()),
        _ => None,
    };
    let miss = |context: &mut Context| {
        context.response_headers.push(("cache-control", "no-cache, no-store, must-revalidate".to_owned()));
        context.response_headers.push(("pragma", "no-cache".to_owned()));
        context.response_headers.push(("expires", "0".to_owned()));
        context.response_headers.push(("x-appwrite-cache", "miss".to_owned()));
    };
    let (Some(data), false) = (data, log.is_empty()) else {
        miss(context);
        return Ok(());
    };

    let mut cache_control = format!("private, max-age={CACHE_TTL}");
    let resource_type = log.string_or_empty("resourceType");
    let mut parts = resource_type.split('/');
    if parts.next() == Some("bucket") && (!preview || !disabled) {
        let bucket_id = parts.next().unwrap_or("");
        let bucket = authorization.skip(db.get_document("buckets", bucket_id, Vec::new(), false)).await?;
        let bucket_sequence = crate::database::documents::sequence_text(&bucket);
        let is_token = token.as_ref().is_some_and(|t| t.bucket_internal_id == bucket_sequence);
        if bucket.is_empty() || (bucket.boolean("enabled") != Some(true) && !key_user && !privileged) {
            return Err(Error::new(ErrorType::StorageBucketNotFound));
        }
        if bucket.boolean("transformations") == Some(false) && !key_user && !privileged {
            return Err(Error::new(ErrorType::StorageBucketTransformationsDisabled));
        }
        let file_security = bucket.boolean("fileSecurity").unwrap_or(false);
        let read = bucket.permissions_by_type("read").unwrap_or_default();
        let valid = context.authorization.is_valid(&Input::new(PermissionType::Read, read));
        if !file_security && !valid && !is_token {
            return Err(Error::new(ErrorType::UserUnauthorized));
        }
        let resource = log.string_or_empty("resource");
        let file_id = resource.split('/').nth(1).unwrap_or("");
        let collection = format!("bucket_{bucket_sequence}");
        let file = if file_security && !valid && !is_token {
            db.get_document(&collection, file_id, Vec::new(), false).await?
        } else {
            authorization.skip(db.get_document(&collection, file_id, Vec::new(), false)).await?
        };
        let file_sequence = crate::database::documents::sequence_text(&file);
        if token.as_ref().is_some_and(|t| t.file_internal_id != file_sequence) {
            return Err(Error::new(ErrorType::UserUnauthorized));
        }
        if file.is_empty() {
            return Err(Error::new(ErrorType::StorageFileNotFound));
        }
        // Cached before this file existed: a deleted file with the same ID, whose
        // entries the deletes worker has not purged yet.
        if log.created_at().unwrap_or("") < file.created_at().unwrap_or("") {
            if context.project_maintenance().await {
                authorization.skip(db.delete_document("cache", log.id())).await?;
                cache
                    .purge(&key, "")
                    .await
                    .map_err(|e| Error::with_message(ErrorType::GeneralUnknown, e.to_string()))?;
            }
            miss(context);
            return Ok(());
        }
        // A console user's view does not count as a transformation.
        if !privileged {
            let now = Timestamp::now();
            let stale = file.datetime("transformedAt").is_none_or(|at| at < now.add_seconds(-PROJECT_ACCESS));
            if stale && context.project_maintenance().await {
                let mut updates = Document::default();
                updates.put("transformedAt", now.into());
                let collection = format!("bucket_{}", file.string_or_empty("bucketInternalId"));
                authorization.skip(db.update_document(&collection, file.id(), updates)).await?;
            }
        }
        // `cacheControlForStorage` (CE: the same private max-age).
        if preview {
            cache_control = format!("private, max-age={CACHE_TTL}");
        }
    }

    let now = Timestamp::now();
    if log.datetime("accessedAt").is_none_or(|at| at < now.add_seconds(-CACHE_UPDATE))
        && context.project_maintenance().await
    {
        let mut updates = Document::default();
        updates.put("accessedAt", now.into());
        authorization.skip(db.update_document("cache", log.id(), updates)).await?;
        // Refreshes the file's time, which the TTL reads.
        let saved = cache.save(&key, &php_std::Value::Str(php_std::Str::from(data.clone())), "", 0).await;
        saved.map_err(|e| Error::with_message(ErrorType::GeneralUnknown, e.to_string()))?;
    }

    let mime = log.string_or_empty("mimeType");
    if !preview || !disabled {
        let mut response = Response::with_body(StatusCode::OK, &mime, data);
        response.add("cache-control", &cache_control);
        response.add("x-appwrite-cache", "hit");
        if !negotiated.is_empty() {
            response.add("vary", "Accept");
        }
        context.send(response);
    } else {
        context.response_headers.push(("cache-control", cache_control));
        context.response_headers.push(("x-appwrite-cache", "hit".to_owned()));
        if !negotiated.is_empty() {
            context.response_headers.push(("vary", "Accept".to_owned()));
        }
    }
    Ok(())
}
