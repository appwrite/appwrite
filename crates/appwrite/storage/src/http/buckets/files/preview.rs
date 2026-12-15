//! `GET /v1/storage/buckets/:bucketId/files/:fileId/preview`:
//! `Modules/Storage/Http/Buckets/Files/Preview/Get.php`, with the response cache of the `api`
//! group's init and shutdown hooks (`app/controllers/shared/api.php`).
//!
//! A cached preview is served whatever it was rendered with: the bytes are PHP's. A miss is
//! rendered here only for a resize: `width`, `height`, a fixed `gravity` and `quality`, of a
//! JPEG, PNG, GIF or WebP image, written as JPEG, PNG, GIF or WebP. The renderer is
//! `utopia_image::Canvas`, the library PHP's `Utopia\Image\Canvas` (ext-utopia) is built from,
//! with the same pure-Rust codecs and libwebp, so its bytes are PHP's. Anything else is refused
//! to PHP ([`Unported`]): automatic gravity, borders, radius, opacity, rotation, background,
//! AVIF and HEIC, a file previewed by its type's logo, and a preview Cloud may cache publicly.

use bytes::Bytes;
use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_database::validator::authorization::Input;
use utopia_database::{Document, PermissionType};
use utopia_http::Response;
use utopia_image::{Canvas, Format, Gravity, Limits, OutputFormat, Transform};
use utopia_validators::object::{HexColor, Range, Text, Type, WhiteList};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::{Context, Limit, Part, Route};
use appwrite_core::unported::refuse;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use super::contents;
use crate::response_cache::{self, Store};
use crate::unported::Unported;
use crate::{FILES_READ, GROUPS, LABELS};

const PATH: &str = "/v1/storage/buckets/:bucketId/files/:fileId/preview";

/// `cache.params`.
const CACHE_PARAMS: &[&str] = &[
    "width",
    "height",
    "gravity",
    "quality",
    "borderWidth",
    "borderColor",
    "borderRadius",
    "opacity",
    "rotation",
    "background",
    "output",
    "project",
];

/// `storage-outputs-auto`, in preference order.
const OUTPUTS_AUTO: &[(&str, &str)] = &[("avif", "image/avif"), ("webp", "image/webp")];

/// `storage-outputs`.
const OUTPUTS: &[(&str, &str)] = &[
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("png", "image/png"),
    ("webp", "image/webp"),
    ("heic", "image/heic"),
    ("avif", "image/avif"),
    ("gif", "image/gif"),
];

/// `storage-inputs`: the types previewed from the file itself.
const INPUTS: &[&str] = &["image/jpeg", "image/png", "image/heic", "image/webp", "image/gif"];

/// `(int) System::getEnv('_APP_STORAGE_PREVIEW_LIMIT', APP_STORAGE_READ_BUFFER)`: a larger image
/// is previewed by a logo. Unset, empty or `"0"` is the default; any other value is cast as
/// PHP's `(int)` casts it.
fn preview_limit() -> i64 {
    static LIMIT: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *LIMIT.get_or_init(|| match utopia_system::env("_APP_STORAGE_PREVIEW_LIMIT") {
        Some(value) => php_std::format::Arg::Str(value.as_bytes()).to_int(),
        None => contents::READ_BUFFER,
    })
}

/// `GRAVITY_AUTO` and `Gravity::cases()`.
const GRAVITIES: &[&str] =
    &["auto", "center", "top-left", "top", "top-right", "left", "right", "bottom-left", "bottom", "bottom-right"];

/// How long a rendered preview may be cached by the client: 30 days.
const MAX_AGE: i64 = 2_592_000;

/// `APP_PROJECT_ACCESS`: a file's `transformedAt` is refreshed this often.
const PROJECT_ACCESS: i64 = 24 * 60 * 60;

