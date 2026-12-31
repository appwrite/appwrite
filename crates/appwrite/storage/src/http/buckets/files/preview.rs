//! `GET /v1/storage/buckets/:bucketId/files/:fileId/preview`:
//! `Modules/Storage/Http/Buckets/Files/Preview/Get.php`, with the response cache of the `api`
//! group's init and shutdown hooks (`app/controllers/shared/api.php`).
//!
//! A cached preview is served directly. A miss is rendered through `utopia_image::Canvas` (the
//! library PHP's ext-utopia `Canvas` is built from), supporting resizes, automatic gravity
//! (`_APP_AUTOGRAVITY_HOST`), borders, radius, opacity, rotation, background, file-type logos,
//! AVIF/HEIC decoding via `libheif`, and JPEG, PNG, GIF, WebP, AVIF and HEIC output.

use std::sync::{Arc, LazyLock, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use utopia_async::sync::Semaphore;
use utopia_database::datetime::Timestamp;
use utopia_database::validator::authorization::Input;
use utopia_database::{Document, PermissionType};
use utopia_http::Response;
use utopia_image::{Canvas, FocalPoint, Gravity, Limits, OutputFormat, Transform};
use utopia_validators::object::{HexColor, Range, Text, Type, WhiteList};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::params;
use appwrite_core::platform::{Context, Limit, Part, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use super::contents;
use crate::admission::Admission;
use crate::response_cache::{self, Store};
use crate::schema::{self, bucket as bucket_attr, cache as cache_attr, file as file_attr};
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

/// `storage-outputs`.
pub const OUTPUTS: &[(&str, OutputFormat)] = &[
    ("jpg", OutputFormat::Jpeg),
    ("jpeg", OutputFormat::Jpeg),
    ("png", OutputFormat::Png),
    ("webp", OutputFormat::Webp),
    ("heic", OutputFormat::Heic),
    ("avif", OutputFormat::Avif),
    ("gif", OutputFormat::Gif),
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

/// Admits the previews that render at once by the memory they need: the container's, or the
/// machine's without a limit.
static MEMORY: LazyLock<Admission> = LazyLock::new(|| {
    let memory = utopia_system::memory_use();
    tracing::info!(limit = ?memory.map(|memory| memory.limit), "preview rendering memory");
    Admission::new(utopia_system::memory_use)
});

/// A separate budget for stored bytes, decoded source bytes, and the header's copy.
const SOURCE_UNIT: usize = 1024;
static SOURCES: LazyLock<(Arc<Semaphore>, u32)> = LazyLock::new(|| {
    let bytes = utopia_system::memory_use().map_or(256 << 20, |memory| memory.limit / 8);
    let units = (bytes / SOURCE_UNIT as u64).clamp(1, u64::from(u32::MAX));
    let units = units.min(Semaphore::MAX_PERMITS as u64) as u32;
    (Arc::new(Semaphore::new(units as usize)), units)
});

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
        cache_negotiate: &[("output", response_cache::NEGOTIATED)],
        ..LABELS
    },
    action: action,
);

/// The preview: a cached one when there is one, else rendered here.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut load = None;
    let served = serve(context, &mut load).await;
    if let Some(result) = load {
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

/// How long a preview waited for memory before it rendered, in seconds: exports as
/// `storage_timing_rendering_wait_seconds`, with [`RENDERING`]'s buckets.
const WAITING: &str = "storage.timing.rendering.wait";

/// The bounds of [`RENDERING`]'s buckets, in seconds.
const RENDERING_BUCKETS: [f64; 14] = [0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0];

struct PreviewRequest {
    bucket_id: String,
    file_id: String,
    width: i64,
    height: i64,
    gravity: String,
    quality: Option<u8>,
    border_width: i64,
    border_color: String,
    border_radius: i64,
    opacity: f64,
    rotation: i64,
    background: String,
    output: String,
}

impl PreviewRequest {
    /// Parses and validates all preview query parameters in declaration order.
    fn parse(context: &Context) -> Result<Self> {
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
        let background = context.optional_str("background", "", &HexColor)?.unwrap_or_default();
        let outputs: Vec<&str> = OUTPUTS.iter().map(|(name, _)| *name).chain(["auto"]).collect();
        let output = context.optional_str("output", "", &WhiteList::strict(&outputs))?.unwrap_or_default();
        // Read by the `resourceToken` resource; validated as declared.
        context.optional_str("token", "", &Text::new(512))?;

        Ok(Self {
            bucket_id,
            file_id,
            width,
            height,
            gravity,
            quality: (quality != -1).then_some(quality as u8),
            border_width,
            border_color,
            border_radius,
            opacity,
            rotation,
            background,
            output,
        })
    }

    fn transform(&self, focus: Option<FocalPoint>) -> Transform {
        let effective_gravity = if self.gravity == "auto" { "center" } else { self.gravity.as_str() };
        Transform {
            width: self.width as u32,
            height: self.height as u32,
            gravity: Gravity::from_name(effective_gravity).unwrap_or(Gravity::Center),
            focus,
            opacity: self.opacity,
            background: (!self.background.is_empty()).then(|| format!("#{}", self.background)),
            border: (self.border_width > 0).then(|| (self.border_width as u32, format!("#{}", self.border_color))),
            radius: self.border_radius as u32,
            rotation: self.rotation.rem_euclid(360),
        }
    }
}

#[derive(Clone, Copy)]
struct OutputSpec {
    format: OutputFormat,
    mime: &'static str,
    negotiated: bool,
}

fn resolve_output(
    requested: &str,
    negotiated: &[(String, String)],
    source_path: &str,
    source_mime: &str,
) -> Result<OutputSpec> {
    let is_negotiated = requested == "auto";
    let mut name = if is_negotiated {
        negotiated.iter().find(|(param, _)| param == "output").map(|(_, v)| v.clone()).unwrap_or_default()
    } else {
        requested.to_owned()
    };

    if name.is_empty() {
        let mut ext = extension(source_path);
        // An extension that is not an output, and none at all, fall back to `jpg`.
        if !ext.is_empty() && !OUTPUTS.iter().any(|(candidate, _)| *candidate == ext) {
            ext = "jpg".to_owned();
        }
        name = if ext.is_empty() {
            OUTPUTS.iter().find(|(_, format)| format.mime_type() == source_mime).map_or("jpg", |(n, _)| *n).to_owned()
        } else {
            ext
        };
    }

    let (_, format) = OUTPUTS
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .copied()
        .ok_or_else(|| Error::new(ErrorType::StorageFileTypeUnsupported))?;

    Ok(OutputSpec { format, mime: format.mime_type(), negotiated: is_negotiated })
}

/// The action, noting in `load` whether the cache entry was a hit or a miss.
async fn serve(context: &mut Context, load: &mut Option<&'static str>) -> Result<Response> {
    // The init hook: the cached entry, read before the action's params are validated.
    let privileged = context.is_privileged();
    let negotiated = context.negotiated_params();
    let shadow = context.state.is_shadow();
    let key = response_cache::identifier(
        context.request.uri(),
        &response_cache::keyed(context.request.params(), &negotiated),
        Some(CACHE_PARAMS),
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

    let mut req = PreviewRequest::parse(context)?;
    let db = context.db()?;
    let (bucket, file) = contents::file(context, &db, &req.bucket_id, &req.file_id, true).await?;

    let mime = file.string_or_empty(file_attr::MIME_TYPE);
    let use_logo =
        !INPUTS.contains(&mime.as_str()) || contents::int(&file, file_attr::SIZE_ORIGINAL, 0) > preview_limit();
    let file_path = file.string_or_empty(file_attr::PATH);
    let logo_relative = use_logo.then(|| logo_for(&mime));
    if use_logo && req.background.is_empty() {
        req.background = "eceff1".to_owned();
    }

    let output = resolve_output(&req.output, &negotiated, logo_relative.unwrap_or(&file_path), &mime)?;
    let auto_gravity = req.gravity == "auto";
    let input = reserve_source(context, &file, logo_relative, auto_gravity, false).await?;
    let (source, input) = match load_source(context, &file, &file_path, logo_relative, &input).await {
        Ok(source) => (source, input),
        Err(error) if input.retry_at_limit && error.kind == ErrorType::StorageInvalidFileSize => {
            // Release both the first attempt's buffers and its permit before waiting to retry.
            drop(input);
            let input = reserve_source(context, &file, logo_relative, auto_gravity, true).await?;
            (load_source(context, &file, &file_path, logo_relative, &input).await?, input)
        }
        Err(error) => return Err(error),
    };
    let data = render_preview(context, &req, source, output.format, input.permit).await?;

    // A console user's view does not count as a transformation.
    if !privileged && !shadow {
        transformed(&db, &file).await?;
    }

    let cache_control = context.state.hooks.storage_cache_control(context, &bucket, &file, MAX_AGE, output.negotiated);
    let mut response = Response::new();
    if !shadow {
        // The init hook's miss.
        response.add_header("Pragma", "no-cache").add_header("Expires", "0").add_header("X-Appwrite-Cache", "miss");
    }
    if output.negotiated {
        response.add_header("Vary", "Accept");
    }
    response.set("cache-control", &cache_control);
    response.set_content_type(output.mime, "");
    response.stage(data.clone());

    // The shutdown's write, once the response is on its way.
    if !shadow {
        let resource = format!("file/{}", req.file_id);
        let resource_type = format!("bucket/{}", req.bucket_id);
        let db = db.clone();
        utopia_async::spawn(async move {
            let write = response_cache::write(&db, &store, &key, &resource, &resource_type, output.mime, &data);
            db.authorization().skip(write).await;
        });
    }
    Ok(response)
}

async fn reserve_source(
    context: &Context,
    file: &Document,
    logo: Option<&str>,
    auto_gravity: bool,
    at_limit: bool,
) -> Result<contents::PreviewRead> {
    let (hint, decoded_limit, stored_limit, encrypted, compressed) = if let Some(logo) = logo {
        let path = context.state.config.asset(&format!("app/config/{logo}"));
        let metadata = utopia_async::fs::metadata(&path).await.map_err(source_error)?;
        let size = usize::try_from(metadata.len()).map_err(|_| Error::new(ErrorType::StorageInvalidFileSize))?;
        (size, size, size, false, false)
    } else {
        const MARGIN: usize = 1 << 20;
        let positive = |size| usize::try_from(size).ok().filter(|size| *size > 0);
        let limit = usize::try_from(preview_limit()).unwrap_or_default();
        let encrypted = !file.string_or_empty(file_attr::OPENSSL_CIPHER).is_empty();
        let compressed = matches!(file.string_or_empty(file_attr::ALGORITHM).as_str(), "gzip" | "zstd");
        // Compression and encryption can add framing bytes to an input at the preview limit.
        let stored_limit =
            if encrypted || compressed { limit.saturating_add(MARGIN.max(limit.div_ceil(128))) } else { limit };
        // Upload finalization and older rows can record different lengths. Start with a
        // reservation covering both, then retry with the full bounds if the hint is too small.
        let original = contents::int(file, file_attr::SIZE_ORIGINAL, 0);
        let actual = contents::int(file, file_attr::SIZE_ACTUAL, 0);
        let hint =
            positive(original.max(actual)).map_or(stored_limit, |size| size.saturating_add(MARGIN).min(stored_limit));
        (hint, limit, stored_limit, encrypted, compressed)
    };
    let hint = if at_limit { stored_limit } else { hint };
    let copies = hint.saturating_mul(if auto_gravity { 3 } else { 2 });
    let decoded = if compressed { hint.saturating_mul(if encrypted { 4 } else { 3 }) } else { copies };
    let (semaphore, capacity) = &*SOURCES;
    // Like a large canvas at the render gate, a large source can use the lane alone.
    let permits = copies.max(decoded).div_ceil(SOURCE_UNIT).clamp(1, *capacity as usize);
    let permit = semaphore
        .clone()
        .acquire_many_owned(permits as u32)
        .await
        .map_err(|error| Error::internal(error.to_string()))?;
    Ok(contents::PreviewRead {
        stored_limit: hint,
        decoded_limit: decoded_limit.min(hint),
        retry_at_limit: hint < stored_limit,
        permit: Arc::new(permit),
    })
}

fn source_error(error: std::io::Error) -> Error {
    if error.kind() == std::io::ErrorKind::NotFound {
        Error::new(ErrorType::StorageFileNotFound)
    } else {
        Error::internal(error.to_string())
    }
}

async fn load_source(
    context: &Context,
    file: &Document,
    file_path: &str,
    logo_relative: Option<&'static str>,
    input: &contents::PreviewRead,
) -> Result<Bytes> {
    if let Some(relative) = logo_relative {
        let logo_path = context.state.config.asset(&format!("app/config/{relative}"));
        let bytes = utopia_async::fs::read(&logo_path).await.map_err(source_error)?;
        return input.check(Bytes::from(bytes));
    }
    let device = crate::device::files(&context.project.id)?;
    contents::whole(context, device, file, file_path, input).await
}

/// Reads the header of `source`, then decodes, transforms and encodes it, both off the async
/// runtime.
///
/// The header gives the size, format and EXIF orientation without decoding a pixel, so the focus
/// of `gravity == "auto"` is asked for before any memory is taken. The pixels are decoded in
/// `encode`, which runs once [`MEMORY`] has room for what the preview needs.
async fn render_preview(
    context: &Context,
    req: &PreviewRequest,
    source: Bytes,
    format: OutputFormat,
    source_permit: Arc<utopia_async::sync::OwnedSemaphorePermit>,
) -> Result<Bytes> {
    let quality = req.quality;
    let header = source.clone();
    let header_permit = source_permit.clone();
    let canvas = utopia_async::spawn_blocking(move || {
        let _permit = header_permit;
        Canvas::decode(&header, limits())
    })
    .await
    .map_err(|error| Error::internal(error.to_string()))?
    .map_err(|error| map_image_error(error, declared(&source)))?;
    let focus = if req.gravity == "auto" { resolve_auto_focus(context, req, &canvas, &source).await? } else { None };
    let canvas = canvas.apply(req.transform(focus)).map_err(|error| map_image_error(error, declared(&source)))?;
    // Keep the source reservation until the render reservation covers the canvas.
    let size = (canvas.width(), canvas.height());
    drop(source);

    let asked = std::time::Instant::now();
    let rendered = MEMORY
        .run(canvas.memory(format), move || {
            drop(source_permit);
            let waited = asked.elapsed();
            let rendering = std::time::Instant::now();
            (canvas.encode(format, quality), waited, rendering.elapsed())
        })
        .await?;

    let histogram = |name| context.state.telemetry.histogram(name, Some("s"), None, Some(&RENDERING_BUCKETS));
    let (rendered, waited, rendering) = rendered;
    histogram(WAITING).record(waited.as_secs_f64(), &[]);
    let data = rendered.map_err(|error| map_image_error(error, size))?;
    histogram(RENDERING).record(rendering.as_secs_f64(), &[]);
    Ok(Bytes::from(data))
}

async fn resolve_auto_focus(
    context: &Context,
    req: &PreviewRequest,
    canvas: &Canvas,
    source: &[u8],
) -> Result<Option<FocalPoint>> {
    if context.state.config.autogravity_host.is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Autogravity needs to be configured with _APP_AUTOGRAVITY_HOST to use automatic gravity",
        ));
    }
    if req.width > 0
        && req.height > 0
        && canvas.height() > 0
        && ((req.width as f64) / (req.height as f64) - (canvas.width() as f64) / (canvas.height() as f64)).abs()
            > 0.000_001
    {
        let (x, y) = detect_gravity(context, source).await?;
        let (fx, fy) = unrotate(x, y, canvas.orientation());
        let point = FocalPoint::new(fx, fy)
            .map_err(|error| Error::with_message(ErrorType::GeneralServerError, error.to_string()))?;
        return Ok(Some(point));
    }
    Ok(None)
}

