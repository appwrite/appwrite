//! A file whose key is wrapped by its project's key (`metadata.encryption` is
//! `{key, projectKey}`), from the vector PHP wrote
//! (`tests/resources/encryption/file-key-vectors.json`) and as an upload stores it: download, view, a range and a preview
//! open it, a chunked upload resumes under it, and the envelope opens for any file of its project
//! and in no other project. PHP's reader is `Appwrite\Storage\Encryption::unwrap()`.
//!
//! On its own in this file: `_APP_OPENSSL_KEY_V3`, which wraps the project key, is read from
//! the environment once per process.

mod support;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use appwrite_core::config::Config;
use appwrite_core::database::Connections;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{Hooks, Platform};
use appwrite_core::queue::Publisher;
use serde_json::Value as Json;
use support::{
    ADA, Arguments, Commands, OPENSSL_KEY, Raw, document, fake_redis, key, platform, platform_cloud, platform_with,
    pools, raw, recording_redis, remove_databases, seed, send_multipart,
};
use utopia_compression::{Algorithm, Gzip};
use utopia_database::database::Hook;
use utopia_database::datetime::Timestamp;
use utopia_database::hook::Transform;
use utopia_database::value::list;
use utopia_database::{Attribute, Collection, Database, Document, Event, Value};
use utopia_image::{Canvas, Limits, OutputFormat};
use utopia_storage::Cipher;

const FIXTURE: &str = include_str!("../../../../tests/resources/encryption/file-key-vectors.json");

const FILES: &str = "/v1/storage/buckets/public/files";

fn fixture() -> Json {
    serde_json::from_str(FIXTURE).unwrap()
}

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().unwrap_or_else(|| panic!("the fixture has no {key}")).to_owned()
}

