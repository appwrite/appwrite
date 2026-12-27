//! `DELETE /v1/storage/buckets/:bucketId/files/:fileId` (`deleteFile`) and
//! `PUT /v1/storage/buckets/:bucketId/files/:fileId` (`updateFile`) over real SQLite,
//! local storage objects on disk, and a recording Redis for deletes/audits/realtime.

mod support;

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value as Json, json};
use utopia_cache::Memory;
use utopia_database::value::list;
use utopia_database::{Database, Document, Value};

use support::{
    ADA, Arguments, Commands, get, key, messages, platform, platform_cloud, pools, raw, recording_redis,
    remove_databases, seed, send, send_json, send_multipart, settle,
};

fn temp_file(test: &str, name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("appwrite-storage-writes-{}-{test}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

async fn set_file_fields(db: &Database, collection: &str, id: &str, fields: &[(&str, Value)]) {
    let mut patch = Document::empty();
    for (k, v) in fields {
        patch.put(*k, v.clone());
    }
    db.update_document(collection, id, patch).await.unwrap();
}

async fn set_bucket_fields(db: &Database, id: &str, fields: &[(&str, Value)]) {
    let mut patch = Document::empty();
    for (k, v) in fields {
        patch.put(*k, v.clone());
    }
    db.update_document("buckets", id, patch).await.unwrap();
}

#[utopia_async::test]
async fn delete_file_removes_object_document_and_publishes_cache_delete_realtime_and_audit() {
    let name = "delete_happy";
    let pools = pools(name).await;
    let (_, db) = seed(&pools).await;
    let path = temp_file(name, "pink.png", b"hello-storage");
    set_file_fields(&db, "bucket_1", "a", &[("path", Value::from(path.to_string_lossy().as_ref()))]).await;

    let commands = Commands::default();
    let args = Arguments::default();
    let redis = recording_redis(commands, args.clone());
    let app = platform_cloud(&pools, Arc::new(Memory::new()), redis).await;

    let write_key = key(&["files.write"]);
    let answer = send(&app, "DELETE", "/v1/storage/buckets/public/files/a", &[("x-appwrite-key", &write_key)]).await;
    assert_eq!(answer.status, 204, "{:?}", answer.body);
    assert!(!path.exists(), "file object must be removed from disk");

    // Document is gone from the database.
    let read_key = key(&["files.read"]);
    let after = get(&app, "/v1/storage/buckets/public/files/a", &[("x-appwrite-key", &read_key)]).await;
    assert_eq!(after.refusal(), (404, "storage_file_not_found"));

    settle().await;

    // Preview cache invalidation enqueued on v1-deletes.
    let deletes = messages(&args, "LPUSH", "utopia-queue.queue.v1-deletes");
    assert_eq!(deletes.len(), 1, "{deletes:?}");
    let payload = &deletes[0]["payload"];
    assert_eq!(payload["type"], "cacheByResource");
    assert_eq!(payload["document"], Json::Null);
    assert_eq!(payload["resource"], "file/a");
    assert_eq!(payload["resourceType"], "bucket/public");

    // Realtime broadcast sent with bucket read roles and MODEL_FILE payload.
    let realtime = messages(&args, "PUBLISH", "realtime");
    assert_eq!(realtime.len(), 1, "{realtime:?}");
    assert_eq!(realtime[0]["roles"], json!(["any"]));
    assert_eq!(realtime[0]["data"]["payload"]["$id"], "a");
    assert_eq!(realtime[0]["data"]["payload"]["bucketId"], "public");
    assert_eq!(realtime[0]["data"]["payload"]["key"], "photos/pink.png");
    let channels: Vec<&str> =
        realtime[0]["data"]["channels"].as_array().unwrap().iter().filter_map(Json::as_str).collect();
    assert!(channels.contains(&"files"));
    assert!(channels.contains(&"buckets.public.files"));
    assert!(channels.contains(&"buckets.public.files.a"));
    assert!(channels.contains(&"buckets.public.files.a.delete"));

    // Audit message enqueued for file.delete.
    let audits = messages(&args, "LPUSH", "utopia-queue.queue.v1-audits");
    assert_eq!(audits.len(), 1, "{audits:?}");
    assert_eq!(audits[0]["payload"]["event"], "file.delete");
    assert_eq!(audits[0]["payload"]["resource"], "file/a");

    remove_databases(name);
}

#[utopia_async::test]
async fn delete_file_enforces_permissions_file_security_and_partial_upload_abort() {
    let name = "delete_perms";
    let pools = pools(name).await;
    let (_, db) = seed(&pools).await;

    let path_a = temp_file(name, "a.png", b"a");
    let path_mine = temp_file(name, "mine.png", b"mine");
    let path_theirs = temp_file(name, "theirs.png", b"theirs");
    set_file_fields(&db, "bucket_1", "a", &[("path", Value::from(path_a.to_string_lossy().as_ref()))]).await;
    // Under fileSecurity, grant Ada ONLY delete (not read) on `mine`.
    set_file_fields(
        &db,
        "bucket_2",
        "mine",
        &[
            ("path", Value::from(path_mine.to_string_lossy().as_ref())),
            ("$permissions", list([Value::from("delete(\"user:u1\")")])),
        ],
    )
    .await;
    set_file_fields(&db, "bucket_2", "theirs", &[("path", Value::from(path_theirs.to_string_lossy().as_ref()))]).await;
    // Partial chunked upload whose chunks are not on disk (`b`).
    set_file_fields(
        &db,
        "bucket_1",
        "b",
        &[
            ("path", Value::from("/tmp/appwrite-storage-does-not-exist-partial")),
            ("chunksTotal", Value::Int(4)),
            ("chunksUploaded", Value::Int(1)),
        ],
    )
    .await;

    let args = Arguments::default();
    let app = platform(&pools, Arc::new(Memory::new()), recording_redis(Commands::default(), args.clone()), None).await;

    // Missing scope fails without deleting.
    let read_only_key = key(&["files.read"]);
    let denied_scope =
        send(&app, "DELETE", "/v1/storage/buckets/public/files/a", &[("x-appwrite-key", &read_only_key)]).await;
    assert_eq!(denied_scope.refusal(), (401, "general_unauthorized_scope"));
    assert!(path_a.exists());

    // Disabled bucket is hidden from non-privileged users.
    let disabled = send(&app, "DELETE", "/v1/storage/buckets/disabled/files/d", &[ADA]).await;
    assert_eq!(disabled.refusal(), (404, "storage_bucket_not_found"));

    // Bucket without fileSecurity and without delete permission refuses Ada without touching disk.
    let no_bucket_perm = send(&app, "DELETE", "/v1/storage/buckets/public/files/a", &[ADA]).await;
    assert_eq!(no_bucket_perm.refusal(), (401, "user_unauthorized"));
    assert!(path_a.exists());

    // Under fileSecurity, Ada cannot delete Bob's file; disk & DB stay intact.
    let no_file_perm = send(&app, "DELETE", "/v1/storage/buckets/secure/files/theirs", &[ADA]).await;
    assert_eq!(no_file_perm.refusal(), (401, "user_unauthorized"));
    assert!(path_theirs.exists());

    // Under fileSecurity, Ada CAN delete `mine` with only delete permission (no read permission).
    let ok_mine = send(&app, "DELETE", "/v1/storage/buckets/secure/files/mine", &[ADA]).await;
    assert_eq!(ok_mine.status, 204, "{:?}", ok_mine.body);
    assert!(!path_mine.exists());

    // Partial upload with missing chunks on disk still succeeds via abort().
    let write_key = key(&["files.write"]);
    let partial = send(&app, "DELETE", "/v1/storage/buckets/public/files/b", &[("x-appwrite-key", &write_key)]).await;
    assert_eq!(partial.status, 204, "{:?}", partial.body);
    let gone = get(&app, "/v1/storage/buckets/public/files/b", &[("x-appwrite-key", &read_only_key)]).await;
    assert_eq!(gone.refusal(), (404, "storage_file_not_found"));

    // Complete file whose object is missing on disk fails 500 and keeps the DB row.
    let _ = std::fs::remove_file(&path_a);
    let missing_on_disk =
        send(&app, "DELETE", "/v1/storage/buckets/public/files/a", &[("x-appwrite-key", &write_key)]).await;
    assert_eq!(missing_on_disk.refusal(), (500, "general_server_error"));
    let still_there = get(&app, "/v1/storage/buckets/public/files/a", &[("x-appwrite-key", &read_only_key)]).await;
    assert_eq!(still_there.status, 200);

    let _ = std::fs::remove_file(&path_theirs);
    remove_databases(name);
}

#[utopia_async::test]
async fn update_file_updates_name_and_permissions_and_enforces_validators_and_roles() {
    let name = "update_file";
    let pools = pools(name).await;
    let (_, db) = seed(&pools).await;

    // Restrict `public` to `.png` extensions and grant Ada update permission on `mine` under fileSecurity.
    set_bucket_fields(&db, "public", &[("allowedFileExtensions", list([Value::from("png")]))]).await;
    set_file_fields(&db, "bucket_2", "mine", &[("$permissions", list([Value::from("update(\"user:u1\")")]))]).await;

    let args = Arguments::default();
    let app = platform_cloud(&pools, Arc::new(Memory::new()), recording_redis(Commands::default(), args.clone())).await;
    let write_key = key(&["files.write"]);

    // Sparse rename + write() permission aggregation via API key.
    let updated = send_json(
        &app,
        "PUT",
        "/v1/storage/buckets/public/files/a",
        &[("x-appwrite-key", &write_key)],
        &json!({
            "name": "renamed.png",
            "permissions": ["write(\"user:u1\")"]
        }),
    )
    .await;
    assert_eq!(updated.status, 200, "{:?}", updated.body);
    assert_eq!(updated.body["name"], "renamed.png");
    assert_eq!(updated.body["key"], "photos/renamed.png");
    assert_eq!(updated.body["$permissions"], json!(["update(\"user:u1\")", "delete(\"user:u1\")"]));

    settle().await;
    let realtime = messages(&args, "PUBLISH", "realtime");
    assert_eq!(realtime.len(), 1, "{realtime:?}");
    let channels: Vec<&str> =
        realtime[0]["data"]["channels"].as_array().unwrap().iter().filter_map(Json::as_str).collect();
    assert!(channels.contains(&"buckets.public.files.a.update"));
    let audits = messages(&args, "LPUSH", "utopia-queue.queue.v1-audits");
    assert_eq!(audits.len(), 1, "{audits:?}");
    assert_eq!(audits[0]["payload"]["event"], "file.update");
    assert_eq!(audits[0]["payload"]["resource"], "file/a");

    // Disallowed file extension is rejected with 400 storage_file_type_unsupported.
    let bad_ext = send_json(
        &app,
        "PUT",
        "/v1/storage/buckets/public/files/a",
        &[("x-appwrite-key", &write_key)],
        &json!({"name": "evil.exe"}),
    )
    .await;
    assert_eq!(bad_ext.refusal(), (400, "storage_file_type_unsupported"));

    // Control characters in Filename(128) are rejected with 400 general_argument_invalid.
    let bad_name = send_json(
        &app,
        "PUT",
        "/v1/storage/buckets/public/files/a",
        &[("x-appwrite-key", &write_key)],
        &json!({"name": "bad\nname.png"}),
    )
    .await;
    assert_eq!(bad_name.refusal(), (400, "general_argument_invalid"));

    // Under fileSecurity, Ada cannot grant a role she does not hold.
    let bad_grant = send_json(
        &app,
        "PUT",
        "/v1/storage/buckets/secure/files/mine",
        &[ADA],
        &json!({"permissions": ["read(\"user:u2\")"]}),
    )
    .await;
    assert_eq!(bad_grant.refusal(), (401, "user_unauthorized"));

    // Under fileSecurity, Ada CAN update `mine` with her own role (even without read permission).
    let ok_ada = send_json(
        &app,
        "PUT",
        "/v1/storage/buckets/secure/files/mine",
        &[ADA],
        &json!({"name": "ada.png", "permissions": ["read(\"user:u1\")", "update(\"user:u1\")"]}),
    )
    .await;
    assert_eq!(ok_ada.status, 200, "{:?}", ok_ada.body);
    assert_eq!(ok_ada.body["name"], "ada.png");

    // Ada cannot update Bob's file.
    let forbidden_theirs =
        send_json(&app, "PUT", "/v1/storage/buckets/secure/files/theirs", &[ADA], &json!({"name": "stolen.png"})).await;
    assert_eq!(forbidden_theirs.refusal(), (401, "user_unauthorized"));

    remove_databases(name);
}

fn configure_uploads_env() -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("appwrite-storage-uploads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // SAFETY: initialized once before upload tests read these env vars.
        unsafe {
            std::env::set_var("_APP_RUST_STORAGE_UPLOADS", &dir);
            std::env::set_var("_APP_STORAGE_LIMIT", "5368709120");
        }
        dir
    })
    .clone()
}

