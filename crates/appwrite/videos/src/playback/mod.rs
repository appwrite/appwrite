//! What a player follows: the manifests, built from a video's ready renditions and captions, and
//! the binding and cache policy of the URLs in them.

use http::StatusCode;
use php_std::encoding::{QueryEncoding, http_build_query};
use serde_json::Value as Json;
use sha1::{Digest, Sha1};
use utopia_database::value::{to_long, to_text};
use utopia_database::{Database, Document, PermissionType, Query};
use utopia_http::{Request, Response};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use crate::codec::{self, H264};
use crate::protection::{self, Signals};
use crate::{CAPTION_SEGMENTS, CAPTIONS, LIMIT_SUBQUERY, RENDITION_SEGMENTS, RENDITIONS, access, status};

mod dash;
mod hls;
mod timeline;

pub(crate) use timeline::bind_cues;

pub(crate) const HLS_TYPE: &str = "application/x-mpegurl";
pub(crate) const DASH_TYPE: &str = "application/dash+xml";

/// The query string that carries a playback request's binding. Players cannot send headers, so
/// every URL they follow out of a manifest or a timeline names the project the request did, with
/// its environment and impersonated user. The project is the one named, not the resolved one: an
/// environment's own project is not addressable.
pub(crate) struct Binding(Vec<(&'static str, String)>);

impl Binding {
    pub(crate) fn of(request: &Request) -> Self {
        let param = |name: &str| {
            request.query(name).and_then(Json::as_str).filter(|value| !value.is_empty()).map(str::to_owned)
        };
        let project = param("project").unwrap_or_else(|| request.header_or_empty("x-appwrite-project").to_owned());
        let mut binding = vec![("project", project)];
        for (name, header) in
            [("environment", "x-appwrite-environment"), ("impersonateuserid", "x-appwrite-impersonate-user-id")]
        {
            let value = request.header_line(header).filter(|value| !value.is_empty()).map(|value| value.to_string());
            if let Some(value) = value.or_else(|| param(name)) {
                binding.push((name, value));
            }
        }
        Self(binding)
    }

    /// `http_build_query($binding, '', '&')`.
    pub(crate) fn query(&self) -> String {
        let pairs = self.0.iter().map(|(name, value)| ((*name).to_owned(), Json::from(value.as_str())));
        let query = http_build_query(&Json::Object(pairs.collect()), b"", Some(b"&"), QueryEncoding::Rfc1738);
        String::from_utf8_lossy(&query).into_owned()
    }
}

/// The URLs of one video's manifest. Each carries the video's `updatedAt`: after a write a fresh
/// playlist names new addresses, and shared caches treat them as new objects.
pub(crate) struct Links {
    query: String,
}

impl Links {
    pub(crate) fn new(request: &Request, video: &Document) -> Self {
        let mut binding = Binding::of(request);
        binding.0.push(("updatedAt", video.updated_at().unwrap_or_default().to_owned()));
        Self { query: binding.query() }
    }

    pub(crate) fn to(&self, uri: &str) -> String {
        format!("{uri}{}{}", if uri.contains('?') { '&' } else { '?' }, self.query)
    }
}

/// `baseUri()`.
fn base(video: &Document, output: &str) -> String {
    format!("/v1/videos/{}/outputs/{output}", video.id())
}

/// `(int) $document->getAttribute($key, 0)`.
pub(crate) fn int(document: &Document, key: &str) -> i64 {
    document.get(key).map(to_long).unwrap_or_default()
}

/// `$document->getAttribute($key, 0)` echoed.
fn number(document: &Document, key: &str) -> String {
    document.get(key).map_or_else(|| "0".to_owned(), to_text)
}

/// `(float) $document->getAttribute($key, 0)`.
fn float(document: &Document, key: &str) -> f64 {
    php_std::format::str_to_float(number(document, key).as_bytes())
}

/// `(string) $value`; empty for an array.
fn text(value: &Json) -> String {
    php_std::value::to_string(value).unwrap_or_default()
}

/// The strings of a stored list, `null` when it was not loaded.
fn list(document: &Document, key: &str) -> Option<Vec<Document>> {
    document.is_set(key).then(|| document.nested(key).into_iter().cloned().collect())
}

/// `getReadyRenditions()`: the renditions one manifest lists, lowest first and of a single codec,
/// H.264 when there is one. The video's own list is used when it was loaded.
async fn renditions(db: &Database, video: &Document, output: &str) -> Result<Vec<Document>> {
    let mut renditions = match list(video, "renditions") {
        Some(renditions) => {
            // The list holds every output, in an order that can lag behind a create.
            let of_output = |rendition: &Document| rendition.string("output").as_deref() == Some(output);
            let mut renditions: Vec<Document> = renditions.into_iter().filter(of_output).collect();
            renditions.sort_by_key(|rendition| ["height", "width", "videoBitRate"].map(|key| int(rendition, key)));
            renditions
        }
        None => {
            let find = db.find(
                RENDITIONS,
                vec![
                    Query::equal("videoInternalId", [sequence_text(video)]),
                    Query::equal("output", [output]),
                    Query::equal("status", [status::READY]),
                    Query::order_asc("height", None),
                    Query::order_asc("width", None),
                    Query::order_asc("videoBitRate", None),
                    Query::limit(LIMIT_SUBQUERY),
                ],
                PermissionType::Read,
            );
            db.authorization().skip(access::without_lists(db, find)).await?
        }
    };
    // Encrypted and clear media never share a manifest: a player given both would stall on the
    // ones it holds no licence for, or play in the clear what the project meant to protect.
    let protected = protection::protected(video);
    renditions.retain(|rendition| protection::encrypted(rendition) == protected);
    let codec_of = |rendition: &Document| codec::normalize(&rendition.string_or_empty("codec"));
    let Some(first) = renditions.first().map(codec_of) else {
        return Err(Error::new(ErrorType::VideoRenditionNotFound));
    };
    let served = if renditions.iter().any(|rendition| codec_of(rendition) == H264) { H264.to_owned() } else { first };
    renditions.retain(|rendition| codec_of(rendition) == served);
    Ok(renditions)
}

/// `getReadyCaptions()`.
async fn captions(db: &Database, video: &Document) -> Result<Vec<Document>> {
    if let Some(mut captions) = list(video, "captions") {
        captions.retain(|caption| caption.string("status").as_deref() == Some(status::READY));
        return Ok(captions);
    }
    let find = db.find(
        CAPTIONS,
        vec![
            Query::equal("videoInternalId", [sequence_text(video)]),
            Query::equal("status", [status::READY]),
            Query::limit(LIMIT_SUBQUERY),
        ],
        PermissionType::Read,
    );
    Ok(db.authorization().skip(access::without_lists(db, find)).await?)
}

/// `getStreamSegments()`: one stream's segments, in playback order.
async fn stream_segments(db: &Database, rendition: &Document, stream: i64) -> Result<Vec<Document>> {
    if let Some(mut segments) = list(rendition, "segments") {
        segments.retain(|segment| int(segment, "streamId") == stream);
        return Ok(segments);
    }
    let filters =
        vec![Query::equal("renditionInternalId", [sequence_text(rendition)]), Query::equal("streamId", [stream])];
    segments(db, RENDITION_SEGMENTS, filters).await
}

/// `getSegments()`: every row, however many. One short of the count would be a playlist with a
/// hole in it, and fails instead.
async fn segments(db: &Database, collection: &str, filters: Vec<Query>) -> Result<Vec<Document>> {
    let read = async {
        let total = db.count(collection, filters.clone(), None).await?;
        if total == 0 {
            return Ok(Vec::new());
        }
        let mut queries = filters;
        queries.push(Query::order_asc("$sequence", None));
        queries.push(Query::limit(total));
        let segments = db.find(collection, queries, PermissionType::Read).await?;
        if segments.len() as i64 != total {
            return Err(Error::new(ErrorType::GeneralServerError));
        }
        Ok(segments)
    };
    db.authorization().skip(read).await
}

/// `sendManifest()`: a manifest changes as renditions come and go, so none is stored.
fn manifest(body: String, content_type: &str) -> Response {
    let mut response = Response::new();
    response.set_content_type(content_type, "");
    response.add_header("Cache-Control", "no-store, no-cache, must-revalidate");
    response.stage(body);
    response
}

/// What the manifest of a protected `video` tells a device, for the systems its format can name;
/// none for a video in the clear.
async fn signals(
    context: &Context,
    db: &Database,
    video: &Document,
    output: &str,
    renditions: &[Document],
    named: &[utopia_video::System],
    links: &Links,
) -> Result<Option<Signals>> {
    if !protection::protected(video) {
        return Ok(None);
    }
    Signals::of(context, db, video, output, renditions, named, links).await.map(Some)
}

/// The key lines of an HLS playlist of `video`: none for a video in the clear. A protected video
/// with none to write is refused, since a player would take its media for clear and fail on it.
async fn hls_keys(
    context: &Context,
    db: &Database,
    video: &Document,
    output: &str,
    renditions: &[Document],
    links: &Links,
) -> Result<Vec<String>> {
    let Some(signals) = signals(context, db, video, output, renditions, protection::HLS_SYSTEMS, links).await? else {
        return Ok(Vec::new());
    };
    let keys = signals.hls_keys();
    if keys.is_empty() {
        return Err(Error::with_message(
            ErrorType::VideoProtectionUnavailable,
            "The protected video has no signalling to name.",
        ));
    }
    Ok(keys)
}

/// `sendHlsMaster()`.
pub(crate) async fn hls_master(context: &mut Context, video_id: &str, output: &str) -> Result<Response> {
    let video = access::video(context, video_id, true).await?;
    let db = context.db()?;
    let renditions = renditions(&db, &video, output).await?;
    let captions = captions(&db, &video).await?;
    let links = Links::new(&context.request, &video);
    let keys = hls_keys(context, &db, &video, output, &renditions, &links).await?;
    Ok(manifest(hls::master(&video, output, &renditions, &captions, &links, &keys), HLS_TYPE))
}

/// `sendDashMaster()`.
pub(crate) async fn dash_master(context: &mut Context, video_id: &str, output: &str) -> Result<Response> {
    let video = access::video(context, video_id, true).await?;
    let listed = video.is_set("renditions");
    let db = context.db()?;
    let renditions = renditions(&db, &video, output).await?;
    let captions = captions(&db, &video).await?;
    let links = Links::new(&context.request, &video);
    let signals = signals(context, &db, &video, output, &renditions, protection::DASH_SYSTEMS, &links).await?;

    let mut presentation = dash::Presentation::new(&video, output, &links, signals.as_ref());
    for mut rendition in renditions {
        let Some(packaged) = rendition.json("metadata").and_then(|mut metadata| Some(metadata.get_mut("mpd")?.take()))
        else {
            continue;
        };
        if php_std::value::empty(&packaged) {
            continue;
        }
        // The video's list holds no segments, so a rendition from it is read again with its own.
        if listed {
            let read = db.get_document(RENDITIONS, rendition.id(), Vec::new(), false);
            let full = db.authorization().skip(read).await?;
            if full.is_empty() {
                // Deleted since the list was cached.
                continue;
            }
            rendition = full;
        }
        let mut streams = Vec::new();
        for adaptation in dash::adaptations(&packaged) {
            streams.push(stream_segments(&db, &rendition, dash::stream(adaptation)).await?);
        }
        presentation.add(&rendition, &packaged, &streams);
    }
    let body = presentation.render(&captions).ok_or_else(|| Error::new(ErrorType::VideoRenditionNotFound))?;
    Ok(manifest(body, DASH_TYPE))
}

/// `sendStreamPlaylist()`: a rendition is unpublished until ready, and only on the output it was
/// packaged for.
pub(crate) async fn stream_playlist(
    context: &mut Context,
    video_id: &str,
    rendition_id: &str,
    stream: i64,
    output: &str,
) -> Result<Response> {
    let video = access::video(context, video_id, false).await?;
    let db = context.db()?;
    let read = db.get_document(RENDITIONS, rendition_id, Vec::new(), false);
    let rendition = db.authorization().skip(read).await?;
    if !published(&rendition, &video, output) {
        return Err(Error::new(ErrorType::VideoRenditionNotFound));
    }
    let segments = stream_segments(&db, &rendition, stream).await?;
    if segments.is_empty() {
        return Err(Error::new(ErrorType::VideoRenditionSegmentNotFound));
    }
    let links = Links::new(&context.request, &video);
    let keys = hls_keys(context, &db, &video, output, std::slice::from_ref(&rendition), &links).await?;
    Ok(manifest(hls::playlist(&video, output, &rendition, &segments, &links, &keys), HLS_TYPE))
}

/// Whether `rendition` is `video`'s, ready, packaged for `output`, and protected as the video is:
/// what no manifest lists is not served by its address either.
pub(crate) fn published(rendition: &Document, video: &Document, output: &str) -> bool {
    !rendition.is_empty()
        && rendition.string("videoInternalId") == Some(sequence_text(video))
        && rendition.string("status").as_deref() == Some(status::READY)
        && rendition.string("output").as_deref() == Some(output)
        && protection::encrypted(rendition) == protection::protected(video)
}

/// The HLS playlist of a caption, from its own segments list when it was loaded.
pub(crate) async fn caption_playlist(
    context: &mut Context,
    video: &Document,
    caption: &Document,
    output: &str,
) -> Result<Response> {
    let db = context.db()?;
    let segments = match list(caption, "segments") {
        Some(segments) => segments,
        None => {
            segments(&db, CAPTION_SEGMENTS, vec![Query::equal("captionInternalId", [sequence_text(caption)])]).await?
        }
    };
    if segments.is_empty() {
        return Err(Error::new(ErrorType::VideoCaptionSegmentNotFound));
    }
    let links = Links::new(&context.request, video);
    Ok(manifest(hls::caption_playlist(video, output, caption, &segments, &links), HLS_TYPE))
}

/// `isPublicRead()`: whether anyone may read the video, so that a shared cache may hold its bytes.
pub(crate) fn is_public(video: &Document) -> bool {
    video.permissions_by_type(PermissionType::Read).unwrap_or_default().iter().any(|role| role == "any")
}

/// `cachePlaybackSegment()`: a segment's URL carries the video's `updatedAt`, so its bytes never
/// change. A shared cache may hold them only while anyone may read the video, under a key one
/// purge drops; it cannot take back a private copy.
pub(crate) fn cache_segment(response: &mut Response, project_id: &str, video: &Document) {
    if !is_public(video) {
        response.add_header("Cache-Control", "private, max-age=31536000, immutable");
        return;
    }
    response
        .add_header("Cache-Control", "public, max-age=31536000, immutable")
        // CORS echoes the origin: without this a shared cache would hand one site another's.
        .add_header("Vary", "Origin")
        .add_header("Surrogate-Key", format!("video-{project_id}-{}", video.id()).to_lowercase());
}

/// `captionBytesNotModified()`: WebVTT served at an address that outlives its bytes is kept
/// briefly, by the client alone, then revalidated. Whether the client's copy is still good, in
/// which case `response` is the answer.
pub(crate) fn revalidate_caption(request: &Request, response: &mut Response, caption: &Document) -> bool {
    let version = [
        caption.updated_at().unwrap_or_default().to_owned(),
        caption.string_or_empty("fileId"),
        number(caption, "size"),
    ];
    let etag = format!("\"{}\"", hex::encode(Sha1::digest(version.join("\0"))));
    response.add_header("Cache-Control", "private, max-age=300").add_header("ETag", etag.clone());
    if request.header_line("if-none-match").is_none_or(|known| known != etag) {
        return false;
    }
    response.set_status(StatusCode::NOT_MODIFIED);
    response.stage("");
    true
}
