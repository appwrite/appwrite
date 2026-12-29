//! The release routes.

mod support;

use serde_json::{Value as Json, json};
use support::{Bench, key};

const NONE: &Json = &Json::Null;

async fn bench(test: &str) -> (Bench, String) {
    (Bench::new(test).await, key(&["errors.read", "errors.write"]))
}

#[utopia_async::test]
async fn a_release_is_created_read_and_ordered_by_its_date() {
    let (bench, write) = bench("create").await;
    let headers = [("x-appwrite-key", write.as_str())];

    let old = bench.call("POST", "/v1/errors/releases", &headers, &json!({"releaseId": "r1", "version": "1.0.0", "environment": "production", "dateReleased": "2026-11-01T00:00:00.000+00:00"})).await;
    let new = bench
        .call(
            "POST",
            "/v1/errors/releases",
            &headers,
            &json!({"releaseId": "unique()", "version": "1.1.0", "commit": "7c3b1f0"}),
        )
        .await;
    let listed = bench.call("GET", "/v1/errors/releases", &headers, NONE).await;
    let read = bench.call("GET", "/v1/errors/releases/r1", &headers, NONE).await;

    assert_eq!(old.status, 201, "{}", old.body);
    assert_eq!(old.body["ordinal"], 1_793_491_200);
    assert_eq!(old.body["status"], "active");
    assert_eq!(new.status, 201, "{}", new.body);
    assert_eq!(new.body["$id"].as_str().unwrap().len(), 20);
    assert!(new.body["dateReleased"].is_string());
    assert_eq!(listed.body["total"], 2);
    assert_eq!(listed.body["releases"][0]["version"], "1.1.0");
    assert_eq!(listed.body["releases"][1]["version"], "1.0.0");
    assert_eq!(read.body["environment"], "production");
}

#[utopia_async::test]
async fn a_version_is_unique_per_environment() {
    let (bench, write) = bench("unique").await;
    let headers = [("x-appwrite-key", write.as_str())];

    let first =
        bench.call("POST", "/v1/errors/releases", &headers, &json!({"releaseId": "r1", "version": "1.0.0"})).await;
    let same =
        bench.call("POST", "/v1/errors/releases", &headers, &json!({"releaseId": "r2", "version": "1.0.0"})).await;
    let staging = bench
        .call(
            "POST",
            "/v1/errors/releases",
            &headers,
            &json!({"releaseId": "r3", "version": "1.0.0", "environment": "staging"}),
        )
        .await;
    let id = bench.call("POST", "/v1/errors/releases", &headers, &json!({"releaseId": "r1", "version": "2.0.0"})).await;

    assert_eq!(first.status, 201, "{}", first.body);
    assert_eq!(same.refusal(), (409, "errors_release_already_exists"));
    assert_eq!(staging.status, 201, "{}", staging.body);
    assert_eq!(id.refusal(), (409, "errors_release_already_exists"));
}

#[utopia_async::test]
async fn a_release_is_updated_and_deleted() {
    let (bench, write) = bench("update").await;
    let headers = [("x-appwrite-key", write.as_str())];
    bench
        .call(
            "POST",
            "/v1/errors/releases",
            &headers,
            &json!({"releaseId": "r1", "version": "1.0.0", "notes": "First"}),
        )
        .await;

    let updated = bench
        .call(
            "PATCH",
            "/v1/errors/releases/r1",
            &headers,
            &json!({"status": "archived", "dateReleased": "2026-12-01T00:00:00.000+00:00"}),
        )
        .await;
    let wrong = bench.call("PATCH", "/v1/errors/releases/r1", &headers, &json!({"status": "gone"})).await;
    let deleted = bench.call("DELETE", "/v1/errors/releases/r1", &headers, NONE).await;
    let missing = bench.call("GET", "/v1/errors/releases/r1", &headers, NONE).await;

    assert_eq!(updated.status, 200, "{}", updated.body);
    assert_eq!(updated.body["status"], "archived");
    assert_eq!(updated.body["notes"], "First");
    assert_eq!(updated.body["ordinal"], 1_796_083_200);
    assert_eq!(wrong.refusal(), (400, "general_argument_invalid"));
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert_eq!(missing.refusal(), (404, "errors_release_not_found"));
}
