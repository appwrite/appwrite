//! `GET /v1/storage/buckets/:bucketId/files/:fileId/preview`:
//! `Modules/Storage/Http/Buckets/Files/Preview/Get.php`, with the response cache of the `api`
//! group's init and shutdown hooks (`app/controllers/shared/api.php`).
//!
//! A cached preview is served whatever it was rendered with: the bytes are PHP's. A miss is
//! rendered through `utopia_image::Canvas` (the library PHP's ext-utopia `Canvas` is built from),
//! supporting resizes, automatic gravity (`_APP_AUTOGRAVITY_HOST`), borders, radius, opacity,
//! rotation, background, file-type logos, and JPEG, PNG, GIF, WebP and AVIF output. Only AVIF/HEIC
//! inputs, HEIC output (`libheif` is not linked), resolution-limit errors and plan blocks stay
//! refused to PHP ([`Unported`]).

use std::sync::OnceLock;
use std::time::Duration;

use bytes::Bytes;
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use utopia_database::datetime::Timestamp;
use utopia_database::validator::authorization::Input;
use utopia_database::{Document, PermissionType};
use utopia_http::Response;
use utopia_image::{Canvas, FocalPoint, Format, Gravity, Limits, OutputFormat, Transform};
use utopia_validators::object::{HexColor, Range, Text, Type, WhiteList};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::params;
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

/// `app/config/storage/logos.json`: fallback logos for non-image files and oversized images.
const LOGOS: &[(&str, &str)] = &[
    ("default", "storage/logos/none.png"),
    ("default_image", "storage/logos/image.png"),
    ("video/mp4", "storage/logos/video.png"),
    ("video/x-flv", "storage/logos/video.png"),
    ("video/webm", "storage/logos/video.png"),
    ("application/x-mpegURL", "storage/logos/video.png"),
    ("video/MP2T", "storage/logos/video.png"),
    ("video/3gpp", "storage/logos/video.png"),
    ("video/quicktime", "storage/logos/video.png"),
    ("video/x-msvideo", "storage/logos/video.png"),
    ("video/x-ms-wmv", "storage/logos/video.png"),
];

/// `Autogravity\Detector::CACHE_TTL`: 180 days.
const AUTO_GRAVITY_CACHE_TTL: i64 = 15_552_000;

/// `(int) System::getEnv('_APP_STORAGE_PREVIEW_LIMIT', APP_STORAGE_READ_BUFFER)`: a larger image
/// is previewed by a logo. Unset, empty or `"0"` is the default; any other value is cast as
/// PHP's `(int)` casts it.
fn preview_limit() -> i64 {
    static LIMIT: OnceLock<i64> = OnceLock::new();
    *LIMIT.get_or_init(|| match utopia_system::env("_APP_STORAGE_PREVIEW_LIMIT") {
        Some(value) => php_std::format::Arg::Str(value.as_bytes()).to_int(),
        None => contents::READ_BUFFER,
    })
}

/// Shared HTTP client for `_APP_AUTOGRAVITY_HOST` (`app/init/resources.php`: 30s timeout).
fn autogravity_client() -> &'static utopia_client::Client {
    static CLIENT: OnceLock<utopia_client::Client> = OnceLock::new();
    CLIENT.get_or_init(|| utopia_client::Client::new().with_timeout(Duration::from_secs(30)))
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