fn directory(test: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("appwrite-storage-keys-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

/// A 64×48 PNG: viewable, downloadable and previewable.
fn image() -> Vec<u8> {
    Canvas::blank(64, 48, "#d94f30", Limits::default()).unwrap().encode(OutputFormat::Png, Some(90)).unwrap()
}

/// File `id` of bucket `public` (`bucket_1`): `plain` encrypted with `key`, its envelope `envelope`.
async fn put(db: &Database, dir: &std::path::Path, id: &str, key: &[u8], envelope: &Json, plain: &[u8]) {
    let stored = Cipher::new(key).unwrap().encrypt(plain, 0, true).unwrap();
    put_stored(db, dir, ("public", "1"), id, envelope, &stored, plain.len()).await;
}

/// File `id` of `bucket` (its id and sequence): the `stored` bytes of `size` plain ones, its envelope `envelope`.
async fn put_stored(
    db: &Database,
    dir: &std::path::Path,
    (bucket, sequence): (&str, &str),
    id: &str,
    envelope: &Json,
    stored: &[u8],
    size: usize,
) {
    let path = dir.join(format!("{bucket}-{id}.png"));
    std::fs::write(&path, stored).unwrap();
    let metadata = serde_json::json!({ "encryption": envelope }).to_string();
    let fields = [
        ("bucketId", Value::from(bucket)),
        ("bucketInternalId", Value::from(sequence)),
        ("name", Value::from("photo.png")),
        ("path", Value::from(path.to_str().unwrap())),
        ("signature", Value::from("signature")),
        ("mimeType", Value::from("image/png")),
        ("sizeOriginal", Value::Int(size as i64)),
        ("sizeActual", Value::Int(size as i64)),
        ("chunksTotal", Value::Int(1)),
        ("chunksUploaded", Value::Int(1)),
        ("algorithm", Value::from("none")),
        ("openSSLCipher", Value::from(Cipher::NAME)),
        ("metadata", Value::from(metadata.as_str())),
    ];
    db.create_document(&format!("bucket_{sequence}"), document(id, &[], &fields)).await.unwrap();
}

/// The platform's `projectKeys` rows, as `Project\Keys::create()` stores them.
async fn project_keys(platform: &Database, fixture: &Json) {
    for row in fixture["projectKeys"].as_array().unwrap() {
        let mut document = Document::default();
        document.put("$id", Value::from(format!("{}-{}", text(row, "projectInternalId"), row["version"]).as_str()));
        document.put("version", Value::Int(row["version"].as_i64().unwrap()));
        for key in ["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion"] {
            document.put(key, Value::from(text(row, key).as_str()));
        }
        document.put("algorithm", Value::from("aes-256-gcm"));
        platform.authorization().skip(platform.create_document("projectKeys", document)).await.unwrap();
    }
}

/// The project's `cache` collection, which a preview records its render in.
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

/// A platform over `test`'s databases, with the vector's file at `projectkey` and its envelope
/// copied to `copied`, another file of the project. `foreign` names project 2's key, `truncated` has a
/// key one byte short, and `nulled` has a key the master key opens, and a
/// null `projectKey`.
async fn serving(test: &str) -> (Platform, Database) {
    let fixture = fixture();
    // SAFETY: set before anything in this process reads the environment's keys.
    unsafe {
        std::env::set_var(text(&fixture["masterKey"], "variable"), text(&fixture["masterKey"], "value"));
        std::env::set_var("_APP_RUST_STORAGE_CACHE", directory(&format!("{test}-cache")));
    }
    let pools = pools(test).await;
    let (platform_db, db) = seed(&pools).await;
    project_keys(&platform_db, &fixture).await;
    cache_collection(&db).await;
    let vector = &fixture["vectors"][0];
    assert_eq!(text(vector, "projectInternalId"), "1");
    let key = hex::decode(text(vector, "fileKey")).unwrap();
    let dir = directory(test);
    put(&db, &dir, &text(vector, "fileId"), &key, &vector["envelope"], &image()).await;
    put(&db, &dir, "copied", &key, &vector["envelope"], &image()).await;
    let foreign = serde_json::json!({ "key": vector["envelope"]["key"], "projectKey": "2:1" });
    put(&db, &dir, "foreign", &key, &foreign, &image()).await;
    let rejects = fixture["rejects"].as_array().unwrap();
    let truncated = rejects.iter().find(|reject| reject["name"] == "a truncated key").unwrap();
    put(&db, &dir, "truncated", &key, &truncated["envelope"], &image()).await;
    let wrapped = php_std::encoding::base64_encode(&Cipher::new(&key).unwrap().wrap(OPENSSL_KEY.as_bytes()).unwrap());
    let envelope = serde_json::json!({ "key": wrapped, "version": "1", "projectKey": null });
    put(&db, &dir, "nulled", &key, &envelope, &image()).await;
    (platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await, db)
}

fn cleanup(test: &str) {
    remove_databases(test);
    let _ = std::fs::remove_dir_all(directory(test));
    let _ = std::fs::remove_dir_all(directory(&format!("{test}-cache")));
}

async fn get(platform: &Platform, target: &str) -> Raw {
    raw(platform, "GET", target, &[ADA]).await
}

#[utopia_async::test]
async fn project_key_files_are_served() {
    let (platform, _) = serving("project-key-served").await;
    let plain = image();
    for action in ["download", "view"] {
        let answer = get(&platform, &format!("{FILES}/projectkey/{action}")).await;
        assert_eq!(answer.status, 200, "{action}: {}", String::from_utf8_lossy(&answer.body));
        assert_eq!(answer.body, plain, "{action}");
    }

    let ranged = raw(&platform, "GET", &format!("{FILES}/projectkey/download"), &[ADA, ("range", "bytes=8-23")]).await;
    assert_eq!(ranged.status, 206);
    assert_eq!(ranged.body, plain[8..24]);

    let preview = get(&platform, &format!("{FILES}/projectkey/preview?width=32&output=png")).await;
    assert_eq!(preview.status, 200, "{}", String::from_utf8_lossy(&preview.body));
    assert_eq!(utopia_image::Format::detect(&preview.body).ok(), Some(utopia_image::Format::Png));
    cleanup("project-key-served");
}

/// A compressed file is decrypted whole, then decompressed.
#[utopia_async::test]
async fn compressed_project_key_files_are_served() {
    let test = "project-key-compressed";
    let (platform, db) = serving(test).await;
    let plain = image();
    let key = hex::decode(text(&fixture()["vectors"][0], "fileKey")).unwrap();
    let stored = Cipher::new(&key).unwrap().encrypt(&Gzip::new().compress(&plain).unwrap(), 0, true).unwrap();
    std::fs::write(directory(test).join("public-projectkey.png"), stored).unwrap();
    let mut patch = Document::empty();
    patch.put("algorithm", Value::from("gzip"));
    db.update_document("bucket_1", "projectkey", patch).await.unwrap();

    let answer = get(&platform, &format!("{FILES}/projectkey/download")).await;
    assert_eq!(answer.status, 200, "{}", String::from_utf8_lossy(&answer.body));
    assert_eq!(answer.body, plain);
    let ranged = raw(&platform, "GET", &format!("{FILES}/projectkey/view"), &[ADA, ("range", "bytes=8-23")]).await;
    assert_eq!((ranged.status, &ranged.body[..]), (206, &plain[8..24]));
    cleanup(test);
}

/// The content PHP encrypted, under the key PHP wrapped, reads back.
#[utopia_async::test]
async fn a_file_php_wrote_under_a_project_key_reads_back() {
    let test = "project-key-php";
    let (platform, db) = serving(test).await;
    for vector in fixture()["vectors"].as_array().unwrap() {
        let stored = php_std::encoding::base64_decode(text(vector, "stored").as_bytes(), true).unwrap();
        let (id, content) = (format!("php-{}", text(vector, "fileId")), text(vector, "content"));
        put_stored(&db, &directory(test), ("public", "1"), &id, &vector["envelope"], &stored, content.len()).await;
        let answer = get(&platform, &format!("{FILES}/{id}/download")).await;
        assert_eq!(answer.status, 200, "{id}: {}", String::from_utf8_lossy(&answer.body));
        assert_eq!(answer.body, content.as_bytes(), "{id}");
    }
    cleanup(test);
}

/// `Encryption::unwrap()` binds the key to its project only: the envelope opens for another file, and in
/// another bucket.
#[utopia_async::test]
async fn a_project_key_envelope_opens_for_any_file_of_its_project() {
    let test = "project-key-copied";
    let (platform, db) = serving(test).await;
    let plain = image();
    let bucket = support::bucket(&db, "other", vec!["read(\"any\")".to_owned()], true, false).await;
    let vector = &fixture()["vectors"][0];
    let stored = Cipher::new(&hex::decode(text(vector, "fileKey")).unwrap()).unwrap().encrypt(&plain, 0, true).unwrap();
    let sequence = bucket.trim_start_matches("bucket_");
    let id = text(vector, "fileId");
    put_stored(&db, &directory(test), ("other", sequence), &id, &vector["envelope"], &stored, plain.len()).await;

    for file in [format!("{FILES}/copied"), format!("/v1/storage/buckets/other/files/{id}")] {
        for action in ["download", "view"] {
            let answer = get(&platform, &format!("{file}/{action}")).await;
            assert_eq!(answer.status, 200, "{file}/{action}: {}", String::from_utf8_lossy(&answer.body));
            assert_eq!(answer.body, plain, "{file}/{action}");
        }
        assert_eq!(get(&platform, &format!("{file}/preview?width=32")).await.status, 200, "{file}/preview");
    }
    cleanup(test);
}

/// `Encryption::cipher()`: another project's key and a malformed envelope are errors, and a `projectKey`
/// field, null included, never falls back to the master key.
#[utopia_async::test]
async fn an_envelope_that_does_not_open_is_a_server_error() {
    let (platform, _) = serving("project-key-refused").await;
    for file in ["foreign", "truncated", "nulled"] {
        for action in ["download", "view", "preview"] {
            let answer = get(&platform, &format!("{FILES}/{file}/{action}")).await;
            assert_eq!(answer.status, 500, "{file}/{action}");
            let body: Json = serde_json::from_slice(&answer.body).unwrap();
            assert_eq!(body["type"], "general_server_error", "{file}/{action}");
        }
    }
    cleanup("project-key-refused");
}

/// `Files/Create.php`'s chunk size: every chunk but the last.
const CHUNK: usize = 5 * 1024 * 1024;

/// A chunked upload whose first chunk was stored under the vector's envelope, as a writer that
/// wraps file keys with the project key leaves it, resumes: the next chunk is encrypted with the
/// file key the envelope opens to, and the joined file reads back whole.
#[utopia_async::test]
async fn a_chunked_upload_resumes_under_a_project_key_envelope() {
    let test = "project-key-resumed";
    let fixture = fixture();
    // SAFETY: set before anything in this process reads them.
    unsafe {
        std::env::set_var(text(&fixture["masterKey"], "variable"), text(&fixture["masterKey"], "value"));
        std::env::set_var("_APP_RUST_STORAGE_UPLOADS", directory("uploads"));
        std::env::set_var("_APP_STORAGE_LIMIT", "5368709120");
    }
    let pools = pools(test).await;
    let (platform_db, db) = seed(&pools).await;
    project_keys(&platform_db, &fixture).await;
    let mut bucket = Document::empty();
    bucket.put("allowedFileExtensions", list(std::iter::empty::<Value>()));
    bucket.put("encryption", Value::Bool(true));
    bucket.put("compression", Value::from("none"));
    db.update_document("buckets", "public", bucket).await.unwrap();
    let app = platform_cloud(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default())).await;
    let write = key(&["files.write"]);
    let read = key(&["files.read"]);

    let vector = &fixture["vectors"][0];
    let id = text(vector, "fileId");
    let first = vec![b'A'; CHUNK];
    let last = b"the last chunk".to_vec();
    let total = first.len() + last.len();
    let range = format!("bytes 0-{}/{total}", CHUNK - 1);
    let part = send_multipart(
        &app,
        FILES,
        &[("x-appwrite-key", &write), ("content-range", &range)],
        &[("fileId", &id)],
        Some(("file", "photo.bin", "application/octet-stream", &first)),
    )
    .await;
    assert_eq!(part.status, 201, "{:?}", part.body);

    // The first chunk as stored under the vector's envelope: its part sealed with the file key.
    let file = db.get_document("bucket_1", &id, Vec::new(), false).await.unwrap();
    let path = PathBuf::from(file.string_or_empty("path"));
    let parts = path.parent().unwrap().join(format!("tmp_{}", path.file_name().unwrap().to_str().unwrap()));
    let stored = std::fs::read_dir(&parts).unwrap().map(|entry| entry.unwrap().path()).collect::<Vec<_>>();
    assert_eq!(stored.len(), 1, "{stored:?}");
    let file_key = Cipher::new(&hex::decode(text(vector, "fileKey")).unwrap()).unwrap();
    std::fs::write(&stored[0], file_key.encrypt(&first, 0, false).unwrap()).unwrap();
    let mut metadata: Json = match file.json("metadata") {
        Some(Json::String(text)) => serde_json::from_str(&text).unwrap(),
        Some(json) => json,
        None => Json::Null,
    };
    // A new upload's key is wrapped by the project's key.
    assert_eq!(metadata["encryption"]["projectKey"], "1:1");
    assert_ne!(metadata["encryption"], vector["envelope"]);
    metadata["encryption"] = vector["envelope"].clone();
    let mut patch = Document::empty();
    patch.put("metadata", Value::from(metadata.to_string().as_str()));
    db.update_document("bucket_1", &id, patch).await.unwrap();

    let range = format!("bytes {CHUNK}-{}/{total}", total - 1);
    let done = send_multipart(
        &app,
        FILES,
        &[("x-appwrite-key", &write), ("content-range", &range), ("x-appwrite-id", &id)],
        &[("fileId", "unique()")],
        Some(("file", "photo.bin", "application/octet-stream", &last)),
    )
    .await;
    assert_eq!(done.status, 201, "{:?}", done.body);
    assert_eq!(done.body["chunksUploaded"], 2);

    let downloaded = raw(&app, "GET", &format!("{FILES}/{id}/download"), &[("x-appwrite-key", &read)]).await;
    assert_eq!(downloaded.status, 200);
    assert_eq!(downloaded.body.len(), total);
    assert!(downloaded.body[..CHUNK] == first[..] && downloaded.body[CHUNK..] == last[..]);
    // The envelope is kept as it was: the file key stays wrapped by the project key.
    let file = db.get_document("bucket_1", &id, Vec::new(), false).await.unwrap();
    let metadata: Json = match file.json("metadata") {
        Some(Json::String(text)) => serde_json::from_str(&text).unwrap(),
        Some(json) => json,
        None => Json::Null,
    };
    assert_eq!(metadata["encryption"], vector["envelope"]);

    remove_databases(test);
}

/// An unfinished upload whose key does not open fails before anything is written: the stored part and
/// the row stay as they were, and the lock is released for the next try.
#[utopia_async::test]
async fn a_chunk_under_a_key_that_does_not_open_writes_nothing() {
    let test = "project-key-unopened";
    let fixture = fixture();
    // SAFETY: set before anything in this process reads them.
    unsafe {
        std::env::set_var(text(&fixture["masterKey"], "variable"), text(&fixture["masterKey"], "value"));
        std::env::set_var("_APP_STORAGE_LIMIT", "5368709120");
    }
    let pools = pools(test).await;
    let (platform_db, db) = seed(&pools).await;
    project_keys(&platform_db, &fixture).await;
    let mut bucket = Document::empty();
    bucket.put("allowedFileExtensions", list(std::iter::empty::<Value>()));
    db.update_document("buckets", "public", bucket).await.unwrap();
    let commands = Commands::default();
    let redis = recording_redis(commands.clone(), Arguments::default());
    let app = platform(&pools, Arc::new(utopia_cache::Memory::new()), redis, None).await;
    let write = key(&["files.write"]);

    let vector = &fixture["vectors"][0];
    let sealed = text(&vector["envelope"], "key");
    let file_key = Cipher::new(&hex::decode(text(vector, "fileKey")).unwrap()).unwrap();
    let wrapped = php_std::encoding::base64_encode(&file_key.wrap(OPENSSL_KEY.as_bytes()).unwrap());
    let id = text(vector, "fileId");
    let dir = directory(test);
    let path = dir.join(format!("{id}.bin"));
    let parts = dir.join(format!("tmp_{id}.bin"));
    std::fs::create_dir_all(&parts).unwrap();
    let part = parts.join(format!("{id}.part.1"));
    std::fs::write(&part, b"first chunk").unwrap();

    let cases = [
        ("missing", serde_json::json!({ "key": sealed, "projectKey": "1:2" })),
        ("another project's", serde_json::json!({ "key": sealed, "projectKey": "2:1" })),
        ("wrong", serde_json::json!({ "key": wrapped, "projectKey": "1:1" })),
        ("null", serde_json::json!({ "key": wrapped, "projectKey": null })),
    ];
    let tries = cases.len();
    for (name, envelope) in cases {
        let metadata = serde_json::json!({ "encryption": envelope }).to_string();
        let fields = [
            ("bucketId", Value::from("public")),
            ("bucketInternalId", Value::from("1")),
            ("name", Value::from("photo.bin")),
            ("path", Value::from(path.to_str().unwrap())),
            ("sizeOriginal", Value::Int(CHUNK as i64 + 4)),
            ("chunksTotal", Value::Int(2)),
            ("chunksUploaded", Value::Int(1)),
            ("algorithm", Value::from("none")),
            ("metadata", Value::from(metadata.as_str())),
        ];
        db.create_document("bucket_1", document(&id, &[], &fields)).await.unwrap();
        let before = db.get_document("bucket_1", &id, Vec::new(), false).await.unwrap();

        let range = format!("bytes {CHUNK}-{}/{}", CHUNK + 3, CHUNK + 4);
        let answer = send_multipart(
            &app,
            FILES,
            &[("x-appwrite-key", &write), ("content-range", &range), ("x-appwrite-id", &id)],
            &[("fileId", "unique()")],
            Some(("file", "photo.bin", "application/octet-stream", b"tail")),
        )
        .await;
        assert_eq!((answer.status, answer.kind()), (500, "general_server_error"), "{name}: {:?}", answer.body);

        let after = db.get_document("bucket_1", &id, Vec::new(), false).await.unwrap();
        for field in ["$updatedAt", "chunksUploaded", "metadata", "openSSLCipher"] {
            assert_eq!(after.raw(field), before.raw(field), "{name}: {field}");
        }
        assert_eq!(std::fs::read(&part).unwrap(), b"first chunk", "{name}");
        assert_eq!(std::fs::read_dir(&parts).unwrap().count(), 1, "{name}");
        assert!(!path.exists(), "{name}");
        db.delete_document("bucket_1", &id).await.unwrap();
    }
    let commands = commands.lock().unwrap();
    let lock = format!("SET storage:file:p1:public:{id}");
    // Each try takes the lock and releases it before the next one takes it.
    let tried: Vec<&[String]> = commands.split(|command| *command == lock).skip(1).collect();
    assert_eq!(tried.len(), tries, "{commands:?}");
    assert!(tried.iter().all(|after| after.iter().any(|command| command.contains("\"del\""))), "{commands:?}");
    drop(commands);
    cleanup(test);
}

/// `metadata` of file `id` of bucket `public`.
async fn metadata(db: &Database, id: &str) -> Json {
    let file = db.get_document("bucket_1", id, Vec::new(), false).await.unwrap();
    match file.json("metadata") {
        Some(Json::String(text)) => serde_json::from_str(&text).unwrap(),
        Some(json) => json,
        None => Json::Null,
    }
}

/// A platform whose `public` bucket takes any file, encrypted unless `encryption` is off, and stores
/// uploads in its own directory. Project `p1` is at key version `version`, and has key 1 when `keyed`.
async fn uploading(test: &str, version: i64, keyed: bool, encryption: bool) -> (Platform, Database, Database) {
    let (pools, platform_db, db) = uploads(test, version, keyed, encryption).await;
    let app = platform_cloud(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default())).await;
    (app, platform_db, db)
}

