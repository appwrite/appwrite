//! A file whose key is wrapped by its project's key (`metadata.encryption` is
//! `{key, projectKey}`), from the vector PHP wrote
//! (`tests/resources/encryption/file-key-vectors.json`): download, view, a range and a preview
//! open it, and a key read anywhere but the file it was wrapped for does not open. PHP's reader is `Appwrite\Storage\Encryption::unwrap()`.
//!
//! On its own in this file: `_APP_OPENSSL_KEY_V3`, which wraps the project key, is read from
//! the environment once per process.

mod support;

use std::path::PathBuf;
use std::sync::Arc;

use appwrite_core::platform::Platform;
use serde_json::Value as Json;
use support::{ADA, Commands, OPENSSL_KEY, Raw, document, fake_redis, platform, pools, raw, remove_databases, seed};
use utopia_compression::{Algorithm, Gzip};
use utopia_database::{Attribute, Collection, Database, Document, Value};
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
    let path = dir.join(format!("{id}.png"));
    std::fs::write(&path, Cipher::new(key).unwrap().encrypt(plain, 0, true).unwrap()).unwrap();
    let metadata = serde_json::json!({ "encryption": envelope }).to_string();
    let fields = [
        ("bucketId", Value::from("public")),
        ("bucketInternalId", Value::from("1")),
        ("name", Value::from("photo.png")),
        ("path", Value::from(path.to_str().unwrap())),
        ("signature", Value::from("signature")),
        ("mimeType", Value::from("image/png")),
        ("sizeOriginal", Value::Int(plain.len() as i64)),
        ("sizeActual", Value::Int(plain.len() as i64)),
        ("chunksTotal", Value::Int(1)),
        ("chunksUploaded", Value::Int(1)),
        ("algorithm", Value::from("none")),
        ("openSSLCipher", Value::from(Cipher::NAME)),
        ("metadata", Value::from(metadata.as_str())),
    ];
    db.create_document("bucket_1", document(id, &[], &fields)).await.unwrap();
}

/// The platform's `projectKeys` rows, as `Project\Keys::create()` stores them.
async fn project_keys(platform: &Database, fixture: &Json) {
    let mut attributes: Vec<Attribute> = ["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion", "algorithm"]
        .into_iter()
        .map(|key| Attribute::string(key, 1024))
        .collect();
    attributes.push(Attribute::integer("version"));
    let definition =
        Collection::create("projectKeys", "projectKeys", attributes, vec![], None, false, Default::default());
    platform.create_collection(definition.unwrap()).await.unwrap();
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
/// copied to `copied`, a file it was not wrapped for. `nulled` has a key the master key opens, and a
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
    assert_eq!((text(vector, "projectInternalId"), text(vector, "bucketInternalId")), ("1".into(), "1".into()));
    let key = hex::decode(text(vector, "fileKey")).unwrap();
    let dir = directory(test);
    put(&db, &dir, &text(vector, "fileId"), &key, &vector["envelope"], &image()).await;
    put(&db, &dir, "copied", &key, &vector["envelope"], &image()).await;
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
    std::fs::write(directory(test).join("projectkey.png"), stored).unwrap();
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

/// `Encryption::unwrap()` binds the key to its file: an envelope copied to another file does not open.
#[utopia_async::test]
async fn a_project_key_envelope_copied_to_another_file_does_not_open() {
    let (platform, _) = serving("project-key-copied").await;
    for action in ["download", "view", "preview"] {
        let answer = get(&platform, &format!("{FILES}/copied/{action}")).await;
        assert_eq!(answer.status, 500, "{action}");
        let body: Json = serde_json::from_slice(&answer.body).unwrap();
        assert_eq!(body["type"], "general_server_error", "{action}");
    }
    cleanup("project-key-copied");
}

/// `Encryption::cipher()`: a `projectKey` field, null included, never falls back to the master key.
#[utopia_async::test]
async fn a_null_project_key_does_not_open_with_the_master_key() {
    let (platform, _) = serving("project-key-nulled").await;
    for action in ["download", "view", "preview"] {
        let answer = get(&platform, &format!("{FILES}/nulled/{action}")).await;
        assert_eq!(answer.status, 500, "{action}");
        let body: Json = serde_json::from_slice(&answer.body).unwrap();
        assert_eq!(body["type"], "general_server_error", "{action}");
    }
    cleanup("project-key-nulled");
}