appwrite_core::params! { spec Params {
    appwrite_core::param!("bucketId", params::Uid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    appwrite_core::param!("fileId", params::Uid, "File ID"),
    appwrite_core::param!("width", crate::contract::Field::Range(0, 4000, 0), "Resize preview image width, Pass an integer between 0 to 4000."),
    appwrite_core::param!("height", crate::contract::Field::Range(0, 4000, 0), "Resize preview image height, Pass an integer between 0 to 4000."),
    appwrite_core::param!("gravity", crate::contract::Field::Gravity, "Image crop gravity. Can be one of auto,center,top-left,top,top-right,left,right,bottom-left,bottom,bottom-right"),
    appwrite_core::param!("quality", crate::contract::Field::Range(-1, 100, -1), "Preview image quality. Pass an integer between 0 to 100. Defaults to keep existing image quality."),
    appwrite_core::param!("borderWidth", crate::contract::Field::Range(0, 100, 0), "Preview image border in pixels. Pass an integer between 0 to 100. Defaults to 0."),
    appwrite_core::param!("borderColor", crate::contract::Field::HexColor, "Preview image border color. Use a valid HEX color, no # is needed for prefix."),
    appwrite_core::param!("borderRadius", crate::contract::Field::Range(0, 4000, 0), "Preview image border radius in pixels. Pass an integer between 0 to 4000."),
    appwrite_core::param!("opacity", crate::contract::Field::Opacity, "Preview image opacity. Only works with images having an alpha channel (like png). Pass a number between 0 to 1."),
    appwrite_core::param!("rotation", crate::contract::Field::Range(-360, 360, 0), "Preview image rotation in degrees. Pass an integer between -360 and 360."),
    appwrite_core::param!("background", crate::contract::Field::HexColor, "Preview image background color. Only works with transparent images (png). Use a valid HEX color, no # is needed for prefix."),
    appwrite_core::param!("output", crate::contract::Field::Output, "Output format type (jpeg, jpg, png, gif, webp, heic and avif). Pass auto to serve avif or webp when the client's Accept header supports it, falling back to the original format."),
    appwrite_core::param!("token", params::Text(512, ""), "File token for accessing this file."),
} }

const SDK: params::Contract = params::Contract {
    method_type: Some("location"),
    content_type: Some("image/*"),
    options: crate::contract::LOCATION,
    ..crate::contract::files(
        "Get file preview",
        "Get a file preview image. Currently, this method supports preview for image files (jpg, png, and gif), other supported formats, like pdf, docs, slides, and spreadsheets, will return the file icon image. You can also pass query string arguments for cutting and resizing your preview image. Set `output` to `auto` to receive avif or webp when the client's `Accept` header supports it, falling back to the original image format. Preview is supported only for image files smaller than 10MB.\n",
        Params::FIELDS,
        &[(200, "none")],
    )
};

pub const ROUTE: Route = appwrite_core::route!(
    crate::Method::GET, PATH,
    namespace: "storage",
    name: "getFilePreview",
    sdk: "getFilePreview",
    scopes: FILES_READ,
    groups: GROUPS,
    labels: appwrite_core::platform::Labels {
        usage_resource: "bucket/{request.bucketId}/file/{request.fileId}",
        abuse: ABUSE,
        // The action keeps its cache itself (see `response_cache`); `cache.negotiate` still
        // resolves `output=auto` (`Context::negotiated_params`).
        contract: Some(&SDK),
        cache_negotiate: &[("output", OUTPUTS_AUTO)],
        ..LABELS
    },
    action: action,
);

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
    let border_color = context.optional_str("borderColor", "", &HexColor)?.unwrap_or_default();
    let border_radius = int(context, "borderRadius", 0, &Range::new(0, 4000))?;
    let opacity = number(&context.optional(
        "opacity",
        Json::from(1),
        &Range::with_format(php_std::value::Number::Int(0), php_std::value::Number::Int(1), Type::Float),
    )?);
    let rotation = int(context, "rotation", 0, &Range::new(-360, 360))?;
    let mut background = context.optional_str("background", "", &HexColor)?.unwrap_or_default();
    let outputs: Vec<&str> = OUTPUTS.iter().map(|(name, _)| *name).chain(["auto"]).collect();
    let output = context.optional_str("output", "", &WhiteList::strict(&outputs))?.unwrap_or_default();
    // Read by the `resourceToken` resource; validated as declared.
    context.optional_str("token", "", &Text::new(512))?;

    let db = context.db()?;
    let (bucket, file) = contents::file(context, &db, &bucket_id, &file_id, true).await?;
    let mime = file.string_or_empty("mimeType");
    let use_logo = !INPUTS.contains(&mime.as_str()) || contents::int(&file, "sizeOriginal", 0) > preview_limit();
    let file_path = file.string_or_empty("path");
    let logo_relative = use_logo.then(|| logo_for(&mime));
    if use_logo && background.is_empty() {
        background = "eceff1".to_owned();
    }

    // `output=auto`, resolved as the key was.
    let negotiated_output = output == "auto";
    let mut output = output;
    if negotiated_output {
        output = negotiated.iter().find(|(param, _)| param == "output").map(|(_, v)| v.clone()).unwrap_or_default();
    }
    if output.is_empty() {
        let mut kind = extension(logo_relative.unwrap_or(&file_path));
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
        "avif" => OutputFormat::Avif,
        _ => return Err(refuse(context, Unported::Codec)),
    };

    let source = if let Some(relative) = logo_relative {
        let logo_path = context.state.config.asset(&format!("app/config/{relative}"));
        let bytes = utopia_async::fs::read(&logo_path).await.map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Error::new(ErrorType::StorageFileNotFound)
            } else {
                Error::internal(error.to_string())
            }
        })?;
        Bytes::from(bytes)
    } else {
        let device = crate::device::files(&context.project.id).map_err(contents::storage_error)?;
        if !device.exists(&file_path).await.map_err(contents::storage_error)? {
            return Err(Error::new(ErrorType::StorageFileNotFound));
        }
        contents::whole(context, device, &file, &file_path).await?
    };

    if matches!(Format::detect(&source), Ok(Format::Avif | Format::Heic)) {
        return Err(refuse(context, Unported::Codec));
    }

    let canvas = match Canvas::decode(&source, limits()) {
        Ok(canvas) => canvas,
        Err(utopia_image::Error::LimitExceeded) => return Err(resolution_exceeded(&source)),
        Err(error) => return Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, error.to_string())),
    };

    let focus = if gravity == "auto" {
        if context.state.config.autogravity_host.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                "Autogravity needs to be configured with _APP_AUTOGRAVITY_HOST to use automatic gravity",
            ));
        }
        if width > 0
            && height > 0
            && canvas.height() > 0
            && ((width as f64) / (height as f64) - (canvas.width() as f64) / (canvas.height() as f64)).abs() > 0.000_001
        {
            let (x, y) = detect_gravity(context, &source).await?;
            let (fx, fy) = unrotate(x, y, canvas.orientation());
            Some(
                FocalPoint::new(fx, fy)
                    .map_err(|error| Error::with_message(ErrorType::GeneralServerError, error.to_string()))?,
            )
        } else {
            None
        }
    } else {
        None
    };
    let effective_gravity = if gravity == "auto" { "center" } else { gravity.as_str() };

    let transform = Transform {
        width: width as u32,
        height: height as u32,
        gravity: Gravity::from_name(effective_gravity).unwrap_or(Gravity::Center),
        focus,
        opacity,
        background: (!background.is_empty()).then(|| format!("#{background}")),
        border: (border_width > 0).then(|| (border_width as u32, format!("#{border_color}"))),
        radius: border_radius as u32,
        rotation: rotation.rem_euclid(360),
    };
    let quality = (quality != -1).then_some(quality as u8);
    let rendering = std::time::Instant::now();
    let rendered = utopia_async::spawn_blocking(move || -> std::result::Result<Vec<u8>, utopia_image::Error> {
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
        Err(utopia_image::Error::LimitExceeded) => return Err(resolution_exceeded(&source)),
        Err(error) => return Err(Error::with_message(ErrorType::StorageFileTypeUnsupported, error.to_string())),
    };
    let content_type = OUTPUTS.iter().find(|(name, _)| *name == output).map_or("image/jpeg", |(_, mime)| mime);

    // A console user's view does not count as a transformation.
    if !privileged && !shadow {
        transformed(&db, &file).await?;
    }

    let cache_control = context.state.hooks.storage_cache_control(context, &bucket, &file, MAX_AGE, negotiated_output);
    let mut response = Response::new();
    if !shadow {
        // The init hook's miss.
        response.add_header("Pragma", "no-cache").add_header("Expires", "0").add_header("X-Appwrite-Cache", "miss");
    }
    if negotiated_output {
        response.add_header("Vary", "Accept");
    }
    response.set("cache-control", &cache_control);
    response.set_content_type(content_type, "");
    response.stage(data.clone());

    // The shutdown's write, once the response is on its way.
    if !shadow {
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
    let mut cache_control = format!("private, max-age={}", response_cache::TTL);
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
            authorization.skip(db.delete_document("cache", log.id())).await?;
            store.purge(key).await?;
            return Ok(None);
        }
        cache_control =
            context.state.hooks.storage_cache_control(context, &bucket, &file, response_cache::TTL, negotiated);
        if !privileged {
            transformed(&db, &file).await?;
        }
    }

    let now = Timestamp::now();
    if log.datetime("accessedAt").is_none_or(|at| at < now.add_seconds(-response_cache::UPDATE)) {
        let mut updates = Document::default();
        updates.put("accessedAt", now.into());
        authorization.skip(db.update_document("cache", log.id(), updates)).await?;
        // Refreshes the entry's time, which the TTL reads.
        store.save(key, &data).await;
    }

    let mime = log.string_or_empty("mimeType");
    let mut response = Response::with_body(http::StatusCode::OK, &mime, data);
    response.add("cache-control", &cache_control);
    response.add("x-appwrite-cache", "hit");
    if negotiated {
        response.add("vary", "Accept");
    }
    Ok(Some(response))
}