#[utopia_async::test]
async fn create_file_uploads_encrypts_compresses_and_reads_back_with_events_and_audit() {
    let _uploads = configure_uploads_env();
    let name = "create_happy";
    let pools = pools(name).await;
    let (_, db) = seed(&pools).await;

    set_bucket_fields(
        &db,
        "public",
        &[
            ("allowedFileExtensions", list(std::iter::empty::<Value>())),
            ("compression", Value::from("gzip")),
            ("encryption", Value::Bool(true)),
        ],
    )
    .await;

    let args = Arguments::default();
    let app = platform_cloud(&pools, Arc::new(Memory::new()), recording_redis(Commands::default(), args.clone())).await;
    let write_key = key(&["files.write"]);
    let read_key = key(&["files.read"]);

    let payload = b"hello rust createFile with encryption and gzip compression!";
    let created = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key)],
        &[("fileId", "uploaded1"), ("folder", "docs/2026")],
        Some(("file", "hello.txt", "text/plain", payload)),
    )
    .await;
    assert_eq!(created.status, 201, "{:?}", created.body);
    assert_eq!(created.body["$id"], "uploaded1");
    assert_eq!(created.body["bucketId"], "public");
    assert_eq!(created.body["name"], "hello.txt");
    assert_eq!(created.body["folder"], "docs/2026/");
    assert_eq!(created.body["key"], "docs/2026/hello.txt");
    assert_eq!(created.body["mimeType"], "text/plain");
    assert_eq!(created.body["sizeOriginal"], payload.len() as i64);
    assert_eq!(created.body["chunksTotal"], 1);
    assert_eq!(created.body["chunksUploaded"], 1);
    assert_eq!(created.body["encryption"], true);
    assert_eq!(created.body["compression"], "gzip");

    // Downloading the uploaded file decrypts and decompresses back to exact original bytes.
    let downloaded =
        raw(&app, "GET", "/v1/storage/buckets/public/files/uploaded1/download", &[("x-appwrite-key", &read_key)]).await;
    assert_eq!(downloaded.status, 200);
    assert_eq!(downloaded.body.as_ref(), payload);

    settle().await;
    let realtime = messages(&args, "PUBLISH", "realtime");
    assert_eq!(realtime.len(), 1, "{realtime:?}");
    let channels: Vec<&str> =
        realtime[0]["data"]["channels"].as_array().unwrap().iter().filter_map(Json::as_str).collect();
    assert!(channels.contains(&"buckets.public.files.uploaded1.create"));
    let audits = messages(&args, "LPUSH", "utopia-queue.queue.v1-audits");
    assert_eq!(audits.len(), 1, "{audits:?}");
    assert_eq!(audits[0]["payload"]["event"], "file.create");
    assert_eq!(audits[0]["payload"]["resource"], "file/uploaded1");

    // Duplicate non-chunked upload with the same ID returns 409 storage_file_already_exists.
    let dup = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key)],
        &[("fileId", "uploaded1")],
        Some(("file", "hello.txt", "text/plain", payload)),
    )
    .await;
    assert_eq!(dup.refusal(), (409, "storage_file_already_exists"));

    remove_databases(name);
}

