//! `GET /v1/storage/buckets` and `GET /v1/storage/buckets/:bucketId` as
//! their callers see them. Each test names the PHP it mirrors, under
//! `src/Appwrite/Platform/Modules/Storage/Http/`.

mod support;

use serde_json::{Value as Json, json};
use support::{ADA, get, key, query, remove_databases, serving};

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