/// Refreshes the file's `transformedAt` when it is older than [`PROJECT_ACCESS`].
async fn transformed(db: &utopia_database::Database, file: &Document) -> Result<()> {
    let now = Timestamp::now();
    if file.datetime("transformedAt").is_none_or(|at| at < now.add_seconds(-PROJECT_ACCESS)) {
        let mut updates = Document::default();
        updates.put("transformedAt", now.into());
        let collection = format!("bucket_{}", file.string_or_empty("bucketInternalId"));
        db.authorization().skip(db.update_document(&collection, file.id(), updates)).await?;
    }
    Ok(())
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
fn resolution_exceeded(source: &[u8]) -> Error {
    let (width, height) = Canvas::dimensions(source).unwrap_or((0, 0));
    Error::with_message(
        ErrorType::StorageImageResolutionExceeded,
        format!("Image resolution {width}x{height} exceeds the maximum allowed for processing"),
    )
}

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

/// Relative asset path under `app/config/` for a non-image file or an oversized image
/// (`Get.php:198-204`).
fn logo_for(mime: &str) -> &'static str {
    if !INPUTS.contains(&mime) {
        LOGOS.iter().find(|(key, _)| *key == mime).map_or("storage/logos/none.png", |(_, path)| path)
    } else {
        "storage/logos/image.png"
    }
}