#[utopia_async::test]
async fn create_file_chunked_upload_resumes_and_completes_idempotently() {
    let _uploads = configure_uploads_env();
    let name = "create_chunked";
    let pools = pools(name).await;
    let (_, db) = seed(&pools).await;

    // Enable segmented encryption (default true) and verify 2-chunk upload (> 5 MiB).
    set_bucket_fields(
        &db,
        "public",
        &[
            ("allowedFileExtensions", list(std::iter::empty::<Value>())),
            ("encryption", Value::Bool(true)),
            ("compression", Value::from("none")),
        ],
    )
    .await;

    let commands = Commands::default();
    let args = Arguments::default();
    let app = platform_cloud(&pools, Arc::new(Memory::new()), recording_redis(commands.clone(), args.clone())).await;
    let write_key = key(&["files.write"]);
    let read_key = key(&["files.read"]);

    let chunk_size = 5 * 1024 * 1024;
    let chunk1 = vec![b'A'; chunk_size];
    let chunk2 = b"tail-chunk-bytes-1234567890".to_vec();
    let total = chunk1.len() + chunk2.len();

    // Chunk 1 of 2: creates pending doc, suppresses realtime event, tracks uploads:pending:p1.
    let r1 = format!("bytes 0-{}/{total}", chunk_size - 1);
    let part1 = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key), ("content-range", &r1)],
        &[("fileId", "chunked1")],
        Some(("file", "big.txt", "text/plain", &chunk1)),
    )
    .await;
    assert_eq!(part1.status, 201, "{:?}", part1.body);
    assert_eq!(part1.body["chunksTotal"], 2);
    assert_eq!(part1.body["chunksUploaded"], 1);

    settle().await;
    assert!(messages(&args, "PUBLISH", "realtime").is_empty(), "partial chunk must not fire realtime");
    assert!(
        commands.lock().unwrap().iter().any(|c| c == "SADD uploads:pending:p1"),
        "pending upload should be tracked in Redis"
    );

    // Chunk 2 of 2: finalizes upload, emits realtime event, file becomes downloadable.
    let r2 = format!("bytes {chunk_size}-{}/{total}", total - 1);
    let part2 = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key), ("content-range", &r2), ("x-appwrite-id", "chunked1")],
        &[("fileId", "unique()")],
        Some(("file", "big.txt", "text/plain", &chunk2)),
    )
    .await;
    assert_eq!(part2.status, 201, "{:?}", part2.body);
    assert_eq!(part2.body["$id"], "chunked1");
    assert_eq!(part2.body["chunksTotal"], 2);
    assert_eq!(part2.body["chunksUploaded"], 2);
    assert_eq!(part2.body["sizeOriginal"], total as i64);

    // Re-sending a chunk for an already completed file returns 200 OK without re-emitting realtime.
    let replay = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key), ("content-range", &r2), ("x-appwrite-id", "chunked1")],
        &[("fileId", "unique()")],
        Some(("file", "big.txt", "text/plain", &chunk2)),
    )
    .await;
    assert_eq!(replay.status, 200, "{:?}", replay.body);

    settle().await;
    let realtime = messages(&args, "PUBLISH", "realtime");
    assert_eq!(realtime.len(), 1, "only completing chunk should emit realtime: {realtime:?}");

    // Download verifies full decrypted plaintext matches chunk1 + chunk2.
    let downloaded =
        raw(&app, "GET", "/v1/storage/buckets/public/files/chunked1/download", &[("x-appwrite-key", &read_key)]).await;
    assert_eq!(downloaded.status, 200);
    assert_eq!(downloaded.body.len(), total);
    assert_eq!(&downloaded.body[..chunk_size], chunk1.as_slice());
    assert_eq!(&downloaded.body[chunk_size..], chunk2.as_slice());

    remove_databases(name);
}