/// `Limit::attempts(['ip', 'method', 'url', 'userId', 'param.fileId'], 60, seconds: 60)`.
const ABUSE: &[Limit] =
    &[Limit::attempts(&[Part::Ip, Part::Method, Part::Url, Part::UserId, Part::Param("fileId")], 60, 60)];

pub const ROUTE: Route = Route {
    method: crate::Method::GET,
    path: PATH,
    aliases: &[],
    name: "getFilePreview",
    namespace: "storage",
    sdk_method: "getFilePreview",
    scopes: FILES_READ,
    event: None,
    audit: None,
    groups: GROUPS,
    labels: appwrite_core::platform::Labels {
        usage_resource: "bucket/{request.bucketId}/file/{request.fileId}",
        abuse: ABUSE,
        // The action keeps its cache itself (see `response_cache`); `cache.negotiate` still
        // resolves `output=auto` (`Context::negotiated_params`).
        cache_negotiate: &[("output", OUTPUTS_AUTO)],
        ..LABELS
    },
    action: appwrite_core::action!(action),
};

/// The preview: a cached one when there is one, else one rendered here or refused to PHP.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut load = None;
    let served = serve(context, &mut load).await;
    // A refused request goes to PHP, whose init hook loads (and counts) the entry again.
    let refused = context.response_headers.iter().any(|(name, _)| *name == appwrite_core::unported::HEADER);
    if let Some(result) = load
        && !refused
    {
        context.state.telemetry.counter(LOADS, None, None).add(1, &[("result", result.into())]);
    }
    served
}

/// The cache entries the init hook loads, by `result` (`hit` or `miss`): PHP's counter, so one
/// query reads both.
const LOADS: &str = "storage.cache.operations.load";

/// How long a preview took to decode, transform and encode, in seconds. PHP logs it as the span
/// attribute `storage.timing.rendering_seconds`; this histogram exports as
/// `storage_timing_rendering_seconds`.
const RENDERING: &str = "storage.timing.rendering";

/// The bounds of [`RENDERING`]'s buckets, in seconds.
const RENDERING_BUCKETS: [f64; 14] = [0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0];

