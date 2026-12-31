//! `GET /v1/storage/buckets` and `GET /v1/storage/buckets/:bucketId` as
//! their callers see them. Each test names the PHP it mirrors, under
//! `src/Appwrite/Platform/Modules/Storage/Http/`.

mod support;

use std::sync::Arc;

use serde_json::{Value as Json, json};
use utopia_cache::Memory;

use support::{
    ADA, Arguments, Commands, get, key, messages, platform_cloud, pools, query, recording_redis, remove_databases,
    seed_with_key, send, send_json, send_multipart, serving, settle,
};

/// `Model\Bucket`'s rules, in order.
const BUCKET_KEYS: [&str; 16] = [
    "$id",
    "$createdAt",
    "$updatedAt",
    "$permissions",
    "fileSecurity",
    "name",
    "description",
    "enabled",
    "maximumFileSize",
    "allowedFileExtensions",
    "compression",
    "encryption",
    "antivirus",
    "transformations",
    "stripMetadata",
    "totalSize",
];

/// `Buckets/Get.php:31` and `Buckets/XList.php:38`: `buckets.read`, which a
/// session does not hold (`app/config/roles.php`).
#[utopia_async::test]
async fn a_session_and_a_key_without_the_scope_are_refused() {
    let platform = serving("bucket-scope").await;
    let files_only = key(&["files.read"]);
    for target in ["/v1/storage/buckets", "/v1/storage/buckets/public"] {
        let ada = get(&platform, target, &[ADA]).await;
        assert_eq!(ada.refusal(), (401, "general_unauthorized_scope"), "{target}");
        let answer = get(&platform, target, &[("x-appwrite-key", &files_only)]).await;
        assert_eq!(answer.refusal(), (401, "general_unauthorized_scope"), "{target}");
    }
    remove_databases("bucket-scope");
}

/// `Buckets/Get.php:58-66`: the bucket, with `totalSize` set to `0`, a
/// disabled one too, and `storage_bucket_not_found` for a missing one.
#[utopia_async::test]
async fn a_bucket() {
    let platform = serving("bucket-get").await;
    let read = key(&["buckets.read"]);
    let with_key = [("x-appwrite-key", read.as_str())];

    let public = get(&platform, "/v1/storage/buckets/public", &with_key).await;
    assert_eq!(public.status, 200, "{}", public.body);
    assert_eq!(public.keys(), BUCKET_KEYS);
    let body = &public.body;
    assert_eq!(
        (&body["$id"], &body["name"], &body["description"]),
        (&json!("public"), &json!("public"), &json!("The public bucket"))
    );
    assert_eq!(body["$permissions"], json!(["read(\"any\")"]));
    assert_eq!((&body["fileSecurity"], &body["enabled"]), (&json!(false), &json!(true)));
    assert_eq!(
        (&body["maximumFileSize"], &body["allowedFileExtensions"]),
        (&json!(30_000_000), &json!(["jpg", "png"]))
    );
    assert_eq!(
        (&body["compression"], &body["encryption"], &body["antivirus"]),
        (&json!("gzip"), &json!(true), &json!(false))
    );
    assert_eq!(
        (&body["transformations"], &body["stripMetadata"], &body["totalSize"]),
        (&json!(true), &json!(false), &json!(0))
    );
    assert!(body["$createdAt"].as_str().unwrap().ends_with("+00:00"), "{body}");

    let disabled = get(&platform, "/v1/storage/buckets/disabled", &with_key).await;
    assert_eq!((disabled.status, &disabled.body["enabled"]), (200, &json!(false)));

    let missing = get(&platform, "/v1/storage/buckets/missing", &with_key).await;
    assert_eq!(missing.refusal(), (404, "storage_bucket_not_found"));
    assert_eq!(missing.body["message"], "Storage bucket with the requested ID could not be found.");
    remove_databases("bucket-get");
}