/// The databases of [`uploading`].
async fn uploads(
    test: &str,
    version: i64,
    keyed: bool,
    encryption: bool,
) -> (HashMap<String, Connections>, Database, Database) {
    let fixture = fixture();
    // SAFETY: set before anything in this process reads them.
    unsafe {
        std::env::set_var(text(&fixture["masterKey"], "variable"), text(&fixture["masterKey"], "value"));
        std::env::set_var("_APP_RUST_STORAGE_UPLOADS", directory("uploads"));
        std::env::set_var("_APP_STORAGE_LIMIT", "5368709120");
    }
    let pools = pools(test).await;
    let (platform_db, db) = seed(&pools).await;
    cache_collection(&db).await;
    if keyed {
        project_keys(&platform_db, &fixture).await;
    }
    set(&platform_db, "projects", "p1", &[("encryptionKeyVersion", Value::Int(version))]).await;
    let fields = [
        ("allowedFileExtensions", list(std::iter::empty::<Value>())),
        ("encryption", Value::Bool(encryption)),
        ("compression", Value::from("none")),
    ];
    set(&db, "buckets", "public", &fields).await;
    (pools, platform_db, db)
}

async fn set(db: &Database, collection: &str, id: &str, fields: &[(&str, Value)]) {
    let mut patch = Document::empty();
    for (field, value) in fields {
        patch.put(*field, value.clone());
    }
    db.update_document(collection, id, patch).await.unwrap();
}

