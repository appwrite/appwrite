//! `GET .../files/:fileId/download` and `GET .../files/:fileId/view` as their
//! callers see them, over files on the local device: plain, compressed
//! (gzip, zstd), encrypted (the AES-128-GCM envelope and segmented), both,
//! and larger than `APP_STORAGE_READ_BUFFER`, so streamed. Each test names
//! the PHP it mirrors, under
//! `src/Appwrite/Platform/Modules/Storage/Http/Buckets/Files/{Download,View}/Get.php`.

mod support;

use std::path::PathBuf;
use std::sync::Arc;

use appwrite_core::platform::Platform;
use appwrite_core::shadow::Shadow;
use base64::Engine;
use support::{
    ADA, Arguments, Commands, OPENSSL_KEY, Raw, bearer, document, fake_redis, key, messages, platform, pools, raw,
    readers, recording_redis, remove_databases, seed, settle,
};
use utopia_compression::{Algorithm, Gzip, Zstd};
use utopia_database::{Attribute, Collection, Database, Value};
use utopia_storage::Cipher;

/// Deterministic bytes of every value, `length` long.
fn bytes(length: usize, seed: u8) -> Vec<u8> {
    (0..length).map(|i| ((i * 31 + i / 251) as u8).wrapping_add(seed)).collect()
}

