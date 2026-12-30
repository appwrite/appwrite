use appwrite_storage::response_cache::{self, Store};
use bytes::Bytes;
use utopia_database::datetime::Timestamp;
use utopia_image::{Canvas, Gravity, Transform};

use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    thumbnail_id: param!("thumbnailId", Uid, "Thumbnail unique ID."),
    width: param!("width", Dimension, "Resize thumbnail image width, in pixels."),
    height: param!("height", Dimension, "Resize thumbnail image height, in pixels."),
    output: param!("output", ThumbnailFormat, "Output format type (jpeg, jpg, png, gif and webp)."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/thumbnails/:thumbnailId",
    namespace: "videos", name: "getThumbnail", sdk: "getThumbnail",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get thumbnail",
    description: "/docs/references/videos/get-thumbnail.md",
    group: "videos", auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Raw(action),
);

/// How long a client keeps a thumbnail: a new timeline has new ones.
const MAX_AGE: i64 = 15_552_000; // 180 days

/// The thumbnail, from the project's response cache when it is there. The cache is the action's
/// own (`cache`, `cache.accept` and `cache.vary` in PHP), as the file preview's is: it is read
/// ahead of the params, and only served once the caller may still read the video.
async fn action(context: &mut Context) -> Result<Response> {
    let webp = accepts_webp(context);
    let mut keyed = context.request.params().clone();
    if webp {
        keyed.insert("$accept".to_owned(), "image/webp".into());
    }
    let key = response_cache::identifier(
        context.request.uri(),
        &keyed,
        None,
        context.request.header_or_empty("x-appwrite-project"),
    );
    let store = Store::of(&context.state.config.storage_cache, &context.project.id, &key)?;
    let shadow = context.state.is_shadow();
    if !shadow && let Some(response) = hit(context, &store, &key).await? {
        return Ok(response);
    }

    let Params { video_id, thumbnail_id, width, height, output } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    let db = context.db()?;
    let read = db.get_document(crate::TIMELINES, &thumbnail_id, Vec::new(), false);
    let thumbnail = db.authorization().skip(read).await?;
    let path = thumbnail.string_or_empty("path");
    // The cue file has a row among the sheets, so that its bytes count.
    if !is_text(&thumbnail, "videoInternalId", &sequence_text(&video))
        || is_text(&thumbnail, "name", crate::CUES)
        || path.is_empty()
    {
        return Err(Error::new(ErrorType::VideoThumbnailNotFound));
    }

    // A sheet is a JPEG, unless the client takes the smaller type.
    let output = match output.as_str() {
        "" if webp => "webp",
        "" => "jpg",
        output => output,
    };
    let Some(&(_, format)) = appwrite_storage::OUTPUTS.iter().find(|(name, ..)| *name == output) else {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Unsupported output format"));
    };
    let device = crate::device(context)?;
    let source = crate::read(device.as_ref(), &path, ErrorType::VideoThumbnailNotFound).await?;
    let transform = (width > 0 || height > 0).then(|| Transform {
        width: width as u32,
        height: height as u32,
        gravity: Gravity::Center,
        ..Transform::default()
    });
    let image = utopia_async::spawn_blocking(move || {
        let mut canvas = Canvas::decode(&source, appwrite_storage::limits())?;
        if let Some(transform) = transform {
            canvas = canvas.apply(transform)?;
        }
        canvas.encode(format, Some(100))
    })
    .await
    .map_err(|error| Error::internal(error.to_string()))?
    .map_err(|error| {
        let kind = match error {
            utopia_image::Error::LimitExceeded => ErrorType::StorageImageResolutionExceeded,
            _ => ErrorType::StorageFileTypeUnsupported,
        };
        Error::with_message(kind, error.to_string())
    })?;
    let image = Bytes::from(image);

    let mut response = Response::new();
    if !shadow {
        response.add_header("X-Appwrite-Cache", "miss");
    }
    response.set_content_type(format.mime_type(), "");
    response
        .add_header("Cache-Control", format!("private, max-age={MAX_AGE}"))
        .add_header("Vary", "Accept")
        .add_header("X-Peak", appwrite_core::process::peak().to_string());
    response.stage(image.clone());

    if !shadow {
        let resource = format!("thumbnail/{thumbnail_id}");
        let resource_type = format!("video/{video_id}");
        utopia_async::spawn(async move {
            let write = response_cache::write(&db, &store, &key, &resource, &resource_type, format.mime_type(), &image);
            db.authorization().skip(write).await;
        });
    }
    Ok(response)
}

/// `$request->accepts('image/webp')`.
fn accepts_webp(context: &Context) -> bool {
    context.request.header_or_empty("accept").to_ascii_lowercase().contains("image/webp")
}

/// The cached thumbnail, for a caller that may read the video it is of. One made before the video
/// was, for another that had its ID, is dropped and missed.
async fn hit(context: &mut Context, store: &Store, key: &str) -> Result<Option<Response>> {
    let db = context.db()?;
    let log = db.authorization().skip(db.get_document("cache", key, Vec::new(), false)).await?;
    let resource_type = log.string_or_empty("resourceType");
    let Some(video_id) = resource_type.strip_prefix("video/") else { return Ok(None) };
    let Some(image) = store.load(key).await else { return Ok(None) };

    let video = access::video(context, video_id, false).await?;
    if log.datetime("$createdAt") < video.datetime("$createdAt") {
        db.authorization().skip(db.delete_document("cache", key)).await?;
        store.purge(key).await?;
        return Ok(None);
    }

    let now = Timestamp::now();
    if log.datetime("accessedAt").is_none_or(|at| at < now.add_seconds(-response_cache::UPDATE)) {
        let mut accessed = Document::empty();
        accessed.put("accessedAt", now.into());
        db.authorization().skip(db.update_document("cache", key, accessed)).await?;
        // The entry's own time is what it expires by.
        store.save(key, &image).await;
    }

    let mut response = Response::with_body(StatusCode::OK, &log.string_or_empty("mimeType"), image);
    response
        .add_header("Cache-Control", format!("private, max-age={}", response_cache::TTL))
        .add_header("X-Appwrite-Cache", "hit")
        .add_header("Vary", "Accept");
    Ok(Some(response))
}