/// Updates bucket `public` as a client does, so the platform's cached copy goes too.
async fn update_bucket(app: &Platform, fields: &Json) {
    let write = key(&["buckets.write"]);
    let headers = [("x-appwrite-key", write.as_str())];
    let answer = support::send_json(app, "PUT", "/v1/storage/buckets/public", &headers, fields).await;
    assert_eq!(answer.status, 200, "{:?}", answer.body);
}

/// What the tests' uploads directory holds under a name starting with `id`.
fn stored(id: &str) -> Vec<PathBuf> {
    let (mut found, mut directories) = (Vec::new(), vec![directory("uploads")]);
    while let Some(next) = directories.pop() {
        for path in std::fs::read_dir(next).unwrap().map(|entry| entry.unwrap().path()) {
            let name = path.file_name().unwrap().to_str().unwrap();
            if name.starts_with(id) || name.starts_with(&format!("tmp_{id}")) {
                found.push(path);
            } else if path.is_dir() {
                directories.push(path);
            }
        }
    }
    found
}

/// Sends `bytes` of file `id` as the bytes from `start` of `total`, or whole without a `range`.
async fn upload(app: &Platform, id: &str, name: &str, bytes: &[u8], range: Option<(usize, usize)>) -> support::Answer {
    let write = key(&["files.write"]);
    let range = range.map(|(start, total)| format!("bytes {start}-{}/{total}", start + bytes.len() - 1));
    let mut headers = vec![("x-appwrite-key", write.as_str())];
    if let Some(range) = &range {
        headers.push(("content-range", range));
        headers.push(("x-appwrite-id", id));
    }
    let file = Some(("file", name, "application/octet-stream", bytes));
    send_multipart(app, FILES, &headers, &[("fileId", id)], file).await
}