fn directory(test: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("appwrite-storage-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

/// A file of bucket `public` (`bucket_1`), or of the bucket `(id, collection)`, whose stored
/// bytes are `stored`.
struct Fixture<'a> {
    id: &'a str,
    name: &'a str,
    mime: &'a str,
    stored: Vec<u8>,
    size: usize,
    fields: Vec<(&'a str, Value)>,
}

impl<'a> Fixture<'a> {
    fn plain(id: &'a str, data: &[u8]) -> Self {
        Fixture { id, name: "file.bin", mime: "image/png", stored: data.to_vec(), size: data.len(), fields: Vec::new() }
    }
}

async fn put(db: &Database, dir: &std::path::Path, (bucket, collection): (&str, &str), fixture: Fixture<'_>) {
    let path = dir.join(format!("{bucket}-{}", fixture.id));
    std::fs::write(&path, &fixture.stored).unwrap();
    let mut fields = vec![
        ("bucketId", Value::from(bucket)),
        ("bucketInternalId", Value::from(collection.trim_start_matches("bucket_"))),
        ("name", Value::from(fixture.name)),
        ("path", Value::from(path.to_str().unwrap())),
        ("signature", Value::from("signature")),
        ("mimeType", Value::from(fixture.mime)),
        ("sizeOriginal", Value::Int(fixture.size as i64)),
        ("sizeActual", Value::Int(fixture.stored.len() as i64)),
        ("chunksTotal", Value::Int(1)),
        ("chunksUploaded", Value::Int(1)),
        ("algorithm", Value::from("none")),
    ];
    for (key, value) in fixture.fields {
        fields.retain(|(k, _)| *k != key);
        fields.push((key, value));
    }
    db.create_document(collection, document(fixture.id, &[], &fields)).await.unwrap();
}

/// `OpenSSL::encrypt($data, 'aes-128-gcm', $key, 0, $iv, $tag)` as `Files/Create.php` stores it.
fn legacy(data: &[u8]) -> (Vec<u8>, Vec<(&'static str, Value)>) {
    let (stored, iv, tag) = appwrite_core::crypto::seal_encoded(OPENSSL_KEY, data);
    let fields = vec![
        ("openSSLCipher", Value::from("aes-128-gcm")),
        ("openSSLVersion", Value::from("1")),
        ("openSSLIV", Value::from(hex(&iv).as_str())),
        ("openSSLTag", Value::from(hex(&tag).as_str())),
    ];
    (stored, fields)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A segmented file: its own key, wrapped with `_APP_OPENSSL_KEY_V1` in its metadata after `before`.
fn segmented(data: &[u8], before: &str) -> (Vec<u8>, Vec<(&'static str, Value)>) {
    let cipher = Cipher::generate();
    let wrapped = base64::engine::general_purpose::STANDARD.encode(cipher.wrap(OPENSSL_KEY.as_bytes()).unwrap());
    let metadata = serde_json::json!({"encryption": {"key": format!("{before}{wrapped}"), "version": "1"}}).to_string();
    let fields = vec![("openSSLCipher", Value::from(Cipher::NAME)), ("metadata", Value::from(metadata.as_str()))];
    (cipher.encrypt(data, 0, true).unwrap(), fields)
}

/// 25 MB: past `APP_STORAGE_READ_BUFFER`, so streamed.
const LARGE: usize = 25_000_000;

/// Seeds `test`'s databases and files. Returns the platform's pools and the project database.
async fn seeded(test: &str) -> (std::collections::HashMap<String, appwrite_core::database::Connections>, Database) {
    let pools = pools(test).await;
    let (_, db) = seed(&pools).await;
    let dir = directory(test);
    let public = ("public", "bucket_1");
    let small = bytes(100_000, 1);
    put(&db, &dir, public, Fixture::plain("plain", &small)).await;
    put(&db, &dir, public, Fixture::plain("large", &bytes(LARGE, 2))).await;
    put(&db, &dir, public, Fixture::plain("empty", b"")).await;

    let text = b"Hello, compressed world! ".repeat(400);
    for (id, stored, algorithm) in [
        ("gzip", Gzip::new().compress(&text).unwrap(), "gzip"),
        ("zstd", Zstd::new().compress(&text).unwrap(), "zstd"),
        ("zero", Gzip::new().compress(b"0").unwrap(), "gzip"),
    ] {
        let size = if id == "zero" { 1 } else { text.len() };
        let fields = vec![("algorithm", Value::from(algorithm))];
        put(&db, &dir, public, Fixture { id, name: "a.txt", mime: "text/plain", stored, size, fields }).await;
    }

    let (stored, fields) = legacy(&small);
    put(&db, &dir, public, Fixture { id: "legacy", stored, fields, ..Fixture::plain("legacy", &small) }).await;
    let (stored, mut fields) = legacy(&Gzip::new().compress(&text).unwrap());
    fields.push(("algorithm", Value::from("gzip")));
    put(&db, &dir, public, Fixture { id: "both", name: "a.txt", mime: "text/plain", stored, size: text.len(), fields })
        .await;
    let (stored, fields) = legacy(b"0");
    put(&db, &dir, public, Fixture { id: "legacyzero", stored, fields, ..Fixture::plain("legacyzero", b"0") }).await;
    // PHP's strict base64 skips whitespace.
    for (id, before) in [("segmented", ""), ("segmentedspace", " \n")] {
        let (stored, fields) = segmented(&small, before);
        put(&db, &dir, public, Fixture { id, stored, fields, ..Fixture::plain(id, &small) }).await;
    }
    // Its key wrapped by the project's key, which is not served yet.
    let (stored, mut fields) = segmented(&small, "");
    let metadata = serde_json::json!({"encryption": {"key": "a2V5", "projectKey": "1:1"}});
    fields[1] = ("metadata", Value::from(metadata.to_string().as_str()));
    put(&db, &dir, public, Fixture { id: "projectkey", stored, fields, ..Fixture::plain("projectkey", &small) }).await;
    let large = bytes(LARGE, 3);
    let (stored, fields) = segmented(&large, "");
    put(
        &db,
        &dir,
        public,
        Fixture { id: "segmentedlarge", stored, fields, ..Fixture::plain("segmentedlarge", &large) },
    )
    .await;

    let mut incomplete = Fixture::plain("incomplete", &small);
    incomplete.fields = vec![("chunksTotal", Value::Int(2))];
    put(&db, &dir, public, incomplete).await;
    let fields = vec![("path", Value::from("/storage/uploads/app-p1/public/gone"))];
    put(&db, &dir, public, Fixture { id: "gone", fields, ..Fixture::plain("gone", &small) }).await;
    for (id, name, mime) in [
        ("svg", "logo.svg", "image/svg+xml"),
        ("html", "page.html", "text/html"),
        ("pdf", "naïve \"report\".pdf", "application/pdf"),
    ] {
        put(&db, &dir, public, Fixture { id, name, mime, ..Fixture::plain(id, b"<svg></svg>") }).await;
    }
    // Readable under file security only by their own permissions, and a closed bucket.
    put(&db, &dir, ("closed", "bucket_3"), Fixture::plain("shut", &small)).await;
    (pools, db)
}

async fn serving(test: &str) -> (Platform, Database) {
    let (pools, db) = seeded(test).await;
    let platform = platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await;
    (platform, db)
}

fn cleanup(test: &str) {
    remove_databases(test);
    let _ = std::fs::remove_dir_all(directory(test));
}

async fn get(platform: &Platform, target: &str, headers: &[(&str, &str)]) -> Raw {
    raw(platform, "GET", target, headers).await
}

const FILES: &str = "/v1/storage/buckets/public/files";

/// `Download/Get.php:174-180` and `View/Get.php:173-180`: the headers, in each action's way.
#[utopia_async::test]
async fn download_and_view_headers() {
    let (platform, _) = serving("contents-headers").await;
    let download = get(&platform, &format!("{FILES}/plain/download"), &[ADA]).await;
    assert_eq!(download.status, 200, "{:?}", download.body);
    assert_eq!(download.body, bytes(100_000, 1));
    assert_eq!(download.header("content-type"), "image/png");
    assert_eq!(download.header("cache-control"), "private, max-age=3888000");
    assert_eq!(download.header("content-security-policy"), "sandbox; script-src 'none';");
    assert_eq!(download.header("x-content-type-options"), "nosniff");
    assert_eq!(download.header("content-disposition"), "attachment; filename=\"file.bin\"; filename*=UTF-8''file.bin");
    assert!(download.header("x-peak").parse::<i64>().unwrap() > 0);
    assert!(!download.headers.contains_key("accept-ranges"));

    let view = get(&platform, &format!("{FILES}/plain/view"), &[ADA]).await;
    assert_eq!(view.status, 200);
    assert_eq!(view.body, bytes(100_000, 1));
    assert_eq!(view.header("content-type"), "image/png");
    assert_eq!(view.header("content-security-policy"), "script-src 'none';");
    assert_eq!(view.header("content-disposition"), "inline; filename=\"file.bin\"; filename*=UTF-8''file.bin");
    assert_eq!(view.header("cache-control"), "private, max-age=3888000");

    // A type outside `storage-mimes` is viewed as text; SVG is downloaded.
    let html = get(&platform, &format!("{FILES}/html/view"), &[ADA]).await;
    assert_eq!((html.header("content-type"), html.body.as_ref()), ("text/plain", b"<svg></svg>".as_slice()));
    assert!(html.header("content-disposition").starts_with("inline;"));
    let svg = get(&platform, &format!("{FILES}/svg/view"), &[ADA]).await;
    assert_eq!(svg.header("content-type"), "image/svg+xml");
    assert!(svg.header("content-disposition").starts_with("attachment;"));
    let html = get(&platform, &format!("{FILES}/html/download"), &[ADA]).await;
    assert_eq!(html.header("content-type"), "text/html");
    let pdf = get(&platform, &format!("{FILES}/pdf/view"), &[ADA]).await;
    assert_eq!(
        pdf.header("content-disposition"),
        "inline; filename=\"na_ve report.pdf\"; filename*=UTF-8''na%C3%AFve%20%22report%22.pdf"
    );
    cleanup("contents-headers");
}

/// The stored bytes, decrypted and decompressed, for every kind of file.
#[utopia_async::test]
async fn every_kind_of_file_comes_back_as_uploaded() {
    let (platform, _) = serving("contents-kinds").await;
    let text = b"Hello, compressed world! ".repeat(400);
    let small = bytes(100_000, 1);
    for (id, expected) in [
        ("gzip", text.clone()),
        ("zstd", text.clone()),
        ("legacy", small.clone()),
        ("both", text.clone()),
        ("segmented", small.clone()),
        ("segmentedspace", small.clone()),
        ("empty", Vec::new()),
        ("large", bytes(LARGE, 2)),
        ("segmentedlarge", bytes(LARGE, 3)),
    ] {
        for action in ["download", "view"] {
            let answer = get(&platform, &format!("{FILES}/{id}/{action}"), &[ADA]).await;
            assert_eq!(answer.status, 200, "{id} {action}: {}", answer.kind());
            assert_eq!(answer.body.len(), expected.len(), "{id} {action}");
            assert!(answer.body == expected, "{id} {action}: the bytes differ");
        }
    }
    cleanup("contents-kinds");
}

/// PHP sends a decompressed or decrypted `0` as the stored bytes (`!empty($source)`); it is fixed
/// there too, and here the file comes back as uploaded.
#[utopia_async::test]
async fn a_file_holding_zero_is_not_its_stored_bytes() {
    let (platform, _) = serving("contents-zero").await;
    for id in ["zero", "legacyzero"] {
        let answer = get(&platform, &format!("{FILES}/{id}/download"), &[ADA]).await;
        assert_eq!((answer.status, answer.body.as_ref()), (200, b"0".as_slice()), "{id}");
    }
    cleanup("contents-zero");
}

/// `Download/Get.php:136-160` and `View/Get.php:152-176`: ranges.
#[utopia_async::test]
async fn ranges() {
    let (platform, _) = serving("contents-ranges").await;
    let small = bytes(100_000, 1);
    let text = b"Hello, compressed world! ".repeat(400);
    let size = small.len();
    for id in ["plain", "legacy", "segmented"] {
        for action in ["download", "view"] {
            let target = format!("{FILES}/{id}/{action}");
            fn at(header: &str) -> [(&str, &str); 2] {
                [ADA, ("range", header)]
            }
            let answer = get(&platform, &target, &at("bytes=0-99")).await;
            assert_eq!(answer.status, 206, "{id} {action}: {}", answer.kind());
            assert_eq!(answer.header("content-range"), format!("bytes 0-99/{size}"));
            assert_eq!(answer.header("content-length"), "100");
            assert_eq!(answer.header("accept-ranges"), "bytes");
            assert_eq!(answer.body.as_ref(), &small[..100]);
            // Across a segment boundary.
            let answer = get(&platform, &target, &at("bytes=65530-65545")).await;
            assert_eq!(answer.body.as_ref(), &small[65530..65546], "{id} {action}");
            // An open range, and an end past the file, end at its last byte.
            let answer = get(&platform, &target, &at("bytes=99000-")).await;
            assert_eq!(answer.header("content-range"), format!("bytes 99000-{}/{size}", size - 1));
            assert_eq!(answer.body.as_ref(), &small[99000..]);
            let answer = get(&platform, &target, &at(&format!("bytes={}-{}", size - 1, size + 500))).await;
            assert_eq!((answer.status, answer.body.as_ref()), (206, &small[size - 1..]));
            for invalid in ["bytes=988", "bytes=-988", "items=0-1", &format!("bytes={size}-{}", size + 5), "bytes=5-1"]
            {
                let answer = get(&platform, &target, &at(invalid)).await;
                assert_eq!((answer.status, answer.kind().as_str()), (416, "storage_invalid_range"), "{invalid}");
            }
        }
    }
    let answer = get(&platform, &format!("{FILES}/gzip/download"), &[ADA, ("range", "bytes=7-16")]).await;
    assert_eq!((answer.status, answer.body.as_ref()), (206, &text[7..17]));
    let answer = get(&platform, &format!("{FILES}/both/view"), &[ADA, ("range", "bytes=7-16")]).await;
    assert_eq!((answer.status, answer.body.as_ref()), (206, &text[7..17]));
    // `0` is no Range header (`empty()`).
    assert_eq!(get(&platform, &format!("{FILES}/plain/download"), &[ADA, ("range", "0")]).await.status, 200);

    // A range wider than `APP_STORAGE_READ_BUFFER` is cut: to 10 MiB for a download, 20 MB for a view.
    let large = bytes(LARGE, 2);
    let wide = [ADA, ("range", "bytes=1-24000000")];
    let download = get(&platform, &format!("{FILES}/large/download"), &wide).await;
    assert_eq!(download.header("content-range"), format!("bytes 1-10485760/{LARGE}"));
    assert!(download.body.as_ref() == &large[1..10_485_761]);
    let view = get(&platform, &format!("{FILES}/large/view"), &wide).await;
    assert_eq!(view.header("content-range"), format!("bytes 1-20000000/{LARGE}"));
    let open = get(&platform, &format!("{FILES}/segmentedlarge/view"), &[ADA, ("range", "bytes=24999990-")]).await;
    assert_eq!(open.body.as_ref(), &bytes(LARGE, 3)[24_999_990..]);
    cleanup("contents-ranges");
}

/// `Download/Get.php:93-131`: who reads which file, and what is not found.
#[utopia_async::test]
async fn refusals() {
    let (platform, _) = serving("contents-refusals").await;
    let read = key(&["files.read"]);
    let jwt = bearer("u1", "s1");
    for action in ["download", "view"] {
        // Bucket `public` is read by anyone: guests, sessions, JWTs and keys.
        for headers in
            [vec![], vec![ADA], vec![("x-appwrite-jwt", jwt.as_str())], vec![("x-appwrite-key", read.as_str())]]
        {
            assert_eq!(get(&platform, &format!("{FILES}/plain/{action}"), &headers).await.status, 200);
        }
        let refusal = |answer: Raw| (answer.status, answer.kind());
        let no_scope = key(&["buckets.read"]);
        assert_eq!(
            refusal(get(&platform, &format!("{FILES}/plain/{action}"), &[("x-appwrite-key", no_scope.as_str())]).await),
            (401, "general_unauthorized_scope".to_owned())
        );
        let missing = get(&platform, &format!("{FILES}/missing/{action}"), &[ADA]).await;
        assert_eq!(refusal(missing), (404, "storage_file_not_found".to_owned()));
        let incomplete = get(&platform, &format!("{FILES}/incomplete/{action}"), &[ADA]).await;
        assert_eq!(refusal(incomplete), (404, "storage_file_not_found".to_owned()));
        let gone = get(&platform, &format!("{FILES}/gone/{action}"), &[ADA]).await;
        let body: serde_json::Value = serde_json::from_slice(&gone.body).unwrap();
        assert_eq!(body["message"], "File not found in /storage/uploads/app-p1/public/gone");
        assert_eq!(refusal(gone), (404, "storage_file_not_found".to_owned()));
        let bucket = get(&platform, &format!("/v1/storage/buckets/nope/files/plain/{action}"), &[ADA]).await;
        assert_eq!(refusal(bucket), (404, "storage_bucket_not_found".to_owned()));
        let disabled = get(&platform, &format!("/v1/storage/buckets/disabled/files/d/{action}"), &[ADA]).await;
        assert_eq!(refusal(disabled), (404, "storage_bucket_not_found".to_owned()));
        let closed = get(&platform, &format!("/v1/storage/buckets/closed/files/shut/{action}"), &[ADA]).await;
        assert_eq!(refusal(closed), (401, "user_unauthorized".to_owned()));
        // Under file security, Ada reads `mine` but not `theirs`, whose path is never looked at.
        let theirs = get(&platform, &format!("/v1/storage/buckets/secure/files/theirs/{action}"), &[ADA]).await;
        assert_eq!(refusal(theirs), (404, "storage_file_not_found".to_owned()));
        let mine = get(&platform, &format!("/v1/storage/buckets/secure/files/mine/{action}"), &[ADA]).await;
        assert_eq!(refusal(mine).0, 404, "mine has no bytes on the device");
        let invalid = get(&platform, &format!("{FILES}/plain/{action}?token={}", "a".repeat(513)), &[ADA]).await;
        assert_eq!(refusal(invalid), (400, "general_argument_invalid".to_owned()));
    }
    cleanup("contents-refusals");
}

/// A file whose key is wrapped by its project's key is not served yet, with its reason.
#[utopia_async::test]
async fn project_key_files_are_not_served_yet() {
    let (platform, _) = serving("contents-project-key").await;
    for action in ["download", "view"] {
        let answer = get(&platform, &format!("{FILES}/projectkey/{action}"), &[ADA]).await;
        assert_eq!((answer.status, answer.kind()), (405, "general_not_implemented".to_owned()), "{action}");
        assert_eq!(answer.header("x-appwrite-unported-reason"), "projectKey", "{action}");
        // A key wrapped by the master key is still served here.
        assert_eq!(get(&platform, &format!("{FILES}/segmented/{action}"), &[ADA]).await.status, 200, "{action}");
    }
    cleanup("contents-project-key");
}

/// `Download/Get.php:99-110`: a resource token opens its own file in any bucket, and only it.
#[utopia_async::test]
async fn resource_tokens() {
    let (pools, db) = seeded("contents-tokens").await;
    let tokens = vec![
        Attribute::string("resourceType", 64),
        Attribute::string("resourceId", 256),
        Attribute::string("resourceInternalId", 256),
        Attribute::datetime("expire"),
        Attribute::datetime("accessedAt"),
    ];
    let collection =
        Collection::create("resourceTokens", "resourceTokens", tokens, vec![], None, true, Default::default());
    db.create_collection(collection.unwrap()).await.unwrap();
    let shut = db.authorization().skip(db.get_document("bucket_3", "shut", Vec::new(), false)).await.unwrap();
    let plain = db.authorization().skip(db.get_document("bucket_1", "plain", Vec::new(), false)).await.unwrap();
    let sequence = |d: &utopia_database::Document| appwrite_core::database::documents::sequence_text(d);
    for (id, file, file_sequence) in [("t1", "shut", sequence(&shut)), ("t2", "plain", sequence(&plain))] {
        let bucket = if file == "shut" { ("closed", "3") } else { ("public", "1") };
        let fields = [
            ("resourceType", Value::from("files")),
            ("resourceId", Value::from(format!("{}:{file}", bucket.0).as_str())),
            ("resourceInternalId", Value::from(format!("{}:{file_sequence}", bucket.1).as_str())),
        ];
        db.create_document("resourceTokens", document(id, &readers(&["any"]), &fields)).await.unwrap();
    }
    let jwt = |id: &str| {
        let mut claims = serde_json::Map::new();
        claims.insert("tokenId".into(), id.into());
        appwrite_core::auth::jwt::encode(OPENSSL_KEY, claims, 900)
    };
    let closed = "/v1/storage/buckets/closed/files/shut";
    // A failed access timestamp must leave the token's file grant intact.
    struct ReadOnly;
    impl appwrite_core::platform::Hooks for ReadOnly {
        fn project_handle(&self, _: &appwrite_core::database::Project, db: &Database) -> appwrite_core::Result<()> {
            db.set_read_only(Some(Arc::new(|_| {})));
            Ok(())
        }
    }
    let readonly = support::platform_with(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        fake_redis(Commands::default()),
        None,
        Arc::new(ReadOnly),
    )
    .await;
    let download = format!("{closed}/download?token={}", jwt("t1"));
    assert_eq!(get(&readonly, &download, &[]).await.status, 200);
    let token = db.get_document("resourceTokens", "t1", Vec::new(), false).await.unwrap();
    assert!(token.get("accessedAt").is_none_or(|value| matches!(value, Value::Null)));

    let platform = platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await;
    let answer = get(&platform, &format!("{closed}/download?token={}", jwt("t1")), &[]).await;
    assert_eq!((answer.status, answer.body.len()), (200, 100_000), "{}", answer.kind());
    assert_eq!(get(&platform, &format!("{closed}/view?token={}", jwt("t1")), &[]).await.status, 200);
    // A token of another file: the bucket is closed to the caller, then the file is not the token's.
    let other = get(&platform, &format!("{closed}/download?token={}", jwt("t2")), &[]).await;
    assert_eq!((other.status, other.kind()), (401, "user_unauthorized".to_owned()));
    let other = get(&platform, &format!("{FILES}/legacy/download?token={}", jwt("t2")), &[]).await;
    assert_eq!((other.status, other.kind()), (401, "user_unauthorized".to_owned()));
    // A token that does not verify is no token.
    let forged = get(&platform, &format!("{closed}/download?token=x.y.z"), &[]).await;
    assert_eq!((forged.status, forged.kind()), (401, "user_unauthorized".to_owned()));
    cleanup("contents-tokens");
}

/// Stateless `resourceToken` JWTs (push notification images on `/view` and data exports on
/// `project=console` `/download`) grant access to their exact file without any `resourceTokens`
/// database row, and fail closed on project/type/expiry/id/sequence mismatches.
#[utopia_async::test]
async fn stateless_resource_tokens() {
    let pools = pools("contents-stateless-tokens").await;
    let (platform_db, db) = seed(&pools).await;
    let dir = directory("contents-stateless-tokens");

    // Project `p1`: closed bucket file (push image pattern).
    let small = bytes(4096, 7);
    put(&db, &dir, ("closed", "bucket_3"), Fixture::plain("shut", &small)).await;
    let shut = db.authorization().skip(db.get_document("bucket_3", "shut", Vec::new(), false)).await.unwrap();
    let shut_seq = appwrite_core::database::documents::sequence_text(&shut);

    // Platform `console`: default bucket export file (data export pattern).
    support::collections(&platform_db).await;
    let console_bucket = support::bucket(&platform_db, "default", Vec::new(), true, true).await;
    let console_bucket_seq = console_bucket.trim_start_matches("bucket_").to_owned();
    let csv = b"id,name\n1,Ada\n";
    put(
        &platform_db,
        &dir,
        ("default", &console_bucket),
        Fixture {
            id: "export1",
            name: "users.csv",
            mime: "text/csv",
            stored: csv.to_vec(),
            size: csv.len(),
            fields: Vec::new(),
        },
    )
    .await;
    let export = platform_db
        .authorization()
        .skip(platform_db.get_document(&console_bucket, "export1", Vec::new(), false))
        .await
        .unwrap();
    let export_seq = appwrite_core::database::documents::sequence_text(&export);

    let mint = |project_id: &str, bucket_id: &str, file_id: &str, bucket_seq: &str, file_seq: &str, max_age: i64| {
        let mut claims = serde_json::Map::new();
        claims.insert("resourceType".into(), "files".into());
        claims.insert("projectId".into(), project_id.into());
        claims.insert("bucketId".into(), bucket_id.into());
        claims.insert("fileId".into(), file_id.into());
        claims.insert("bucketInternalId".into(), bucket_seq.into());
        claims.insert("fileInternalId".into(), file_seq.into());
        appwrite_core::auth::jwt::encode(OPENSSL_KEY, claims, max_age)
    };

    let platform = platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(Commands::default()), None).await;
    let closed = "/v1/storage/buckets/closed/files/shut";

    // 1. Push image pattern: `/view` and `/download` succeed with zero `resourceTokens` rows.
    let valid_p1 = mint("p1", "closed", "shut", "3", &shut_seq, 900);
    assert!(valid_p1.len() <= 512, "token must fit Text(512) validator: len={}", valid_p1.len());
    let view = get(&platform, &format!("{closed}/view?token={valid_p1}"), &[]).await;
    assert_eq!((view.status, view.body.as_ref()), (200, small.as_slice()), "{}", view.kind());
    assert!(view.header("content-disposition").starts_with("inline;"));

    let download = get(&platform, &format!("{closed}/download?token={valid_p1}"), &[]).await;
    assert_eq!((download.status, download.body.as_ref()), (200, small.as_slice()), "{}", download.kind());
    assert!(download.header("content-disposition").starts_with("attachment;"));

    // 2. Data export pattern: browser GET with `?project=console&token=...` and no auth headers.
    let valid_console = mint("console", "default", "export1", &console_bucket_seq, &export_seq, 900);
    assert!(valid_console.len() <= 512, "token must fit Text(512) validator: len={}", valid_console.len());
    let export_res = get(
        &platform,
        &format!("/v1/storage/buckets/default/files/export1/download?project=console&token={valid_console}"),
        &[("x-appwrite-project", "")],
    )
    .await;
    assert_eq!((export_res.status, export_res.body.as_ref()), (200, csv.as_slice()), "{}", export_res.kind());
    assert_eq!(
        export_res.header("content-disposition"),
        "attachment; filename=\"users.csv\"; filename*=UTF-8''users.csv"
    );

    // 3. Refusal cases: wrong project, wrong resourceType, expired, missing exp, wrong file/bucket/sequence.
    let other_file = db.authorization().skip(db.get_document("bucket_3", "c", Vec::new(), false)).await.unwrap();
    let other_file_seq = appwrite_core::database::documents::sequence_text(&other_file);
    let wrong_project = mint("other", "closed", "shut", "3", &shut_seq, 900);
    let expired = mint("p1", "closed", "shut", "3", &shut_seq, -60);
    let wrong_file = mint("p1", "closed", "c", "3", &other_file_seq, 900);
    let wrong_bucket = mint("p1", "public", "shut", "1", &shut_seq, 900);
    let stale_sequence = mint("p1", "closed", "shut", "3", "999999", 900);

    let mut wrong_type_claims = serde_json::Map::new();
    wrong_type_claims.insert("resourceType".into(), "buckets".into());
    wrong_type_claims.insert("projectId".into(), "p1".into());
    wrong_type_claims.insert("bucketId".into(), "closed".into());
    wrong_type_claims.insert("fileId".into(), "shut".into());
    wrong_type_claims.insert("bucketInternalId".into(), "3".into());
    wrong_type_claims.insert("fileInternalId".into(), shut_seq.clone().into());
    let wrong_type = appwrite_core::auth::jwt::encode(OPENSSL_KEY, wrong_type_claims, 900);

    // Setting `iat` without `exp` skips auto-`exp` in `jwt::encode`; stateless tokens must reject it.
    let mut no_exp_claims = serde_json::Map::new();
    no_exp_claims.insert("resourceType".into(), "files".into());
    no_exp_claims.insert("projectId".into(), "p1".into());
    no_exp_claims.insert("bucketId".into(), "closed".into());
    no_exp_claims.insert("fileId".into(), "shut".into());
    no_exp_claims.insert("bucketInternalId".into(), "3".into());
    no_exp_claims.insert("fileInternalId".into(), shut_seq.into());
    no_exp_claims.insert("iat".into(), 1_700_000_000_i64.into());
    let no_exp = appwrite_core::auth::jwt::encode(OPENSSL_KEY, no_exp_claims, 900);

    for (label, token) in [
        ("wrong_project", wrong_project),
        ("expired", expired),
        ("wrong_file", wrong_file),
        ("wrong_bucket", wrong_bucket),
        ("stale_sequence", stale_sequence),
        ("wrong_type", wrong_type),
        ("no_exp", no_exp),
    ] {
        let res = get(&platform, &format!("{closed}/view?token={token}"), &[]).await;
        assert_eq!((res.status, res.kind()), (401, "user_unauthorized".to_owned()), "{label}");
    }

    // Console export token cannot be replayed against `p1` (or vice versa).
    let replay = get(&platform, &format!("{closed}/download?token={valid_console}"), &[]).await;
    assert_eq!((replay.status, replay.kind()), (401, "user_unauthorized".to_owned()));

    // A token with a row of its own, sent without a project, is refused as no token.
    let mut row = serde_json::Map::new();
    row.insert("tokenId".into(), "t1".into());
    let row = appwrite_core::auth::jwt::encode(OPENSSL_KEY, row, 900);
    let export = "/v1/storage/buckets/default/files/export1/view";
    let without = get(&platform, export, &[("x-appwrite-project", "")]).await;
    let lost = get(&platform, &format!("{export}?token={row}"), &[("x-appwrite-project", "")]).await;
    assert_eq!((lost.status, lost.kind()), (404, "storage_file_not_found".to_owned()));
    assert_eq!((lost.status, lost.kind()), (without.status, without.kind()));

    cleanup("contents-stateless-tokens");
}

/// The usage counts the bytes sent; a shadow process reads the same bytes, and answers a tee that
/// asks for a digest with the live status and headers and the body's SHA-256.
#[utopia_async::test]
async fn usage_and_shadow() {
    let (pools, _) = seeded("contents-shadow").await;
    let sent = Arguments::default();
    let live = platform(
        &pools,
        Arc::new(utopia_cache::Memory::new()),
        recording_redis(Commands::default(), sent.clone()),
        None,
    )
    .await;
    let answer = get(&live, &format!("{FILES}/large/download"), &[ADA]).await;
    assert_eq!(answer.body.len(), LARGE);
    settle().await;
    let usage = messages(&sent, "LPUSH", "utopia-queue.queue.v1-stats-usage");
    let outbound = usage[0]["payload"]["metrics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["key"] == "network.outbound")
        .and_then(|m| m["value"].as_i64())
        .unwrap();
    assert!(outbound > LARGE as i64 && outbound < LARGE as i64 + 2000, "{outbound}");

    let shadow = Arc::new(Shadow::default());
    let commands = Commands::default();
    let shadowed =
        platform(&pools, Arc::new(utopia_cache::Memory::new()), fake_redis(commands.clone()), Some(shadow.clone()))
            .await;
    for (id, range) in [("plain", None), ("segmentedlarge", None), ("large", Some("bytes=5-104")), ("both", None)] {
        let mut headers = vec![ADA];
        if let Some(range) = range {
            headers.push(("range", range));
        }
        let answer = get(&live, &format!("{FILES}/{id}/download"), &headers).await;
        let copy = get(&shadowed, &format!("{FILES}/{id}/download"), &headers).await;
        assert_eq!((copy.status, &copy.body), (answer.status, &answer.body), "{id}");
        headers.push(("x-appwrite-shadow-digest", "sha256"));
        let digest = get(&shadowed, &format!("{FILES}/{id}/download"), &headers).await;
        assert_eq!(digest.status, answer.status, "{id}");
        assert!(digest.body.is_empty(), "{id}");
        use sha2::Digest;
        let expected = format!("sha256={}", hex(&sha2::Sha256::digest(&answer.body)));
        assert_eq!(digest.header("x-appwrite-shadow-digest"), expected, "{id}");
        assert_eq!(digest.header("x-appwrite-shadow-length"), answer.body.len().to_string(), "{id}");
        for header in
            ["content-type", "content-disposition", "content-range", "cache-control", "content-security-policy"]
        {
            assert_eq!(digest.header(header), answer.header(header), "{id} {header}");
        }
        // Live ignores the digest header.
        let ignored = get(&live, &format!("{FILES}/{id}/download"), &headers).await;
        assert_eq!(ignored.body, answer.body, "{id}");
    }
    settle().await;
    assert_eq!(shadow.blocked_total(), 0);
    assert!(support::effects(&commands).is_empty(), "a shadow read sent Redis commands");
    cleanup("contents-shadow");
}