fn map_image_error(error: utopia_image::Error, size: (u32, u32)) -> Error {
    match error {
        utopia_image::Error::LimitExceeded => resolution_exceeded(size),
        other => Error::with_message(ErrorType::StorageFileTypeUnsupported, other.to_string()),
    }
}

/// The size `source`'s header declares; 0 by 0 when it cannot be read.
fn declared(source: &[u8]) -> (u32, u32) {
    Canvas::dimensions(source).unwrap_or((0, 0))
}

/// The init hook's hit: the cached bytes when the entry and its record exist and the caller
/// may still read the file. A record made before the file was (a deleted file's, with the
/// same ID) is purged, and missed.
async fn hit(context: &mut Context, store: &Store, key: &str, negotiated: bool) -> Result<Option<Response>> {
    let db = context.db()?;
    let authorization = db.authorization();
    let log = authorization.skip(db.get_document(schema::CACHE, key, Vec::new(), false)).await?;
    if log.is_empty() {
        return Ok(None);
    }
    let Some(data) = store.load(key).await else { return Ok(None) };

    let privileged = context.is_privileged();
    let key_user = context.is_key();
    let mut cache_control = format!("private, max-age={}", response_cache::TTL);
    let resource_type = log.string_or_empty(cache_attr::RESOURCE_TYPE);
    let mut parts = resource_type.split('/');
    if parts.next() == Some("bucket") {
        let bucket_id = parts.next().unwrap_or("");
        let bucket = authorization.skip(db.get_document(schema::BUCKETS, bucket_id, Vec::new(), false)).await?;
        let bucket_sequence = sequence_text(&bucket);
        let token = context.resource_token.clone();
        let is_token = token.as_ref().is_some_and(|t| t.bucket_internal_id == bucket_sequence);
        if bucket.is_empty() || (bucket.boolean(bucket_attr::ENABLED) != Some(true) && !key_user && !privileged) {
            return Err(Error::new(ErrorType::StorageBucketNotFound));
        }
        if bucket.boolean(bucket_attr::TRANSFORMATIONS) == Some(false) && !key_user && !privileged {
            return Err(Error::new(ErrorType::StorageBucketTransformationsDisabled));
        }
        let file_security = bucket.boolean(bucket_attr::FILE_SECURITY).unwrap_or(false);
        let read = bucket.permissions_by_type(PermissionType::Read).unwrap_or_default();
        let valid = context.authorization.is_valid(&Input::new(PermissionType::Read, read));
        if !file_security && !valid && !is_token {
            return Err(Error::new(ErrorType::UserUnauthorized));
        }
        let resource = log.string_or_empty(cache_attr::RESOURCE);
        let file_id = resource.split('/').nth(1).unwrap_or("");
        let collection = schema::bucket_collection(&bucket_sequence);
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
            authorization.skip(db.delete_document(schema::CACHE, log.id())).await?;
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
    if log.datetime(cache_attr::ACCESSED_AT).is_none_or(|at| at < now.add_seconds(-response_cache::UPDATE)) {
        let mut updates = Document::default();
        updates.put(cache_attr::ACCESSED_AT, now.into());
        authorization.skip(db.update_document(schema::CACHE, log.id(), updates)).await?;
        store.refresh(key, &data).await;
    }

    let mime = log.string_or_empty(cache_attr::MIME_TYPE);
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
    if file.datetime(file_attr::TRANSFORMED_AT).is_none_or(|at| at < now.add_seconds(-PROJECT_ACCESS)) {
        let mut updates = Document::default();
        updates.put(file_attr::TRANSFORMED_AT, now.into());
        let collection = schema::bucket_collection(&file.string_or_empty(file_attr::BUCKET_INTERNAL_ID));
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
fn resolution_exceeded((width, height): (u32, u32)) -> Error {
    Error::with_message(
        ErrorType::StorageImageResolutionExceeded,
        format!("Image resolution {width}x{height} exceeds the maximum allowed for processing"),
    )
}

pub fn limits() -> Limits {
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
