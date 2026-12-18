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
    ADA, Arguments, Commands, get, key, messages, platform, platform_cloud, pools, recording_redis, remove_databases,
    seed, send, send_json, settle,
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
