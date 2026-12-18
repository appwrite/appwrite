//! `GET .../files/:fileId/preview` as its callers see it, over images on the local device and
//! the response cache on the filesystem: a resize rendered and recorded on a miss, the same
//! bytes served on the hit that follows, what is refused to PHP, and PHP's errors. Each test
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
    // Its key wrapped by the project's key, which only PHP unwraps yet.
    let metadata = r#"{"encryption":{"key":"a2V5","method":"aes-256-gcm","projectKey":"1:1"}}"#;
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
    assert_eq!(miss.header("cache-control"), "no-cache, no-store, must-revalidate, private, max-age=2592000");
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

/// `output=auto`: resolved from `Accept` as the key is, answered with `Vary: Accept`; AVIF,
/// which a client that takes it gets first, is refused to PHP.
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
    assert_eq!(avif.header("x-appwrite-unported-reason"), "previewCodec");
    cleanup("previews-auto");
}

/// What this port leaves to PHP: each refused with `general_not_implemented` and its reason,
/// nothing rendered or recorded.
#[utopia_async::test]
async fn the_rest_is_refused_to_php() {
    let (platform, db) = serving("previews-refused").await;
    for (file, query, reason) in [
        ("png", "width=10&height=20&gravity=auto", "previewAutogravity"),
        ("png", "borderWidth=2&borderColor=ff0000", "previewTransformation"),
        ("png", "borderRadius=4", "previewTransformation"),
        ("png", "opacity=0.5", "previewTransformation"),
        ("png", "rotation=90", "previewTransformation"),
        ("png", "background=00ff00", "previewTransformation"),
        ("png", "output=avif", "previewCodec"),
        ("png", "output=heic", "previewCodec"),
        ("text", "width=10", "previewLogo"),
        ("projectkey", "width=10", "projectKey"),
    ] {
        let answer = preview(&platform, file, query, &[ADA]).await;
        assert_eq!(answer.kind(), "general_not_implemented", "{file}?{query}");
        assert_eq!(answer.header("x-appwrite-unported-reason"), reason, "{file}?{query}");
    }
    settle().await;
    assert!(db.find("cache", Vec::new(), utopia_database::PermissionType::Read).await.unwrap().is_empty());
    cleanup("previews-refused");
}

/// PHP's own answers: invalid params, a damaged image and a missing file.
#[utopia_async::test]
async fn php_errors() {
    let (platform, _) = serving("previews-errors").await;
    let wide = preview(&platform, "png", "width=4001", &[ADA]).await;
    assert_eq!((wide.status, wide.kind().as_str()), (400, "general_argument_invalid"));
    let gravity = preview(&platform, "png", "gravity=middle", &[ADA]).await;
    assert_eq!((gravity.status, gravity.kind().as_str()), (400, "general_argument_invalid"));
    let broken = preview(&platform, "broken", "width=10", &[ADA]).await;
    assert_eq!((broken.status, broken.kind().as_str()), (400, "storage_file_type_unsupported"));
    let missing = preview(&platform, "nothing", "width=10", &[ADA]).await;
    assert_eq!((missing.status, missing.kind().as_str()), (404, "storage_file_not_found"));

    cleanup("previews-errors");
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
    assert_eq!(miss.header("cache-control"), "no-cache, no-store, must-revalidate, public, max-age=2592000");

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
    assert_eq!(auto_miss.header("cache-control"), "no-cache, no-store, must-revalidate, private, max-age=2592000");

    settle().await;
    let auto_hit = preview(&platform, "png", "width=32&output=auto", &[ADA, ("accept", "image/webp")]).await;
    assert_eq!(auto_hit.status, 200);
    assert_eq!(auto_hit.header("x-appwrite-cache"), "hit");
    assert_eq!(auto_hit.header("vary"), "Accept");
    assert_eq!(auto_hit.header("cache-control"), "private, max-age=15552000");

    cleanup(test);
}
