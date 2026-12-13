//! `GET /v1/storage/buckets/:bucketId/files` and
//! `GET /v1/storage/buckets/:bucketId/files/:fileId` as their callers see
//! them. Each test names the PHP it mirrors, under
//! `src/Appwrite/Platform/Modules/Storage/Http/Buckets/Files/`.

mod support;

use serde_json::{Value as Json, json};
use support::{ADA, BOB, bearer, get, key, query, remove_databases, serving};

/// `Model\File`'s rules, in order.
const FILE_KEYS: [&str; 16] = [
    "$id",
    "bucketId",
    "$createdAt",
    "$updatedAt",
    "$permissions",
    "name",
    "folder",
    "key",
    "signature",
    "mimeType",
    "sizeOriginal",
    "sizeActual",
    "chunksTotal",
    "chunksUploaded",
    "encryption",
    "compression",
];

fn ids(body: &Json) -> Vec<String> {
    body["files"].as_array().unwrap().iter().map(|file| file["$id"].as_str().unwrap().to_owned()).collect()
}

/// `Get.php:82-93`: a file of a bucket anyone reads, rendered through
/// `File::filter()`, by a session, a JWT and a key.
#[utopia_async::test]
async fn a_file_of_a_bucket_the_caller_reads() {
    let platform = serving("file-get").await;
    let jwt = bearer("u1", "s1");
    let read = key(&["files.read"]);
    for headers in [[ADA], [("x-appwrite-jwt", jwt.as_str())], [("x-appwrite-key", read.as_str())]] {
        let answer = get(&platform, "/v1/storage/buckets/public/files/a", &headers).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.keys(), FILE_KEYS);
        let body = &answer.body;
        assert_eq!(
            (&body["$id"], &body["bucketId"], &body["$permissions"]),
            (&json!("a"), &json!("public"), &json!([]))
        );
        assert_eq!(
            (&body["name"], &body["folder"], &body["key"]),
            (&json!("pink.png"), &json!("photos/"), &json!("photos/pink.png"))
        );
        assert_eq!(
            (&body["signature"], &body["mimeType"]),
            (&json!("5d529fd02b544198ae075bd57c1762bb"), &json!("image/png"))
        );
        assert_eq!((&body["sizeOriginal"], &body["sizeActual"]), (&json!(17890), &json!(12345)));
        assert_eq!((&body["chunksTotal"], &body["chunksUploaded"]), (&json!(1), &json!(1)));
        assert_eq!((&body["encryption"], &body["compression"]), (&json!(true), &json!("gzip")));
    }
    // No folder, no algorithm and no cipher.
    let b = get(&platform, "/v1/storage/buckets/public/files/b", &[ADA]).await;
    assert_eq!((&b.body["folder"], &b.body["key"]), (&json!(""), &json!("blue.png")));
    assert_eq!((&b.body["encryption"], &b.body["compression"]), (&json!(false), &json!("none")));

    let missing = get(&platform, "/v1/storage/buckets/public/files/missing", &[ADA]).await;
    assert_eq!(missing.refusal(), (404, "storage_file_not_found"));
    remove_databases("file-get");
}

/// `Get.php:76-91`: under file security, a caller who may not read the
/// bucket reads the files whose own permissions let them, and one who may
/// read the bucket reads every file.
#[utopia_async::test]
async fn file_security() {
    let platform = serving("file-security").await;
    let mine = get(&platform, "/v1/storage/buckets/secure/files/mine", &[ADA]).await;
    assert_eq!(mine.status, 200, "{}", mine.body);
    let theirs = get(&platform, "/v1/storage/buckets/secure/files/theirs", &[ADA]).await;
    assert_eq!(theirs.refusal(), (404, "storage_file_not_found"));
    for file in ["mine", "theirs"] {
        let bob = get(&platform, &format!("/v1/storage/buckets/secure/files/{file}"), &[BOB]).await;
        assert_eq!(bob.status, 200, "{file}: {}", bob.body);
    }

    let ada = get(&platform, "/v1/storage/buckets/secure/files", &[ADA]).await;
    assert_eq!(ada.status, 200, "{}", ada.body);
    assert_eq!((&ada.body["total"], ids(&ada.body)), (&json!(1), vec!["mine".to_owned()]));
    let bob = get(&platform, "/v1/storage/buckets/secure/files", &[BOB]).await;
    assert_eq!((&bob.body["total"], ids(&bob.body)), (&json!(2), vec!["mine".to_owned(), "theirs".to_owned()]));

    // A cursor Ada may not read is not found.
    let cursor = query(r#"{"method":"cursorAfter","values":["theirs"]}"#);
    let answer = get(&platform, &format!("/v1/storage/buckets/secure/files?{cursor}"), &[ADA]).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "File 'theirs' for the 'cursor' value not found.");
    remove_databases("file-security");
}