/// `Buckets/XList.php:67-114`: every bucket, the queries, `search`, the
/// cursor and `total`.
#[utopia_async::test]
async fn the_buckets() {
    let platform = serving("bucket-list").await;
    let read = key(&["buckets.read"]);
    let with_key = [("x-appwrite-key", read.as_str())];
    let ids = |body: &Json, key: &str| -> Vec<String> {
        body[key].as_array().unwrap().iter().map(|item| item["$id"].as_str().unwrap().to_owned()).collect()
    };

    let all = get(&platform, "/v1/storage/buckets", &with_key).await;
    assert_eq!(all.status, 200, "{}", all.body);
    assert_eq!(all.keys(), ["total", "buckets"]);
    assert_eq!(all.body["total"], 4);
    assert_eq!(ids(&all.body, "buckets"), ["public", "secure", "closed", "disabled"]);
    for bucket in all.body["buckets"].as_array().unwrap() {
        let keys: Vec<&str> = bucket.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, BUCKET_KEYS);
        assert_eq!(bucket["totalSize"], 0);
    }

    let enabled = query(r#"{"method":"equal","attribute":"enabled","values":[false]}"#);
    let disabled = get(&platform, &format!("/v1/storage/buckets?{enabled}"), &with_key).await;
    assert_eq!((&disabled.body["total"], ids(&disabled.body, "buckets")), (&json!(1), vec!["disabled".to_owned()]));

    let stripped = query(r#"{"method":"equal","attribute":"stripMetadata","values":[false]}"#);
    let answer = get(&platform, &format!("/v1/storage/buckets?{stripped}"), &with_key).await;
    assert_eq!((answer.status, &answer.body["total"]), (200, &json!(4)), "{}", answer.body);

    let limit = query(r#"{"method":"limit","values":[1]}"#);
    let after = query(r#"{"method":"cursorAfter","values":["secure"]}"#);
    let page = get(&platform, &format!("/v1/storage/buckets?{limit}&{after}"), &with_key).await;
    assert_eq!(page.status, 200, "{}", page.body);
    // `total` counts the filters alone: the cursor and the limit do not narrow it.
    assert_eq!((&page.body["total"], ids(&page.body, "buckets")), (&json!(4), vec!["closed".to_owned()]));

    let untotalled = get(&platform, "/v1/storage/buckets?total=false", &with_key).await;
    assert_eq!((&untotalled.body["total"], ids(&untotalled.body, "buckets").len()), (&json!(0), 4));
    remove_databases("bucket-list");
}

/// `Buckets/Create.php`, `Buckets/Update.php`, `Buckets/Delete.php`: `buckets.write` is required.
#[utopia_async::test]
async fn bucket_writes_require_buckets_write_scope() {
    let platform = serving("bucket-write-scope").await;
    let read_only = key(&["buckets.read"]);

    let created = send_json(
        &platform,
        "POST",
        "/v1/storage/buckets",
        &[("x-appwrite-key", &read_only)],
        &json!({ "bucketId": "b1", "name": "B1" }),
    )
    .await;
    assert_eq!(created.refusal(), (401, "general_unauthorized_scope"));

    let updated =
        send_json(&platform, "PUT", "/v1/storage/buckets/public", &[ADA], &json!({ "name": "Renamed" })).await;
    assert_eq!(updated.refusal(), (401, "general_unauthorized_scope"));

    let deleted = send(&platform, "DELETE", "/v1/storage/buckets/public", &[("x-appwrite-key", &read_only)]).await;
    assert_eq!(deleted.refusal(), (401, "general_unauthorized_scope"));

    remove_databases("bucket-write-scope");
}

/// `Buckets/Create.php`: creates the bucket doc and `bucket_<seq>` collection so files can be
/// uploaded immediately, supports `unique()`, aggregates `write(...)` permissions, and refuses
/// duplicates with 409.
#[utopia_async::test]
async fn create_bucket_creates_collection_and_accepts_files() {
    let uploads = std::env::temp_dir().join(format!("appwrite-storage-buckets-uploads-{}", std::process::id()));
    std::fs::create_dir_all(&uploads).unwrap();
    // SAFETY: test-only env setup before creating buckets/files.
    unsafe {
        std::env::set_var("_APP_RUST_STORAGE_UPLOADS", &uploads);
        std::env::set_var("_APP_STORAGE_LIMIT", "5368709120");
    }
    let name = "bucket-create";
    let pools = pools(name).await;
    let (_, db) = seed_with_key(&pools).await;

    let commands = Commands::default();
    let args = Arguments::default();
    let redis = recording_redis(commands, args.clone());
    let app = platform_cloud(&pools, Arc::new(Memory::new()), redis).await;
    let write_key = key(&["buckets.write", "buckets.read", "files.write", "files.read"]);
    let auth = [("x-appwrite-key", write_key.as_str())];

    let created = send_json(
        &app,
        "POST",
        "/v1/storage/buckets",
        &auth,
        &json!({
            "bucketId": "avatars",
            "name": "Avatars",
            "description": "User profile images",
            "permissions": ["read(\"any\")", "write(\"users\")"],
            "fileSecurity": true,
            "enabled": true,
            "maximumFileSize": 0,
            "allowedFileExtensions": ["png", "jpg"],
            "compression": "gzip",
            "encryption": false,
            "antivirus": false,
            "transformations": true,
            "stripMetadata": true,
        }),
    )
    .await;
    assert_eq!(created.status, 201, "{}", created.body);
    assert_eq!(created.keys(), BUCKET_KEYS);
    assert_eq!(created.body["$id"], "avatars");
    assert_eq!(created.body["name"], "Avatars");
    assert_eq!(created.body["description"], "User profile images");
    assert_eq!(
        created.body["$permissions"],
        json!(["read(\"any\")", "create(\"users\")", "update(\"users\")", "delete(\"users\")"])
    );
    assert_eq!(created.body["fileSecurity"], true);
    assert_eq!(created.body["maximumFileSize"], 0);
    assert_eq!(created.body["allowedFileExtensions"], json!(["png", "jpg"]));
    assert_eq!(created.body["compression"], "gzip");
    assert_eq!(created.body["encryption"], false);
    assert_eq!(created.body["antivirus"], false);
    assert_eq!(created.body["transformations"], true);
    assert_eq!(created.body["stripMetadata"], true);

    // Backing `bucket_<sequence>` collection exists with matching permissions and documentSecurity.
    let bucket_doc = db.get_document("buckets", "avatars", Vec::new(), false).await.unwrap();
    let seq = appwrite_core::database::documents::sequence_text(&bucket_doc);
    let collection = db.get_collection(&format!("bucket_{seq}")).await.unwrap();
    assert!(!collection.is_empty(), "bucket_{seq} collection must be created");
    assert!(collection.document_security());

    // Duplicate ID returns 409 storage_bucket_already_exists.
    let dup =
        send_json(&app, "POST", "/v1/storage/buckets", &auth, &json!({ "bucketId": "avatars", "name": "Dup" })).await;
    assert_eq!(dup.refusal(), (409, "storage_bucket_already_exists"));

    // `unique()` generates a 20-char ID.
    let uniq =
        send_json(&app, "POST", "/v1/storage/buckets", &auth, &json!({ "bucketId": "unique()", "name": "Unique" }))
            .await;
    assert_eq!(uniq.status, 201, "{}", uniq.body);
    assert_eq!(uniq.body["$id"].as_str().unwrap().len(), 20);

    // Invalid compression is rejected.
    let bad = send_json(
        &app,
        "POST",
        "/v1/storage/buckets",
        &auth,
        &json!({ "bucketId": "bad-comp", "name": "Bad", "compression": "lz4" }),
    )
    .await;
    assert_eq!(bad.refusal(), (400, "general_argument_invalid"));

    // A file can immediately be uploaded into the newly created bucket.
    let uploaded = send_multipart(
        &app,
        "/v1/storage/buckets/avatars/files",
        &auth,
        &[("fileId", "pic1")],
        Some(("file", "pic1.png", "image/png", b"\x89PNG\r\n\x1a\nhello")),
    )
    .await;
    assert_eq!(uploaded.status, 201, "{}", uploaded.body);
    assert_eq!(uploaded.body["$id"], "pic1");

    settle().await;
    let audits = messages(&args, "LPUSH", "utopia-queue.queue.v1-audits");
    assert!(audits.iter().any(|m| m["payload"]["event"] == "bucket.create"), "audits={audits:?}");

    remove_databases(name);
}

/// `Buckets/Update.php`: sparse updates preserve omitted fields, explicit updates propagate
/// `permissions` and `fileSecurity` to `bucket_<seq>`, and missing buckets return 404.
#[utopia_async::test]
async fn update_bucket_is_sparse_and_updates_collection() {
    let name = "bucket-update";
    let pools = pools(name).await;
    let (_, db) = seed_with_key(&pools).await;

    let commands = Commands::default();
    let args = Arguments::default();
    let redis = recording_redis(commands, args.clone());
    let app = platform_cloud(&pools, Arc::new(Memory::new()), redis).await;
    let write_key = key(&["buckets.write", "buckets.read"]);
    let auth = [("x-appwrite-key", write_key.as_str())];

    // Sparse update: only `name` sent -> all other fields keep their existing values.
    let sparse =
        send_json(&app, "PUT", "/v1/storage/buckets/public", &auth, &json!({ "name": "Public Renamed" })).await;
    assert_eq!(sparse.status, 200, "{}", sparse.body);
    assert_eq!(sparse.body["name"], "Public Renamed");
    assert_eq!(sparse.body["description"], "The public bucket");
    assert_eq!(sparse.body["$permissions"], json!(["read(\"any\")"]));
    assert_eq!(sparse.body["fileSecurity"], false);
    assert_eq!(sparse.body["compression"], "gzip");
    assert_eq!(sparse.body["maximumFileSize"], 30_000_000);
    assert_eq!(sparse.body["allowedFileExtensions"], json!(["jpg", "png"]));

    // Explicit update: changes permissions, fileSecurity, description, stripMetadata and propagates
    // permissions + documentSecurity to `bucket_1`.
    let full = send_json(
        &app,
        "PUT",
        "/v1/storage/buckets/public",
        &auth,
        &json!({
            "name": "Public Updated",
            "description": "New description",
            "permissions": ["read(\"users\")", "write(\"users\")"],
            "fileSecurity": true,
            "enabled": false,
            "stripMetadata": true,
        }),
    )
    .await;
    assert_eq!(full.status, 200, "{}", full.body);
    assert_eq!(full.body["name"], "Public Updated");
    assert_eq!(full.body["description"], "New description");
    assert_eq!(
        full.body["$permissions"],
        json!(["read(\"users\")", "create(\"users\")", "update(\"users\")", "delete(\"users\")"])
    );
    assert_eq!(full.body["fileSecurity"], true);
    assert_eq!(full.body["enabled"], false);
    assert_eq!(full.body["stripMetadata"], true);

    db.purge_cached_collection("bucket_1").await.unwrap();
    let collection = db.get_collection("bucket_1").await.unwrap();
    assert!(collection.document_security());
    assert_eq!(
        collection.permissions().unwrap(),
        vec!["read(\"users\")", "create(\"users\")", "update(\"users\")", "delete(\"users\")"]
    );

    // Missing bucket returns 404.
    let missing = send_json(&app, "PUT", "/v1/storage/buckets/nope", &auth, &json!({ "name": "X" })).await;
    assert_eq!(missing.refusal(), (404, "storage_bucket_not_found"));

    remove_databases(name);
}

/// `Buckets/Delete.php`: deletes the bucket document, dispatches `v1-deletes` (`type = "document"`
/// with string `$sequence`) and `v1-stats-resources` (zeroing the bucket's `storage` gauge), and
/// returns 204.
#[utopia_async::test]
async fn delete_bucket_removes_doc_and_enqueues_delete_and_stats_resources() {
    let name = "bucket-delete";
    let pools = pools(name).await;
    let _ = seed_with_key(&pools).await;

    let commands = Commands::default();
    let args = Arguments::default();
    let redis = recording_redis(commands, args.clone());
    let app = platform_cloud(&pools, Arc::new(Memory::new()), redis).await;
    let write_key = key(&["buckets.write", "buckets.read"]);
    let auth = [("x-appwrite-key", write_key.as_str())];

    let before = utopia_database::datetime::now();
    let deleted = send(&app, "DELETE", "/v1/storage/buckets/public", &auth).await;
    let after_delete = utopia_database::datetime::now();
    assert_eq!(deleted.status, 204, "{}", deleted.body);

    // Bucket is gone.
    let after = get(&app, "/v1/storage/buckets/public", &auth).await;
    assert_eq!(after.refusal(), (404, "storage_bucket_not_found"));

    // Deleting again returns 404.
    let missing = send(&app, "DELETE", "/v1/storage/buckets/public", &auth).await;
    assert_eq!(missing.refusal(), (404, "storage_bucket_not_found"));

    settle().await;
    let deletes = messages(&args, "LPUSH", "utopia-queue.queue.v1-deletes");
    assert_eq!(deletes.len(), 1, "deletes={deletes:?}");
    assert_eq!(deletes[0]["payload"]["type"], "document");
    assert_eq!(deletes[0]["payload"]["document"]["$id"], "public");
    assert_eq!(deletes[0]["payload"]["document"]["$sequence"], "1");
    // The worker keeps files written after this, which a bucket created again under the ID owns.
    let datetime = deletes[0]["payload"]["datetime"].as_str().expect("datetime");
    assert!(before.as_str() <= datetime && datetime <= after_delete.as_str(), "datetime={datetime}");

    let stats = messages(&args, "LPUSH", "utopia-queue.queue.v1-stats-resources");
    assert_eq!(stats.len(), 1, "stats={stats:?}");
    assert_eq!(
        stats[0]["payload"]["gauges"],
        json!([{
            "metric": "storage",
            "value": 0,
            "service": "storage",
            "resourceType": "bucket",
            "resourceId": "public",
        }])
    );

    let audits = messages(&args, "LPUSH", "utopia-queue.queue.v1-audits");
    assert!(audits.iter().any(|m| m["payload"]["event"] == "bucket.delete"), "audits={audits:?}");

    remove_databases(name);
}