/// The action, noting in `load` whether the cache entry was a hit or a miss.
async fn serve(context: &mut Context, load: &mut Option<&'static str>) -> Result<Response> {
    // Cloud's billing refuses previews on a plan without them (`APILimits`).
    let privileged = context.is_privileged();
    let blocked = context.state.hooks.plan(context).is_some_and(|plan| {
        plan.get("imageTransformations").and_then(Json::as_i64) == Some(-1)
            && plan.get("imageTransformations").is_some_and(Json::is_i64)
    });
    if blocked && !privileged {
        return Err(refuse(context, Unported::Plan));
    }

    // The init hook: the cached entry, read before the action's params are validated.
    let negotiated = context.negotiated_params();
    let shadow = context.state.is_shadow();
    let key = response_cache::identifier(
        context.request.uri(),
        &response_cache::keyed(context.request.params(), &negotiated),
        CACHE_PARAMS,
        context.request.header_or_empty("x-appwrite-project"),
    );
    let store = Store::of(&context.state.config.storage_cache, &context.project.id, &key)?;
    if !shadow {
        let hit = hit(context, &store, &key, !negotiated.is_empty()).await?;
        *load = Some(if hit.is_some() { "hit" } else { "miss" });
        if let Some(response) = hit {
            return Ok(response);
        }
    }

    let bucket_id = context.required_str("bucketId", &uid())?;
    let file_id = context.required_str("fileId", &uid())?;
    let width = int(context, "width", 0, &Range::new(0, 4000))?;
    let height = int(context, "height", 0, &Range::new(0, 4000))?;
    let gravity = context.optional_str("gravity", "center", &WhiteList::new(GRAVITIES))?.unwrap_or_default();
    let quality = int(context, "quality", -1, &Range::new(-1, 100))?;
    let border_width = int(context, "borderWidth", 0, &Range::new(0, 100))?;
    context.optional_str("borderColor", "", &HexColor)?;
    let border_radius = int(context, "borderRadius", 0, &Range::new(0, 4000))?;
    let opacity = number(&context.optional(
        "opacity",
        Json::from(1),
        &Range::with_format(php_std::value::Number::Int(0), php_std::value::Number::Int(1), Type::Float),
    )?);
    let rotation = int(context, "rotation", 0, &Range::new(-360, 360))?;
    let background = context.optional_str("background", "", &HexColor)?.unwrap_or_default();
    let outputs: Vec<&str> = OUTPUTS.iter().map(|(name, _)| *name).chain(["auto"]).collect();
    let output = context.optional_str("output", "", &WhiteList::strict(&outputs))?.unwrap_or_default();
    // Read by the `resourceToken` resource; validated as declared.
    context.optional_str("token", "", &Text::new(512))?;

    // What this port renders: a resize, nothing past it.
    if gravity == "auto" {
        return Err(refuse(context, Unported::Autogravity));
    }
    if border_width > 0 || border_radius > 0 || opacity != 1.0 || rotation != 0 || !background.is_empty() {
        return Err(refuse(context, Unported::Transformation));
    }

    let db = context.db()?;
    let (bucket, file) = contents::file(context, &db, &bucket_id, &file_id, true).await?;
    let mime = file.string_or_empty("mimeType");
    if !INPUTS.contains(&mime.as_str()) || contents::int(&file, "sizeOriginal", 0) > preview_limit() {
        return Err(refuse(context, Unported::Logo));
    }
    let path = file.string_or_empty("path");
    let device = crate::device::files(&context.project.id).map_err(contents::storage_error)?;
    if !device.exists(&path).await.map_err(contents::storage_error)? {
        return Err(Error::new(ErrorType::StorageFileNotFound));
    }

    // `output=auto`, resolved as the key was.
    let negotiated_output = output == "auto";
    let mut output = output;
    if negotiated_output {
        output = negotiated.iter().find(|(param, _)| param == "output").map(|(_, v)| v.clone()).unwrap_or_default();
    }
    if output.is_empty() {
        let mut kind = extension(&path);
        // An extension that is not an output, and none at all, fall back to `jpg`.
        if !kind.is_empty() && !OUTPUTS.iter().any(|(name, _)| *name == kind) {
            kind = "jpg".to_owned();
        }
        output = if kind.is_empty() {
            OUTPUTS.iter().find(|(_, m)| *m == mime).map_or("jpg", |(name, _)| name).to_owned()
        } else {
            kind
        };
    }
    let format = match output.as_str() {
        "jpg" | "jpeg" => OutputFormat::Jpeg,
        "png" => OutputFormat::Png,
        "gif" => OutputFormat::Gif,
        "webp" => OutputFormat::Webp,
        _ => return Err(refuse(context, Unported::Codec)),
    };
    if cacheable_publicly(context, &bucket, &file, negotiated_output) {
        return Err(refuse(context, Unported::PublicCache));
    }

    let source = contents::whole(context, device, &file, &path).await?;
    if matches!(Format::detect(&source), Ok(Format::Avif | Format::Heic)) {
        return Err(refuse(context, Unported::Codec));
    }
    let transform = Transform {
        width: width as u32,
        height: height as u32,
        gravity: Gravity::from_name(&gravity).unwrap_or(Gravity::Center),
        ..Transform::default()
    };
    let quality = (quality != -1).then_some(quality as u8);
    let rendering = std::time::Instant::now();
    let rendered = utopia_async::spawn_blocking(move || -> std::result::Result<Vec<u8>, utopia_image::Error> {
        let canvas = Canvas::decode(&source, limits())?;
        canvas.apply(transform)?.encode(format, quality)
    })
    .await
    .map_err(|error| Error::internal(error.to_string()))?;
    let data = match rendered {
        Ok(data) => {
            let histogram = context.state.telemetry.histogram(RENDERING, Some("s"), None, Some(&RENDERING_BUCKETS));
            histogram.record(rendering.elapsed().as_secs_f64(), &[]);
            Bytes::from(data)
        }
        // PHP names the source's declared size in its message: left to PHP.
        Err(utopia_image::Error::LimitExceeded) => return Err(refuse(context, Unported::Resolution)),
        Err(error) => return Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, error.to_string())),
    };
    let content_type = OUTPUTS.iter().find(|(name, _)| *name == output).map_or("image/jpeg", |(_, mime)| mime);

    // A console user's view does not count as a transformation.
    if !privileged && !shadow {
        transformed(context, &db, &file).await?;
    }

    let mut response = Response::new();
    if !shadow {
        // The init hook's miss.
        response
            .add_header("Cache-Control", "no-cache, no-store, must-revalidate")
            .add_header("Pragma", "no-cache")
            .add_header("Expires", "0")
            .add_header("X-Appwrite-Cache", "miss");
    }
    if negotiated_output {
        response.add_header("Vary", "Accept");
    }
    response.add_header("Cache-Control", format!("private, max-age={MAX_AGE}"));
    response.set_content_type(content_type, "");
    response.stage(data.clone());

    // The shutdown's write, once the response is on its way.
    if !shadow && context.project_maintenance().await {
        let resource = format!("file/{file_id}");
        let resource_type = format!("bucket/{bucket_id}");
        let db = db.clone();
        utopia_async::spawn(async move {
            let write = response_cache::write(&db, &store, &key, &resource, &resource_type, content_type, &data);
            db.authorization().skip(write).await;
        });
    }
    Ok(response)
}