async fn download(app: &Platform, id: &str) -> Raw {
    raw(app, "GET", &format!("{FILES}/{id}/download"), &[("x-appwrite-key", &key(&["files.read"]))]).await
}

fn assert_wrapped_by_the_project_key(envelope: &Json) {
    let envelope = envelope.as_object().unwrap();
    assert_eq!(envelope.keys().map(String::as_str).collect::<Vec<_>>(), ["key", "projectKey"]);
    assert_eq!(envelope["projectKey"], "1:1");
    let key = php_std::encoding::base64_decode(envelope["key"].as_str().unwrap().as_bytes(), true).unwrap();
    assert_eq!(key.len(), 12 + 32 + 16);
}

/// `Encryption::create()`: an upload stores `{key, projectKey}` and no server key version, and the file is served.
#[utopia_async::test]
async fn an_upload_is_stored_under_the_project_key() {
    let test = "project-key-upload";
    let (app, _, db) = uploading(test, 1, true, true).await;
    let plain = image();
    for (id, compression) in [("whole", "none"), ("compressed", "gzip")] {
        update_bucket(&app, &serde_json::json!({ "name": "Public", "compression": compression })).await;
        let created = upload(&app, id, "photo.png", &plain, None).await;
        assert_eq!(created.status, 201, "{id}: {:?}", created.body);
        assert_eq!(created.body["compression"], compression);

        assert_wrapped_by_the_project_key(&metadata(&db, id).await["encryption"]);
        let file = db.get_document("bucket_1", id, Vec::new(), false).await.unwrap();
        assert_eq!(file.string_or_empty("openSSLCipher"), Cipher::NAME, "{id}");
        assert_eq!(file.string_or_empty("openSSLVersion"), "", "{id}");
        assert!(!std::fs::read(file.string_or_empty("path")).unwrap().windows(8).any(|bytes| bytes == &plain[..8]));

        assert_eq!(download(&app, id).await.body, plain, "{id}");
        let preview = get(&app, &format!("{FILES}/{id}/preview?width=32&output=png")).await;
        assert_eq!(preview.status, 200, "{id}: {}", String::from_utf8_lossy(&preview.body));
    }
    assert_ne!(metadata(&db, "whole").await["encryption"], metadata(&db, "compressed").await["encryption"]);
    remove_databases(test);
}