/// `Get.php:68-80`: a bucket the caller may not read, without file security,
/// refuses its files whatever their permissions; a disabled bucket is not
/// found but for a key.
#[utopia_async::test]
async fn closed_and_disabled_buckets() {
    let platform = serving("file-buckets").await;
    for target in ["/v1/storage/buckets/closed/files/c", "/v1/storage/buckets/closed/files"] {
        let answer = get(&platform, target, &[ADA]).await;
        assert_eq!(answer.refusal(), (401, "user_unauthorized"), "{target}");
    }
    for target in ["/v1/storage/buckets/disabled/files/d", "/v1/storage/buckets/disabled/files"] {
        let answer = get(&platform, target, &[ADA]).await;
        assert_eq!(answer.refusal(), (404, "storage_bucket_not_found"), "{target}");
    }
    let read = key(&["files.read"]);
    let with_key = [("x-appwrite-key", read.as_str())];
    for target in [
        "/v1/storage/buckets/closed/files/c",
        "/v1/storage/buckets/disabled/files/d",
        "/v1/storage/buckets/disabled/files",
    ] {
        let answer = get(&platform, target, &with_key).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
    }
    remove_databases("file-buckets");
}

/// `XList.php:97-153`: the queries, the cursor and `total`.
#[utopia_async::test]
async fn the_files_of_a_bucket() {
    let platform = serving("file-list").await;
    let all = get(&platform, "/v1/storage/buckets/public/files", &[ADA]).await;
    assert_eq!(all.status, 200, "{}", all.body);
    assert_eq!(all.keys(), ["total", "files"]);
    assert_eq!((&all.body["total"], ids(&all.body)), (&json!(2), vec!["a".to_owned(), "b".to_owned()]));
    for file in all.body["files"].as_array().unwrap() {
        let keys: Vec<&str> = file.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, FILE_KEYS);
    }

    let named = query(r#"{"method":"equal","attribute":"name","values":["blue.png"]}"#);
    let answer = get(&platform, &format!("/v1/storage/buckets/public/files?{named}"), &[ADA]).await;
    assert_eq!((&answer.body["total"], ids(&answer.body)), (&json!(1), vec!["b".to_owned()]));

    let folder = query(r#"{"method":"equal","attribute":"folder","values":["photos/"]}"#);
    let answer = get(&platform, &format!("/v1/storage/buckets/public/files?{folder}"), &[ADA]).await;
    assert_eq!(ids(&answer.body), ["a"]);

    let after = query(r#"{"method":"cursorAfter","values":["a"]}"#);
    let answer = get(&platform, &format!("/v1/storage/buckets/public/files?{after}"), &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["total"], ids(&answer.body)), (&json!(2), vec!["b".to_owned()]));

    let ordered = query(r#"{"method":"orderDesc","attribute":"name"}"#);
    let answer = get(&platform, &format!("/v1/storage/buckets/public/files?{ordered}"), &[ADA]).await;
    assert_eq!(ids(&answer.body), ["a", "b"]);

    let untotalled = get(&platform, "/v1/storage/buckets/public/files?total=false", &[ADA]).await;
    assert_eq!((&untotalled.body["total"], ids(&untotalled.body).len()), (&json!(0), 2));
    remove_databases("file-list");
}

/// A cached response must still follow the authorized document on every request.
#[utopia_async::test]
async fn file_archive_respects_authorization_and_replacement() {
    use std::sync::Arc;
    use utopia_database::{Document, Value};
    use utopia_telemetry::{Kind, MemoryTelemetry};
    let pools = support::pools("file-archive").await;
    let cache = Arc::new(utopia_cache::Memory::new());
    let (_, db) = support::seed_with_cache(&pools, cache.clone()).await;
    for (mode, expected) in [("compare", "match"), ("serve", "hit"), ("off", "")] {
        let url = &format!("/v1/storage/buckets/secure/files/{mode}");
        let name = "initial.png";
        let next = "照片.png";
        support::file(&db, ("secure", "bucket_2"), mode, name, &support::readers(&["user:u2"]), &[]).await;
        let metrics = Arc::new(MemoryTelemetry::new());
        let platform = support::observed_platform(
            &pools,
            cache.clone(),
            support::fake_redis(Default::default()),
            None,
            Arc::new(appwrite_core::platform::DefaultHooks),
            Some((mode, metrics.clone())),
        )
        .await;
        let outcome = || {
            let points = metrics.points(Kind::Counter, "storage.file.archive").unwrap_or_default();
            points.last().and_then(|p| p.attributes[0].1.as_str()).unwrap_or_default().to_owned()
        };
        for current in [name, next] {
            if current == next {
                db.update_document("bucket_2", mode, Document::from_pairs([("name", Value::from(next))]).unwrap())
                    .await
                    .unwrap();
            }
            let first = support::raw(&platform, "GET", url, &[BOB]).await;
            assert_eq!(first.status, 200);
            assert_eq!(serde_json::from_slice::<Json>(&first.body).unwrap()["name"], current);
            let initial = outcome();
            if mode == "off" {
                assert!(initial.is_empty());
            } else {
                assert!(matches!(initial.as_str(), "unshared" | "fill"));
            }
            let mut filled = initial == "fill";
            for _ in 0..4 {
                let again = support::raw(&platform, "GET", url, &[BOB]).await;
                assert_eq!(again.status, 200);
                assert_eq!(again.body, first.body);
                let result = outcome();
                if mode == "off" || filled {
                    assert_eq!(result, expected);
                } else {
                    assert!(matches!(result.as_str(), "unshared" | "fill"));
                    filled = result == "fill";
                }
            }
            assert_eq!(filled, mode != "off");
            assert_eq!(outcome(), expected);
            assert_eq!(get(&platform, url, &[ADA]).await.refusal(), (404, "storage_file_not_found"));
            assert_eq!(outcome(), expected);
        }
    }
    remove_databases("file-archive");
}