/// Calls `_APP_AUTOGRAVITY_HOST/analyze` with the raw image bytes, caching the detected focal
/// point under `autogravity-<sha256>` for [`AUTO_GRAVITY_CACHE_TTL`] seconds
/// (`Appwrite\Autogravity\Detector::get` and `Client::analyze`).
async fn detect_gravity(context: &Context, source: &[u8]) -> Result<(f64, f64)> {
    let key = format!("autogravity-{}", hex::encode(Sha256::digest(source)));
    if let Ok(Some(cached)) = context.state.cache.load(&key, AUTO_GRAVITY_CACHE_TTL, "").await
        && let Json::Object(map) = cached.to_json()
        && let (Some(x), Some(y)) = (map.get("x").and_then(numeric), map.get("y").and_then(numeric))
        && (0.0..=1.0).contains(&x)
        && (0.0..=1.0).contains(&y)
    {
        return Ok((x, y));
    }

    let url = format!("{}/analyze", context.state.config.autogravity_host.trim_end_matches('/'));
    let response = autogravity_client()
        .post(&url)
        .header("content-type", "application/octet-stream")
        .body(source.to_vec())
        .send()
        .await
        .map_err(|error| Error::with_message(ErrorType::GeneralServerError, error.to_string()))?;
    let status = response.status().as_u16();
    let body = response.into_body();
    let parsed: Option<Json> = serde_json::from_slice(&body).ok();
    if status >= 400 {
        let message = parsed
            .as_ref()
            .and_then(|v| v.get("error"))
            .and_then(Json::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Autogravity failed with status {status}"));
        return Err(Error::with_message(ErrorType::GeneralServerError, message));
    }
    let gravity = parsed.as_ref().and_then(|v| v.get("gravity"));
    let x = gravity.and_then(|g| g.get("x")).and_then(numeric);
    let y = gravity.and_then(|g| g.get("y")).and_then(numeric);
    let (Some(x), Some(y)) = (x, y) else {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Autogravity returned an invalid gravity"));
    };
    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Autogravity returned an invalid gravity"));
    }

    let entry = php_std::Value::from_json(&serde_json::json!({ "x": x, "y": y }));
    let _ = context.state.cache.save(&key, &entry, "", 0).await;
    Ok((x, y))
}

/// Reverses EXIF orientation rotation on a detected focal point (`Appwrite\Autogravity\Gravity::unrotate`).
fn unrotate(x: f64, y: f64, orientation: u32) -> (f64, f64) {
    match orientation {
        3 => (1.0 - x, 1.0 - y),
        6 => (y, 1.0 - x),
        8 => (1.0 - y, x),
        _ => (x, y),
    }
}

/// Numeric value from a JSON number or numeric string (matching PHP `is_numeric`).
fn numeric(value: &Json) -> Option<f64> {
    let number = match value {
        Json::Number(number) => number.as_f64()?,
        Json::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logos_match_php_config() {
        let raw = include_str!("../../../../../../../app/config/storage/logos.json");
        let php: serde_json::Map<String, Json> = serde_json::from_str(raw).unwrap();
        assert_eq!(LOGOS.len(), php.len());
        for (key, path) in LOGOS {
            assert_eq!(php.get(*key).and_then(Json::as_str), Some(*path), "mismatch for logo key `{key}`");
        }
    }

    #[test]
    fn unrotate_matches_php_exif_orientations() {
        assert_eq!(unrotate(0.25, 0.75, 1), (0.25, 0.75));
        assert_eq!(unrotate(0.25, 0.75, 3), (0.75, 0.25));
        assert_eq!(unrotate(0.25, 0.75, 6), (0.75, 0.75));
        assert_eq!(unrotate(0.25, 0.75, 8), (0.25, 0.25));
    }
}