/// The statements run on the platform database.
#[derive(Default)]
struct Statements(Mutex<Vec<String>>);

impl Statements {
    /// Those on the `projects` table since the last call.
    fn projects(&self) -> Vec<String> {
        let statements = std::mem::take(&mut *self.0.lock().unwrap());
        statements.into_iter().filter(|statement| statement.contains("_console_projects")).collect()
    }
}

impl Transform for Statements {
    fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
        self.0.lock().unwrap().push(query.clone());
        Ok(query)
    }
}

struct Recorded(Arc<Statements>);

impl Hooks for Recorded {
    fn platform_hooks(&self, _config: &Config, _publisher: &Publisher) -> Vec<Hook> {
        vec![Hook::transform(self.0.clone())]
    }
}

/// A new file's key takes its version from the project the request read, and a resumed upload and a download take
/// theirs from the envelope: once the project is cached, none reads the `projects` table.
#[utopia_async::test]
async fn an_upload_reads_no_projects_row_for_the_key_version() {
    let test = "project-key-statements";
    let (pools, platform_db, db) = uploads(test, 1, true, true).await;
    // Accessed today, so no request stamps it.
    set(&platform_db, "projects", "p1", &[("accessedAt", Timestamp::now().into())]).await;
    let statements = Arc::new(Statements::default());
    let hooks = Arc::new(Recorded(statements.clone()));
    let cache = Arc::new(utopia_cache::Memory::new());
    let app = platform_with(&pools, cache, fake_redis(Commands::default()), None, hooks).await;

    // The first request records the onboarding stages, which drops the cached project: the second caches it.
    for id in ["first", "second"] {
        let answer = upload(&app, id, "photo.bin", b"first", None).await;
        assert_eq!(answer.status, 201, "{id}: {:?}", answer.body);
        support::settle().await;
    }
    assert_ne!(statements.projects(), Vec::<String>::new(), "the project itself is read");

    let (start, end) = (vec![b'A'; CHUNK], b"the last chunk".to_vec());
    let total = start.len() + end.len();
    for (id, bytes, range) in
        [("whole", &end, None), ("chunked", &start, Some((0, total))), ("chunked", &end, Some((CHUNK, total)))]
    {
        let answer = upload(&app, id, "photo.bin", bytes, range).await;
        assert_eq!(answer.status, 201, "{id}: {:?}", answer.body);
        assert_wrapped_by_the_project_key(&metadata(&db, id).await["encryption"]);
        support::settle().await;
        assert_eq!(statements.projects(), Vec::<String>::new(), "{id} {range:?}");
    }
    assert_eq!(download(&app, "whole").await.body, end);
    support::settle().await;
    assert_eq!(statements.projects(), Vec::<String>::new(), "download");
    remove_databases(test);
}