/// A chunked upload PHP started with a key wrapped by the project's key goes back to PHP before
/// anything is written, whether or not the request has a range.
#[utopia_async::test]
async fn create_file_refuses_to_continue_a_project_keyed_upload() {
    let _uploads = configure_uploads_env();
    let name = "create_project_keyed";
    let pools = pools(name).await;
    let (_, db) = seed(&pools).await;
    set_bucket_fields(&db, "public", &[("allowedFileExtensions", list(std::iter::empty::<Value>()))]).await;

    let commands = Commands::default();
    let app =
        platform(&pools, Arc::new(Memory::new()), recording_redis(commands.clone(), Arguments::default()), None).await;
    let write_key = key(&["files.write"]);
    let range = format!("bytes {}-{}/{}", 5 * 1024 * 1024, 5 * 1024 * 1024 + 3, 5 * 1024 * 1024 + 4);

    for metadata in [
        r#"{"encryption":{"key":"a2V5","projectKey":"1:1"}}"#,
        r#"{"encryption":{"key":"a2V5","version":"1","projectKey":null}}"#,
    ] {
        let path = temp_file(name, "pending.txt", b"first chunk");
        set_file_fields(
            &db,
            "bucket_1",
            "a",
            &[
                ("path", Value::from(path.to_string_lossy().as_ref())),
                ("sizeOriginal", Value::Int(5 * 1024 * 1024 + 4)),
                ("chunksTotal", Value::Int(2)),
                ("chunksUploaded", Value::Int(1)),
                ("metadata", Value::from(metadata)),
            ],
        )
        .await;
        for headers in [
            vec![("x-appwrite-key", write_key.as_str()), ("content-range", &range), ("x-appwrite-id", "a")],
            vec![("x-appwrite-key", write_key.as_str())],
        ] {
            let answer = send_multipart(
                &app,
                "/v1/storage/buckets/public/files",
                &headers,
                &[("fileId", "a")],
                Some(("file", "pending.txt", "text/plain", b"tail")),
            )
            .await;
            assert_eq!(answer.kind(), "general_not_implemented", "{:?}", answer.body);
            assert_eq!(answer.headers["x-appwrite-unported-reason"], "projectKey");
        }
        assert_eq!(std::fs::read(&path).unwrap(), b"first chunk");
        let stored = db.get_document("bucket_1", "a", Vec::new(), false).await.unwrap();
        assert_eq!(stored.raw("chunksUploaded"), Some(&Value::Int(1)));
    }
    // Released with each refusal, so PHP can take the same lock.
    let commands = commands.lock().unwrap();
    let locks: Vec<usize> = (0..commands.len()).filter(|i| commands[*i] == "SET storage:file:p1:public:a").collect();
    assert_eq!(locks.len(), 4);
    assert!(locks.iter().all(|i| commands[i + 1].contains("\"del\"")), "{commands:?}");
    drop(commands);

    remove_databases(name);
}