/// The init hook's hit: the cached bytes when the entry and its record exist and the caller
/// may still read the file. A record made before the file was (a deleted file's, with the
/// same ID) is purged, and missed.
async fn hit(context: &mut Context, store: &Store, key: &str, negotiated: bool) -> Result<Option<Response>> {
    let db = context.db()?;
    let authorization = db.authorization();
    let log = authorization.skip(db.get_document("cache", key, Vec::new(), false)).await?;
    if log.is_empty() {
        return Ok(None);
    }
    let Some(data) = store.load(key).await else { return Ok(None) };

    let privileged = context.is_privileged();
    let key_user = context.is_key();
    let resource_type = log.string_or_empty("resourceType");
    let mut parts = resource_type.split('/');
    if parts.next() == Some("bucket") {
        let bucket_id = parts.next().unwrap_or("");
        let bucket = authorization.skip(db.get_document("buckets", bucket_id, Vec::new(), false)).await?;
        let bucket_sequence = sequence_text(&bucket);
        let token = context.resource_token.clone();
        let is_token = token.as_ref().is_some_and(|t| t.bucket_internal_id == bucket_sequence);
        if bucket.is_empty() || (bucket.boolean("enabled") != Some(true) && !key_user && !privileged) {
            return Err(Error::new(ErrorType::StorageBucketNotFound));
        }
        if bucket.boolean("transformations") == Some(false) && !key_user && !privileged {
            return Err(Error::new(ErrorType::StorageBucketTransformationsDisabled));
        }
        let file_security = bucket.boolean("fileSecurity").unwrap_or(false);
        let read = bucket.permissions_by_type(PermissionType::Read).unwrap_or_default();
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
        if token.as_ref().is_some_and(|t| t.file_internal_id != sequence_text(&file)) {
            return Err(Error::new(ErrorType::UserUnauthorized));
        }
        if file.is_empty() {
            return Err(Error::new(ErrorType::StorageFileNotFound));
        }
        if log.created_at().unwrap_or("") < file.created_at().unwrap_or("") {
            if context.project_maintenance().await {
                authorization.skip(db.delete_document("cache", log.id())).await?;
                store.purge(key).await?;
            }
            return Ok(None);
        }
        if cacheable_publicly(context, &bucket, &file, negotiated) {
            return Err(refuse(context, Unported::PublicCache));
        }
        if !privileged {
            transformed(context, &db, &file).await?;
        }
    }

    let now = Timestamp::now();
    if log.datetime("accessedAt").is_none_or(|at| at < now.add_seconds(-response_cache::UPDATE))
        && context.project_maintenance().await
    {
        let mut updates = Document::default();
        updates.put("accessedAt", now.into());
        authorization.skip(db.update_document("cache", log.id(), updates)).await?;
        // Refreshes the entry's time, which the TTL reads.
        store.save(key, &data).await;
    }

    let mime = log.string_or_empty("mimeType");
    let mut response = Response::with_body(http::StatusCode::OK, &mime, data);
    response.add("cache-control", &format!("private, max-age={}", response_cache::TTL));
    response.add("x-appwrite-cache", "hit");
    if negotiated {
        response.add("vary", "Accept");
    }
    Ok(Some(response))
}