/// Every chunk is sealed under the envelope the first one stored, a server key's too, which needs no project key.
#[utopia_async::test]
async fn a_resumed_upload_keeps_its_envelope() {
    let test = "project-key-kept";
    let (app, platform_db, db) = uploading(test, 1, true, true).await;
    let (first, last) = (vec![b'A'; CHUNK], b"the last chunk".to_vec());
    let total = first.len() + last.len();
    for id in ["project", "server"] {
        let part = upload(&app, id, "photo.bin", &first, Some((0, total))).await;
        assert_eq!(part.status, 201, "{id}: {:?}", part.body);
        let mut started = metadata(&db, id).await;
        assert_wrapped_by_the_project_key(&started["encryption"]);
        if id == "server" {
            // As an older server left it: the part and the envelope under a server key.
            let cipher = Cipher::generate();
            let file = db.get_document("bucket_1", id, Vec::new(), false).await.unwrap();
            let path = PathBuf::from(file.string_or_empty("path"));
            let parts = path.parent().unwrap().join(format!("tmp_{}", path.file_name().unwrap().to_str().unwrap()));
            let part = std::fs::read_dir(parts).unwrap().next().unwrap().unwrap().path();
            std::fs::write(part, cipher.encrypt(&first, 0, false).unwrap()).unwrap();
            let wrapped = php_std::encoding::base64_encode(&cipher.wrap(OPENSSL_KEY.as_bytes()).unwrap());
            started["encryption"] = serde_json::json!({ "key": wrapped, "version": "1" });
            set(&db, "bucket_1", id, &[("metadata", Value::from(started.to_string().as_str()))]).await;
            set(&platform_db, "projects", "p1", &[("encryptionKeyVersion", Value::Int(0))]).await;
        }
        let done = upload(&app, id, "photo.bin", &last, Some((CHUNK, total))).await;
        assert_eq!(done.status, 201, "{id}: {:?}", done.body);
        assert_eq!(metadata(&db, id).await["encryption"], started["encryption"], "{id}");
        let downloaded = download(&app, id).await;
        assert!(downloaded.body[..CHUNK] == first[..] && downloaded.body[CHUNK..] == last[..], "{id}");
    }
    remove_databases(test);
}