#[utopia_async::test]
async fn create_file_enforces_validators_permissions_extensions_and_signatures() {
    let _uploads = configure_uploads_env();
    let name = "create_guards";
    let pools = pools(name).await;
    let (_, db) = seed(&pools).await;

    // Allow `.PNG` (mixed case with leading dot) only, cap size at 100 bytes, grant Ada create permission on `secure`.
    set_bucket_fields(
        &db,
        "public",
        &[("allowedFileExtensions", list([Value::from(".PNG")])), ("maximumFileSize", Value::Int(100))],
    )
    .await;
    set_bucket_fields(
        &db,
        "secure",
        &[
            ("allowedFileExtensions", list(std::iter::empty::<Value>())),
            ("$permissions", list([Value::from("create(\"user:u1\")")])),
        ],
    )
    .await;
    db.update_collection(
        "bucket_2",
        utopia_database::collection::Update {
            permissions: Some(vec!["create(\"user:u1\")".to_owned()]),
            document_security: Some(true),
        },
    )
    .await
    .unwrap();

    let app =
        platform(&pools, Arc::new(Memory::new()), recording_redis(Commands::default(), Arguments::default()), None)
            .await;
    let write_key = key(&["files.write"]);

    // Invalid folder (`..` segment) -> 400 general_argument_invalid.
    let bad_folder = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key)],
        &[("fileId", "f1"), ("folder", "a/../b")],
        Some(("file", "ok.png", "image/png", b"\x89PNG\r\n\x1a\n")),
    )
    .await;
    assert_eq!(bad_folder.refusal(), (400, "general_argument_invalid"));

    // Disallowed extension -> 400 storage_file_type_unsupported.
    let bad_ext = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key)],
        &[("fileId", "f2")],
        Some(("file", "evil.exe", "application/octet-stream", b"abc")),
    )
    .await;
    assert_eq!(bad_ext.refusal(), (400, "storage_file_type_unsupported"));

    // Spoofed `.png` carrying plain-text bytes -> rejected by signature check.
    let spoofed = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key)],
        &[("fileId", "f3")],
        Some(("file", "fake.png", "image/png", b"not really a png")),
    )
    .await;
    assert_eq!(spoofed.refusal(), (400, "storage_file_type_unsupported"));

    // Mixed-case/leading-dot allowlist entry `.PNG` accepts both `logo.png` and `LOGO.PNG`.
    for (id, filename) in [("ok_lower", "logo.png"), ("ok_upper", "LOGO.PNG")] {
        let ok = send_multipart(
            &app,
            "/v1/storage/buckets/public/files",
            &[("x-appwrite-key", &write_key)],
            &[("fileId", id)],
            Some(("file", filename, "image/png", b"\x89PNG\r\n\x1a\n")),
        )
        .await;
        assert_eq!(ok.status, 201, "{filename}: {:?}", ok.body);
    }

    // Exceeds bucket maximumFileSize -> 400 storage_invalid_file_size.
    let too_big = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[("x-appwrite-key", &write_key)],
        &[("fileId", "f4")],
        Some(("file", "big.png", "image/png", &[b'x'; 101])),
    )
    .await;
    assert_eq!(too_big.refusal(), (400, "storage_invalid_file_size"));

    // Non-privileged user without bucket create permission -> 401 user_unauthorized.
    let denied = send_multipart(
        &app,
        "/v1/storage/buckets/public/files",
        &[ADA],
        &[("fileId", "f5")],
        Some(("file", "ok.png", "image/png", b"\x89PNG\r\n\x1a\n")),
    )
    .await;
    assert_eq!(denied.refusal(), (401, "user_unauthorized"));

    // Non-privileged user with create permission gets default user:u1 read/update/delete permissions.
    let ada_ok = send_multipart(
        &app,
        "/v1/storage/buckets/secure/files",
        &[ADA],
        &[("fileId", "ada1")],
        Some(("file", "note.txt", "text/plain", b"ada's note")),
    )
    .await;
    assert_eq!(ada_ok.status, 201, "{:?}", ada_ok.body);
    assert_eq!(ada_ok.body["$permissions"], json!(["read(\"user:u1\")", "update(\"user:u1\")", "delete(\"user:u1\")"]));

    // Non-privileged user cannot assign permissions for another user's role.
    let ada_bad_perm = send_multipart(
        &app,
        "/v1/storage/buckets/secure/files",
        &[ADA],
        &[("fileId", "ada2"), ("permissions[]", "read(\"user:u2\")")],
        Some(("file", "note.txt", "text/plain", b"hi")),
    )
    .await;
    assert_eq!(ada_bad_perm.refusal(), (401, "user_unauthorized"));

    remove_databases(name);
}

#[utopia_async::test]
async fn create_file_rejects_out_of_range_content_range() {
    let _uploads = configure_uploads_env();
    let name = "storage-writes-out-of-range-content-range";
    let pools = pools(name).await;
    let (_, _db) = seed(&pools).await;
    let app =
        platform(&pools, Arc::new(Memory::new()), recording_redis(Commands::default(), Arguments::default()), None)
            .await;
    let write_key = key(&["files.write"]);

    for header in [
        "bytes 9223372036854775807-9223372036854775807/9223372036854775807",
        "bytes 0-99999999999999999999/99999999999999999999",
    ] {
        let answer = send_multipart(
            &app,
            "/v1/storage/buckets/public/files",
            &[("x-appwrite-key", &write_key), ("content-range", header)],
            &[("fileId", "unique()")],
            Some(("file", "range.png", "image/png", b"hi")),
        )
        .await;
        assert_eq!(answer.refusal(), (400, "storage_invalid_content_range"), "{header}");
    }

    remove_databases(name);
}