/// Refreshes the file's `transformedAt` when it is older than [`PROJECT_ACCESS`].
async fn transformed(context: &mut Context, db: &utopia_database::Database, file: &Document) -> Result<()> {
    let now = Timestamp::now();
    if file.datetime("transformedAt").is_none_or(|at| at < now.add_seconds(-PROJECT_ACCESS))
        && context.project_maintenance().await
    {
        let mut updates = Document::default();
        updates.put("transformedAt", now.into());
        let collection = format!("bucket_{}", file.string_or_empty("bucketInternalId"));
        db.authorization().skip(db.update_document(&collection, file.id(), updates)).await?;
    }
    Ok(())
}

/// Whether Cloud's `cacheControlForStorage` may answer `public, max-age=...`: on Cloud, for a
/// preview not negotiated and without a token that anyone may read (the bucket, or the file
/// under file security). CE's is always private.
fn cacheable_publicly(context: &Context, bucket: &Document, file: &Document, negotiated: bool) -> bool {
    if context.state.config.edition != "cloud" || negotiated || context.resource_token.is_some() {
        return false;
    }
    let readers = if bucket.boolean("fileSecurity").unwrap_or(false) { file } else { bucket };
    readers.permissions_by_type(PermissionType::Read).unwrap_or_default().iter().any(|role| role == "any")
}

/// An integer param, as PHP's `int` argument receives it.
fn int(context: &Context, key: &str, default: i64, range: &dyn utopia_validators::object::Validator) -> Result<i64> {
    let value = context.optional(key, Json::from(default), range)?;
    Ok(Range::value(&value).unwrap_or_else(|| number(&value) as i64))
}

/// `(float) $value` of a validated number or numeric string.
fn number(value: &Json) -> f64 {
    match value {
        Json::Number(number) => number.as_f64().unwrap_or_default(),
        Json::String(text) => php_std::format::str_to_float(text.as_bytes()),
        _ => 0.0,
    }
}

/// `strtolower(pathinfo($path, PATHINFO_EXTENSION))`.
fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or("");
    name.rsplit_once('.').map(|(_, extension)| extension.to_lowercase()).unwrap_or_default()
}

/// `storage-image-limits`: `_APP_IMAGES_LIMIT_WIDTH`, `_HEIGHT` and `_MEMORY`, each its
/// default when unset or not positive.
fn limits() -> Limits {
    let limit = |name: &str, default: u64| {
        utopia_system::env(name)
            .map(|value| php_std::format::str_to_float(value.trim().as_bytes()) as i64)
            .filter(|value| *value > 0)
            .map_or(default, |value| value as u64)
    };
    Limits {
        width: limit("_APP_IMAGES_LIMIT_WIDTH", 50_000),
        height: limit("_APP_IMAGES_LIMIT_HEIGHT", 50_000),
        memory: limit("_APP_IMAGES_LIMIT_MEMORY", 576 * 1024 * 1024),
    }
}