/// An upload for a project at version 0, or whose key row is missing, is refused with nothing stored and
/// no key made.
#[utopia_async::test]
async fn an_upload_without_a_project_key_stores_nothing() {
    for (test, version) in [("project-key-none", 0), ("project-key-lost", 1)] {
        let (app, platform_db, db) = uploading(test, version, false, true).await;
        for range in [None, Some((0, CHUNK + 4))] {
            let bytes = vec![b'A'; CHUNK];
            let refused = upload(&app, "refused", "photo.bin", &bytes, range).await;
            assert_eq!((refused.status, refused.kind()), (500, "general_server_error"), "{test}: {:?}", refused.body);
            assert!(db.get_document("bucket_1", "refused", Vec::new(), false).await.unwrap().is_empty(), "{test}");
            assert_eq!(stored("refused"), Vec::<PathBuf>::new(), "{test}");
        }
        assert!(platform_db.get_document("projectKeys", "1-1", Vec::new(), false).await.unwrap().is_empty());
        remove_databases(test);
    }
}

/// An upload begun in an unencrypted bucket that is encrypted before its last chunk gets its key then.
/// Refused without one, it can be finished once the project has its key.
#[utopia_async::test]
async fn an_upload_encrypted_on_completion_waits_for_the_project_key() {
    let test = "project-key-late";
    let (app, platform_db, db) = uploading(test, 0, false, false).await;
    let (first, last) = (vec![b'A'; CHUNK], b"the last chunk".to_vec());
    let total = first.len() + last.len();
    let part = upload(&app, "late", "photo.bin", &first, Some((0, total))).await;
    assert_eq!(part.status, 201, "{:?}", part.body);
    update_bucket(&app, &serde_json::json!({ "name": "Public", "encryption": true })).await;

    let refused = upload(&app, "late", "photo.bin", &last, Some((CHUNK, total))).await;
    assert_eq!((refused.status, refused.kind()), (500, "general_server_error"), "{:?}", refused.body);

    project_keys(&platform_db, &fixture()).await;
    set(&platform_db, "projects", "p1", &[("encryptionKeyVersion", Value::Int(1))]).await;
    let done = upload(&app, "late", "photo.bin", &last, Some((CHUNK, total))).await;
    assert_eq!(done.status, 201, "{:?}", done.body);
    assert_wrapped_by_the_project_key(&metadata(&db, "late").await["encryption"]);
    let downloaded = download(&app, "late").await;
    assert!(downloaded.body[..CHUNK] == first[..] && downloaded.body[CHUNK..] == last[..]);
    remove_databases(test);
}

/// The console's files keep the server key, as in PHP, even once the console has a key.
#[utopia_async::test]
async fn the_consoles_files_keep_the_server_key() {
    let test = "project-key-console";
    let (app, platform_db, _) = uploading(test, 1, true, true).await;
    support::collections(&platform_db).await;
    let open = vec!["create(\"any\")".to_owned(), "read(\"any\")".to_owned()];
    let bucket = support::bucket(&platform_db, "default", open, true, false).await;
    let console = [("x-appwrite-project", "console")];
    let file = Some(("file", "photo.png", "image/png", &image()[..]));
    let target = "/v1/storage/buckets/default/files";
    let created = send_multipart(&app, target, &console, &[("fileId", "console")], file).await;
    assert_eq!(created.status, 201, "{:?}", created.body);

    let stored = platform_db.get_document(&bucket, "console", Vec::new(), false).await.unwrap();
    let stored: Json = match stored.json("metadata") {
        Some(Json::String(text)) => serde_json::from_str(&text).unwrap(),
        Some(json) => json,
        None => Json::Null,
    };
    assert_eq!(stored["encryption"]["version"], "1");
    assert_eq!(stored["encryption"].get("projectKey"), None);
    let downloaded = raw(&app, "GET", &format!("{target}/console/download"), &console).await;
    assert_eq!(downloaded.body, image());
    remove_databases(test);
}
