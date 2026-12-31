//! `GET .../files/:fileId/preview` as its callers see it, over images on the local device and
//! the response cache on the filesystem: a resize rendered and recorded on a miss, the same
//! bytes served on the hit that follows, and PHP's errors. Each test
//! names the PHP it mirrors: `src/Appwrite/Platform/Modules/Storage/Http/Buckets/Files/Preview/Get.php`
//! and the `api` group's cache hooks in `app/controllers/shared/api.php`.

mod support;

use std::path::PathBuf;
use std::sync::Arc;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{Context, Hooks, Platform};
use support::{
    ADA, Commands, Raw, document, fake_redis, key, platform, platform_with, pools, raw, remove_databases, seed, settle,
};
use utopia_database::{Attribute, Collection, Database, Document, Value};
use utopia_image::{Canvas, Limits, OutputFormat, Transform};

fn directory(test: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("appwrite-previews-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

/// The response cache's filesystem root of every test (`_APP_RUST_STORAGE_CACHE`).
fn cache_root() -> PathBuf {
    let root = std::env::temp_dir().join(format!("appwrite-previews-cache-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    // SAFETY: every test sets the same value before its platform reads it.
    unsafe { std::env::set_var("_APP_RUST_STORAGE_CACHE", &root) };
    root
}

/// A 64×48 image of one colour in `format`.
fn image(format: OutputFormat) -> Vec<u8> {
    Canvas::blank(64, 48, "#d94f30", Limits::default()).unwrap().encode(format, Some(90)).unwrap()
}

/// File `id` of bucket `public` (`bucket_1`): `data` at a path ending in `name`, of type `mime`.
async fn put(db: &Database, dir: &std::path::Path, id: &str, name: &str, mime: &str, data: &[u8]) {
    put_with(db, dir, id, name, mime, data, &[]).await;
}

/// [`put`], with `extra` fields.
async fn put_with(
    db: &Database,
    dir: &std::path::Path,
    id: &str,
    name: &str,
    mime: &str,
    data: &[u8],
    extra: &[(&str, Value)],
) {
    let path = dir.join(format!("{id}-{name}"));
    std::fs::write(&path, data).unwrap();
    let fields = [
        ("bucketId", Value::from("public")),
        ("bucketInternalId", Value::from("1")),
        ("name", Value::from(name)),
        ("path", Value::from(path.to_str().unwrap())),
        ("signature", Value::from("signature")),
        ("mimeType", Value::from(mime)),
        ("sizeOriginal", Value::Int(data.len() as i64)),
        ("sizeActual", Value::Int(data.len() as i64)),
        ("chunksTotal", Value::Int(1)),
        ("chunksUploaded", Value::Int(1)),
        ("algorithm", Value::from("none")),
    ];
    let fields: Vec<(&str, Value)> = fields.into_iter().chain(extra.iter().cloned()).collect();
    db.create_document("bucket_1", document(id, &[], &fields)).await.unwrap();
}

/// The project's `cache` collection (`app/config/collections/projects.php`).
async fn cache_collection(db: &Database) {
    let attributes = vec![
        Attribute::string("resource", 255),
        Attribute::string("resourceType", 255),
        Attribute::string("mimeType", 255),
        Attribute::datetime("accessedAt"),
        Attribute::string("signature", 255),
    ];
    let collection = Collection::create("cache", "Cache", attributes, vec![], None, false, Default::default());
    db.create_collection(collection.unwrap()).await.unwrap();
}

async fn serving(test: &str) -> (Platform, Database) {
    cache_root();
    let pools = pools(test).await;
    let (_, db) = seed(&pools).await;
    cache_collection(&db).await;
    let dir = directory(test);
    put(&db, &dir, "png", "photo.png", "image/png", &image(OutputFormat::Png)).await;
    put(&db, &dir, "jpg", "photo.JPG", "image/jpeg", &image(OutputFormat::Jpeg)).await;
    put(&db, &dir, "webp", "photo", "image/webp", &image(OutputFormat::Webp)).await;
    put(&db, &dir, "gif", "photo.gif", "image/gif", &image(OutputFormat::Gif)).await;
    put(&db, &dir, "text", "notes.txt", "text/plain", b"not an image").await;
    put(&db, &dir, "broken", "broken.png", "image/png", &image(OutputFormat::Png)[..60]).await;
    // Its key wrapped by a project key the platform has no row for.
    let metadata = r#"{"encryption":{"key":"a2V5","projectKey":"1:1"}}"#;
    let extra = [("metadata", Value::from(metadata)), ("openSSLCipher", Value::from("aes-256-gcm-segmented"))];
    put_with(&db, &dir, "projectkey", "photo.png", "image/png", &image(OutputFormat::Png), &extra).await;
    let platform = platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await;
    (platform, db)
}

fn cleanup(test: &str) {
    remove_databases(test);
    let _ = std::fs::remove_dir_all(directory(test));
}

const FILES: &str = "/v1/storage/buckets/public/files";

async fn preview(platform: &Platform, file: &str, query: &str, headers: &[(&str, &str)]) -> Raw {
    raw(platform, "GET", &format!("{FILES}/{file}/preview?{query}"), headers).await
}

/// The size and format of an encoded image.
fn decoded(body: &[u8]) -> (u32, u32, utopia_image::Format) {
    let canvas = Canvas::decode(body, Limits::default()).unwrap();
    (canvas.width(), canvas.height(), canvas.format().unwrap())
}

/// `Get.php:285-379` and the shutdown's cache write: a miss renders the resize with
/// `utopia_image::Canvas` (PHP's ext-utopia `Canvas`), records it, and the next request is the
/// init hook's hit with the same bytes.
#[utopia_async::test]
async fn a_miss_renders_and_the_next_request_hits() {
    let (platform, db) = serving("previews-miss-hit").await;
    let query = "width=40&height=20&quality=30";
    let miss = preview(&platform, "png", query, &[ADA]).await;
    assert_eq!(miss.status, 200, "{}", String::from_utf8_lossy(&miss.body));
    assert_eq!(miss.header("content-type"), "image/png");
    assert_eq!(miss.header("x-appwrite-cache"), "miss");
    assert_eq!(miss.header("cache-control"), "private, max-age=2592000");
    assert_eq!((miss.header("pragma"), miss.header("expires")), ("no-cache", "0"));
    assert_eq!(decoded(&miss.body), (40, 20, utopia_image::Format::Png));
    // The bytes are the library's own for this transform.
    let source = image(OutputFormat::Png);
    let expected = Canvas::decode(&source, Limits { width: 50_000, height: 50_000, memory: 576 * 1024 * 1024 })
        .unwrap()
        .apply(Transform { width: 40, height: 20, ..Transform::default() })
        .unwrap()
        .encode(OutputFormat::Png, Some(30))
        .unwrap();
    assert_eq!(miss.body.as_ref(), expected.as_slice());

    settle().await;
    let file = db.get_document("bucket_1", "png", Vec::new(), false).await.unwrap();
    assert!(file.get("transformedAt").is_some_and(|at| !matches!(at, Value::Null)), "transformedAt is set");
    let entries = db.find("cache", Vec::new(), utopia_database::PermissionType::Read).await.unwrap();
    assert_eq!(entries.len(), 1);
    let entry: &Document = &entries[0];
    assert_eq!(entry.get("resource"), Some(&Value::from("file/png")));
    assert_eq!(entry.get("resourceType"), Some(&Value::from("bucket/public")));
    assert_eq!(entry.get("mimeType"), Some(&Value::from("image/png")));

    let hit = preview(&platform, "png", query, &[ADA]).await;
    assert_eq!(hit.status, 200);
    assert_eq!(hit.header("x-appwrite-cache"), "hit");
    assert_eq!(hit.header("cache-control"), "private, max-age=15552000");
    assert_eq!(hit.header("content-type"), "image/png");
    assert_eq!(hit.body, miss.body);
    // The params key the entry: another size misses.
    let other = preview(&platform, "png", "width=41&height=20&quality=30", &[ADA]).await;
    assert_eq!(other.header("x-appwrite-cache"), "miss");
    cleanup("previews-miss-hit");
}

/// `Get.php:233-246`: the output is the stored extension when it is an output, `jpg` for any
/// other, and the stored type's when there is no extension; `jpeg` writes JPEG.
#[utopia_async::test]
async fn the_output_follows_php() {
    let (platform, _) = serving("previews-output").await;
    for (file, query, mime, format) in [
        ("jpg", "width=10", "image/jpeg", utopia_image::Format::Jpeg),
        ("webp", "height=12", "image/webp", utopia_image::Format::Webp),
        ("gif", "width=8&height=8&gravity=top-left", "image/gif", utopia_image::Format::Gif),
        ("png", "width=16&output=jpeg", "image/jpeg", utopia_image::Format::Jpeg),
        ("png", "width=16&output=webp&quality=80", "image/webp", utopia_image::Format::Webp),
    ] {
        let answer = preview(&platform, file, query, &[ADA]).await;
        assert_eq!(answer.status, 200, "{file}?{query}: {}", String::from_utf8_lossy(&answer.body));
        assert_eq!(answer.header("content-type"), mime, "{file}?{query}");
        assert_eq!(decoded(&answer.body).2, format, "{file}?{query}");
    }
    cleanup("previews-output");
}

/// `output=auto`: resolved from `Accept` as the key is, answered with `Vary: Accept`; AVIF is
/// chosen ahead of WebP when the client accepts it.
#[utopia_async::test]
async fn auto_output_negotiates() {
    let (platform, _) = serving("previews-auto").await;
    let webp = preview(&platform, "png", "width=16&output=auto", &[ADA, ("accept", "image/webp,*/*")]).await;
    assert_eq!(webp.status, 200);
    assert_eq!(webp.header("content-type"), "image/webp");
    assert_eq!(webp.header("vary"), "Accept");
    let none = preview(&platform, "png", "width=16&output=auto", &[ADA, ("accept", "*/*")]).await;
    assert_eq!((none.status, none.header("content-type")), (200, "image/png"));
    let avif = preview(&platform, "png", "width=16&output=auto", &[ADA, ("accept", "image/avif,image/webp")]).await;
    assert_eq!(avif.status, 200, "{}", String::from_utf8_lossy(&avif.body));
    assert_eq!(avif.header("content-type"), "image/avif");
    assert_eq!(avif.header("vary"), "Accept");
    assert_eq!(utopia_image::Format::detect(&avif.body).unwrap(), utopia_image::Format::Avif);
    cleanup("previews-auto");
}

/// Transformations (`borderWidth`/`borderColor`, `borderRadius`, `opacity`, `rotation`,
/// `background`) and explicit `output=avif` render through `utopia_image::Canvas` identically
/// to PHP.
#[utopia_async::test]
async fn transformations_and_avif_render_as_php() {
    let (platform, _) = serving("previews-transforms").await;
    let source = image(OutputFormat::Png);

    let query =
        "width=40&height=30&borderWidth=2&borderColor=ff0000&borderRadius=4&opacity=0.5&rotation=-90&background=00ff00";
    let answer = preview(&platform, "png", query, &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", String::from_utf8_lossy(&answer.body));
    assert_eq!(answer.header("content-type"), "image/png");
    let expected = Canvas::decode(&source, Limits { width: 50_000, height: 50_000, memory: 576 * 1024 * 1024 })
        .unwrap()
        .apply(Transform {
            width: 40,
            height: 30,
            opacity: 0.5,
            background: Some("#00ff00".to_owned()),
            border: Some((2, "#ff0000".to_owned())),
            radius: 4,
            rotation: 270,
            ..Transform::default()
        })
        .unwrap()
        .encode(OutputFormat::Png, None)
        .unwrap();
    assert_eq!(answer.body.as_ref(), expected.as_slice());

    let avif = preview(&platform, "jpg", "width=24&output=avif&quality=60", &[ADA]).await;
    assert_eq!(avif.status, 200, "{}", String::from_utf8_lossy(&avif.body));
    assert_eq!(avif.header("content-type"), "image/avif");
    assert_eq!(utopia_image::Format::detect(&avif.body).unwrap(), utopia_image::Format::Avif);

    cleanup("previews-transforms");
}

/// Non-image files, videos, and oversized images are previewed by their type's bundled logo PNG
/// with default background `#eceff1` (matching `Get.php:198-211`).
#[utopia_async::test]
async fn non_images_and_oversized_files_preview_as_logos() {
    let test = "previews-logos";
    cache_root();
    let pools = pools(test).await;
    let (_, db) = seed(&pools).await;
    cache_collection(&db).await;
    let dir = directory(test);
    put(&db, &dir, "text", "notes.txt", "text/plain", b"not an image").await;
    put(&db, &dir, "video", "clip.mp4", "video/mp4", b"fake mp4 bytes").await;
    // Oversized image: `sizeOriginal` above default 20 MB preview limit (file bytes themselves stay tiny
    // because the logo path is read instead of the file).
    let oversized_fields = [
        ("bucketId", Value::from("public")),
        ("bucketInternalId", Value::from("1")),
        ("name", Value::from("huge.jpg")),
        ("path", Value::from("/does/not/exist/huge.jpg")),
        ("signature", Value::from("signature")),
        ("mimeType", Value::from("image/jpeg")),
        ("sizeOriginal", Value::Int(25 * 1024 * 1024)),
        ("sizeActual", Value::Int(25 * 1024 * 1024)),
        ("chunksTotal", Value::Int(1)),
        ("chunksUploaded", Value::Int(1)),
        ("algorithm", Value::from("none")),
    ];
    db.create_document("bucket_1", document("huge", &[], &oversized_fields)).await.unwrap();

    let platform = platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await;
    let repo = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));

    for (file_id, logo_rel, query, bg) in [
        ("text", "app/config/storage/logos/none.png", "width=32", "#eceff1"),
        ("video", "app/config/storage/logos/video.png", "width=32", "#eceff1"),
        ("huge", "app/config/storage/logos/image.png", "width=32", "#eceff1"),
        ("text", "app/config/storage/logos/none.png", "width=32&background=112233", "#112233"),
    ] {
        let answer = preview(&platform, file_id, query, &[ADA]).await;
        assert_eq!(answer.status, 200, "{file_id}?{query}: {}", String::from_utf8_lossy(&answer.body));
        assert_eq!(answer.header("content-type"), "image/png", "{file_id}?{query}");
        let logo = std::fs::read(repo.join(logo_rel)).unwrap();
        let expected = Canvas::decode(&logo, Limits::default())
            .unwrap()
            .apply(Transform { width: 32, background: Some(bg.to_owned()), ..Transform::default() })
            .unwrap()
            .encode(OutputFormat::Png, None)
            .unwrap();
        assert_eq!(answer.body.as_ref(), expected.as_slice(), "{file_id}?{query}");
    }

    cleanup(test);
}

/// `gravity=auto` without `_APP_AUTOGRAVITY_HOST` returns `400 general_argument_invalid`; with a
/// configured host it posts the raw image to `/analyze`, applies the focal point, caches it in
/// `state.cache`, and skips `/analyze` when the aspect ratio does not change.
#[utopia_async::test]
async fn autogravity_detects_caches_and_validates() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use utopia_async::io::{AsyncReadExt, AsyncWriteExt};

    let test = "previews-autogravity";
    cache_root();
    let pools = pools(test).await;
    let (_, db) = seed(&pools).await;
    cache_collection(&db).await;
    let dir = directory(test);
    let source = image(OutputFormat::Png);
    put(&db, &dir, "png", "photo.png", "image/png", &source).await;

    // 1. Unconfigured host: 400 general_argument_invalid (matching Get.php:290-295).
    let disabled = platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await;
    let err = preview(&disabled, "png", "width=20&height=40&gravity=auto", &[ADA]).await;
    assert_eq!(err.status, 400);
    assert_eq!(err.kind(), "general_argument_invalid");

    // 2. Configured mock server returning (0.2, 0.8) and counting calls.
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = hits.clone();
    let listener = utopia_async::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    utopia_async::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else { break };
            let hits = hits_srv.clone();
            utopia_async::spawn(async move {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                let mut header_end = None;
                let mut content_len = 0usize;
                loop {
                    let Ok(n) = stream.read(&mut chunk).await else { return };
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if header_end.is_none()
                        && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&buf[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.eq_ignore_ascii_case("content-length")
                            {
                                content_len = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if let Some(end) = header_end
                        && buf.len() >= end + content_len
                    {
                        break;
                    }
                }
                hits.fetch_add(1, Ordering::SeqCst);
                let body = r#"{"gravity":{"x":0.2,"y":0.8}}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });

    let cache = Arc::new(utopia_cache::Memory::new());
    let enabled =
        support::platform_with_autogravity(&pools, cache, fake_redis(Commands::default()), &format!("http://{addr}"))
            .await;

    // Different aspect ratio (64x48 -> 20x40): calls /analyze once and applies focus(0.2, 0.8).
    let first = preview(&enabled, "png", "width=20&height=40&gravity=auto", &[ADA]).await;
    assert_eq!(first.status, 200, "{}", String::from_utf8_lossy(&first.body));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    let expected = Canvas::decode(&source, Limits::default())
        .unwrap()
        .apply(Transform {
            width: 20,
            height: 40,
            focus: Some(utopia_image::FocalPoint::new(0.2, 0.8).unwrap()),
            ..Transform::default()
        })
        .unwrap()
        .encode(OutputFormat::Png, None)
        .unwrap();
    assert_eq!(first.body.as_ref(), expected.as_slice());

    // Different crop dimensions on the same source image: hits autogravity cache (still 1 call).
    let second = preview(&enabled, "png", "width=16&height=32&gravity=auto", &[ADA]).await;
    assert_eq!(second.status, 200);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Same aspect ratio (64x48 -> 32x24): never calls /analyze.
    put(&db, &dir, "png2", "photo2.png", "image/png", &image(OutputFormat::Jpeg)).await;
    let same_ratio = preview(&enabled, "png2", "width=32&height=24&gravity=auto", &[ADA]).await;
    assert_eq!(same_ratio.status, 200);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // 3. Upstream failure returns 500 general_server_error (matching Get.php:323-325).
    let fail_listener = utopia_async::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fail_addr = fail_listener.local_addr().unwrap();
    utopia_async::spawn(async move {
        if let Ok((mut stream, _)) = fail_listener.accept().await {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).await;
            let body = r#"{"error":"damaged image"}"#;
            let resp = format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(resp.as_bytes()).await;
        }
    });
    let failing = support::platform_with_autogravity(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        fake_redis(Commands::default()),
        &format!("http://{fail_addr}"),
    )
    .await;
    let failed = preview(&failing, "png", "width=22&height=44&gravity=auto", &[ADA]).await;
    assert_eq!((failed.status, failed.kind().as_str()), (500, "general_server_error"));

    cleanup(test);
}

/// HEIC and AVIF inputs decode through `libheif`, and `output=heic` encodes directly when the
/// host's `libheif` provides an HEVC encoder (or returns `storage_file_type_unsupported` when
/// it does not) — never refusing as unported.
#[utopia_async::test]
async fn heic_and_avif_previews_render_through_libheif() {
    let test = "previews-libheif";
    let (platform, db) = serving(test).await;
    let dir = directory(test);

    let heic_bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../packages/image/tests/resources/resize/100x100.heic"),
    )
    .unwrap();
    put(&db, &dir, "heic", "photo.heic", "image/heic", &heic_bytes).await;

    let from_heic = preview(&platform, "heic", "width=24&output=jpg", &[ADA]).await;
    assert_eq!(from_heic.status, 200, "{}", String::from_utf8_lossy(&from_heic.body));
    assert_eq!(from_heic.header("content-type"), "image/jpeg");
    assert_eq!(from_heic.header("x-appwrite-unported-reason"), "");
    assert_eq!(utopia_image::Canvas::dimensions(&from_heic.body).unwrap(), (24, 24));

    let avif_bytes = utopia_image::Canvas::decode(&image(OutputFormat::Png), utopia_image::Limits::default())
        .unwrap()
        .encode(OutputFormat::Avif, Some(60))
        .unwrap();
    assert_eq!(utopia_image::Format::detect(&avif_bytes).unwrap(), utopia_image::Format::Avif);
    put(&db, &dir, "avif-in", "photo.heic", "image/heic", &avif_bytes).await;

    let from_avif = preview(&platform, "avif-in", "width=20&output=png", &[ADA]).await;
    assert_eq!(from_avif.status, 200, "{}", String::from_utf8_lossy(&from_avif.body));
    assert_eq!(from_avif.header("content-type"), "image/png");
    assert_eq!(from_avif.header("x-appwrite-unported-reason"), "");
    assert_eq!(utopia_image::Canvas::dimensions(&from_avif.body).unwrap(), (20, 15));

    let to_heic = preview(&platform, "png", "width=16&output=heic", &[ADA]).await;
    assert_eq!(to_heic.header("x-appwrite-unported-reason"), "");
    let has_hevc_encoder = utopia_image::Canvas::blank(4, 4, "#000000", utopia_image::Limits::default())
        .unwrap()
        .encode(OutputFormat::Heic, None)
        .is_ok();
    if has_hevc_encoder {
        assert_eq!(to_heic.status, 200, "{}", String::from_utf8_lossy(&to_heic.body));
        assert_eq!(to_heic.header("content-type"), "image/heic");
        assert_eq!(utopia_image::Format::detect(&to_heic.body).unwrap(), utopia_image::Format::Heic);
    } else {
        assert_eq!((to_heic.status, to_heic.kind().as_str()), (400, "storage_file_type_unsupported"));
    }

    cleanup(test);
}

/// A preview of a file whose key is wrapped by a project key is rendered here (`tests/project_keys.rs`); one
/// whose project key has no row is a server error, nothing rendered or recorded.
#[utopia_async::test]
async fn a_project_keyed_file_without_its_key_is_a_server_error() {
    let (platform, db) = serving("previews-project-key").await;
    let answer = preview(&platform, "projectkey", "width=10", &[ADA]).await;
    assert_eq!((answer.status, answer.kind().as_str()), (500, "general_server_error"));
    settle().await;
    assert!(db.find("cache", Vec::new(), utopia_database::PermissionType::Read).await.unwrap().is_empty());
    cleanup("previews-project-key");
}

/// PHP's own answers: invalid params, a damaged image and a missing file.
#[utopia_async::test]
async fn php_errors() {
    let (platform, db) = serving("previews-errors").await;
    let wide = preview(&platform, "png", "width=4001", &[ADA]).await;
    assert_eq!((wide.status, wide.kind().as_str()), (400, "general_argument_invalid"));
    let gravity = preview(&platform, "png", "gravity=middle", &[ADA]).await;
    assert_eq!((gravity.status, gravity.kind().as_str()), (400, "general_argument_invalid"));
    let broken = preview(&platform, "broken", "width=10", &[ADA]).await;
    assert_eq!((broken.status, broken.kind().as_str()), (400, "storage_file_type_unsupported"));
    let missing = preview(&platform, "nothing", "width=10", &[ADA]).await;
    assert_eq!((missing.status, missing.kind().as_str()), (404, "storage_file_not_found"));

    let sizes = Document::from_pairs([("sizeOriginal", Value::Int(1)), ("sizeActual", Value::Int(1))]).unwrap();
    db.update_document("bucket_1", "png", sizes).await.unwrap();
    let stale_metadata = preview(&platform, "png", "width=10", &[ADA]).await;
    assert_eq!(stale_metadata.status, 200);

    cleanup("previews-errors");
}

#[utopia_async::test]
async fn stale_source_sizes_retry_within_preview_limits() {
    use utopia_compression::{Algorithm, Gzip, Zstd};

    let test = "previews-stale-source-sizes";
    let (platform, db) = serving(test).await;
    let dir = directory(test);
    let mut png = image(OutputFormat::Png);
    // A private ancillary chunk keeps the PNG valid and crosses the initial 1 MiB allowance.
    let mut chunk = b"prIV".to_vec();
    chunk.resize(4 + 2 * 1024 * 1024, 0);
    let mut crc = flate2::Crc::new();
    crc.update(&chunk);
    let mut padding = ((chunk.len() - 4) as u32).to_be_bytes().to_vec();
    padding.extend_from_slice(&chunk);
    padding.extend_from_slice(&crc.sum().to_be_bytes());
    png.splice(png.len() - 12..png.len() - 12, padding);

    for (algorithm, stored) in [
        ("none", png.clone()),
        ("gzip", Gzip::new().compress(&png).unwrap()),
        ("zstd", Zstd::new().compress(&png).unwrap()),
    ] {
        let extra =
            [("sizeOriginal", Value::Int(1)), ("sizeActual", Value::Int(1)), ("algorithm", Value::from(algorithm))];
        put_with(&db, &dir, algorithm, "photo.png", "image/png", &stored, &extra).await;
        let answer = preview(&platform, algorithm, "width=10", &[ADA]).await;
        assert_eq!(answer.status, 200, "{algorithm}: {}", answer.kind());
        assert_eq!(decoded(&answer.body).0, 10);
    }

    let oversized = vec![0; 20_000_001];
    for (algorithm, stored) in
        [("gzip", Gzip::new().compress(&oversized).unwrap()), ("zstd", Zstd::new().compress(&oversized).unwrap())]
    {
        let extra =
            [("sizeOriginal", Value::Int(1)), ("sizeActual", Value::Int(1)), ("algorithm", Value::from(algorithm))];
        let id = format!("{algorithm}-over-limit");
        put_with(&db, &dir, &id, "photo.png", "image/png", &stored, &extra).await;
        let answer = preview(&platform, &id, "width=10", &[ADA]).await;
        assert_eq!((answer.status, answer.kind().as_str()), (400, "storage_invalid_file_size"), "{algorithm}");
    }

    cleanup(test);
}

#[utopia_async::test]
async fn image_resolution_exceeded_reports_declared_dimensions() {
    let test = "previews-resolution-exceeded";
    let (platform, db) = serving(test).await;
    let bomb = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/resources/disk-a/image-bomb.png"),
    )
    .unwrap();
    put(&db, &directory(test), "bomb", "image-bomb.png", "image/png", &bomb).await;

    let answer = preview(&platform, "bomb", "", &[ADA]).await;
    assert_eq!((answer.status, answer.kind().as_str()), (400, "storage_image_resolution_exceeded"));
    let body: serde_json::Value = serde_json::from_slice(&answer.body).unwrap();
    let message = body["message"].as_str().unwrap_or_default();
    assert!(message.contains("60000x1"), "unexpected message: {message}");

    cleanup(test);
}

/// `Get.php:156-158`: a bucket without transformations refuses all but a key or a privileged user.
#[utopia_async::test]
async fn a_bucket_without_transformations() {
    let (platform, db) = serving("previews-disabled").await;
    let mut off = Document::default();
    off.put("transformations", Value::Bool(false));
    db.update_document("buckets", "public", off).await.unwrap();
    let disabled = preview(&platform, "png", "width=10", &[ADA]).await;
    assert_eq!((disabled.status, disabled.kind().as_str()), (403, "storage_bucket_transformations_disabled"));
    let read = key(&["files.read"]);
    let keyed = preview(&platform, "png", "width=10", &[("x-appwrite-key", &read)]).await;
    assert_eq!(keyed.status, 200);
    cleanup("previews-disabled");
}

struct PublicCacheHooks;

impl Hooks for PublicCacheHooks {
    fn storage_cache_control(
        &self,
        _context: &Context,
        bucket: &Document,
        file: &Document,
        max_age: i64,
        negotiated: bool,
    ) -> String {
        if negotiated {
            return format!("private, max-age={max_age}");
        }
        let readers = if bucket.boolean("fileSecurity").unwrap_or(false) { file } else { bucket };
        let is_public = readers
            .permissions_by_type(utopia_database::PermissionType::Read)
            .unwrap_or_default()
            .iter()
            .any(|role| role == "any");
        if is_public { format!("public, max-age={max_age}") } else { format!("private, max-age={max_age}") }
    }
}

/// `Hooks::storage_cache_control` sets `Cache-Control` on both misses and hits, receiving
/// `negotiated = true` when `output=auto` negotiates a format from `Accept`.
#[utopia_async::test]
async fn edition_hook_controls_preview_cache_control() {
    let test = "previews-cache-control-hook";
    let _ = cache_root();
    let pools = pools(test).await;
    let (_, db) = seed(&pools).await;
    cache_collection(&db).await;
    let dir = directory(test);
    put(&db, &dir, "png", "photo.png", "image/png", &image(OutputFormat::Png)).await;
    let platform = platform_with(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        fake_redis(Commands::default()),
        None,
        Arc::new(PublicCacheHooks),
    )
    .await;

    // Unnegotiated public preview: public on miss and hit.
    let miss = preview(&platform, "png", "width=32", &[ADA]).await;
    assert_eq!(miss.status, 200, "{}", String::from_utf8_lossy(&miss.body));
    assert_eq!(miss.header("x-appwrite-cache"), "miss");
    assert_eq!(miss.header("cache-control"), "public, max-age=2592000");

    settle().await;
    let hit = preview(&platform, "png", "width=32", &[ADA]).await;
    assert_eq!(hit.status, 200);
    assert_eq!(hit.header("x-appwrite-cache"), "hit");
    assert_eq!(hit.header("cache-control"), "public, max-age=15552000");

    // Negotiated (`output=auto`): hook sees `negotiated = true` and keeps it private on miss and hit.
    let auto_miss = preview(&platform, "png", "width=32&output=auto", &[ADA, ("accept", "image/webp")]).await;
    assert_eq!(auto_miss.status, 200, "{}", String::from_utf8_lossy(&auto_miss.body));
    assert_eq!(auto_miss.header("x-appwrite-cache"), "miss");
    assert_eq!(auto_miss.header("vary"), "Accept");
    assert_eq!(auto_miss.header("cache-control"), "private, max-age=2592000");

    settle().await;
    let auto_hit = preview(&platform, "png", "width=32&output=auto", &[ADA, ("accept", "image/webp")]).await;
    assert_eq!(auto_hit.status, 200);
    assert_eq!(auto_hit.header("x-appwrite-cache"), "hit");
    assert_eq!(auto_hit.header("vary"), "Accept");
    assert_eq!(auto_hit.header("cache-control"), "private, max-age=15552000");

    cleanup(test);
}

struct StarterPlanHooks;

impl Hooks for StarterPlanHooks {
    fn plan(&self, _context: &Context) -> Option<serde_json::Map<String, serde_json::Value>> {
        let mut plan = serde_json::Map::new();
        plan.insert("imageTransformations".to_owned(), serde_json::Value::from(-1));
        Some(plan)
    }
}

/// Edition billing hooks decide whether a plan blocks previews before the action runs.
/// Once allowed past init (e.g. billing disabled or exempt org), the action serves the preview
/// rather than refusing it as unported.
#[utopia_async::test]
async fn starter_plan_preview_serves_when_edition_allows_it() {
    let test = "previews-starter-plan";
    let _ = cache_root();
    let pools = pools(test).await;
    let (_, db) = seed(&pools).await;
    cache_collection(&db).await;
    let dir = directory(test);
    put(&db, &dir, "png", "photo.png", "image/png", &image(OutputFormat::Png)).await;
    let platform = platform_with(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        fake_redis(Commands::default()),
        None,
        Arc::new(StarterPlanHooks),
    )
    .await;

    let answer = preview(&platform, "png", "width=32", &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", String::from_utf8_lossy(&answer.body));
    assert_eq!(answer.header("content-type"), "image/png");

    cleanup(test);
}
