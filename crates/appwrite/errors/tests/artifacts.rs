//! The artifact routes: source maps uploaded to a release.

mod support;

use serde_json::{Value as Json, json};
use support::{Bench, artifacts, key};

const NONE: &Json = &Json::Null;
const MAP: &[u8] = include_bytes!("fixtures/sourcemaps/vite/main-vRHGFB4m.js.map");

/// A bench with release `test`, whose artifacts no other test touches, and the path of its artifacts.
async fn bench(test: &str) -> (Bench, String, String) {
    artifacts();
    let bench = Bench::new(test).await;
    let write = key(&["errors.read", "errors.write"]);
    let release = json!({"releaseId": test, "version": "1.0.0"});
    let created = bench.call("POST", "/v1/errors/releases", &[("x-appwrite-key", write.as_str())], &release).await;
    assert_eq!(created.status, 201, "{}", created.body);
    (bench, write, format!("/v1/errors/releases/{test}/artifacts"))
}

/// The files kept for release `release`.
fn files(release: &str) -> Vec<std::path::PathBuf> {
    let folder = artifacts().join("app-p1").join(release);
    std::fs::read_dir(folder).map(|entries| entries.flatten().map(|entry| entry.path()).collect()).unwrap_or_default()
}

#[utopia_async::test]
async fn a_source_map_is_uploaded_listed_read_and_deleted() {
    let (bench, write, path) = bench("artifacts").await;
    let path = path.as_str();
    let headers = [("x-appwrite-key", write.as_str())];
    let name = "~/assets/main-vRHGFB4m.js.map";

    let created = bench.upload(path, &headers, &[("name", name)], Some(MAP)).await;
    let id = created.body["$id"].as_str().unwrap_or_default().to_owned();
    let listed = bench.call("GET", path, &headers, NONE).await;
    let read = bench.call("GET", &format!("{path}/{id}"), &headers, NONE).await;
    let stored: Vec<Vec<u8>> = files("artifacts").iter().map(|file| std::fs::read(file).unwrap()).collect();
    let deleted = bench.call("DELETE", &format!("{path}/{id}"), &headers, NONE).await;
    let missing = bench.call("GET", &format!("{path}/{id}"), &headers, NONE).await;

    assert_eq!(created.status, 201, "{}", created.body);
    assert_eq!(created.body["releaseId"], "artifacts");
    assert_eq!(created.body["type"], "sourcemap");
    assert_eq!(created.body["name"], name);
    assert_eq!(created.body["size"], MAP.len());
    assert_eq!(created.body["checksum"].as_str().unwrap().len(), 64);
    assert_eq!(listed.body["total"], 1);
    assert_eq!(listed.body["artifacts"][0]["$id"], id.as_str());
    assert_eq!(read.body["name"], name);
    assert_eq!(stored, [MAP]);
    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert_eq!(missing.refusal(), (404, "errors_artifact_not_found"));
    assert!(files("artifacts").is_empty());
}

#[utopia_async::test]
async fn uploading_a_name_again_replaces_its_file() {
    let (bench, write, path) = bench("replace").await;
    let path = path.as_str();
    let headers = [("x-appwrite-key", write.as_str())];
    let with_id = br#"{"version":3,"sources":["a.js"],"names":[],"mappings":"AAAA","debugId":"C941D872-B14E-4D8F-9A6A-5C3E2A1B0F00"}"#;

    let first = bench.upload(path, &headers, &[("name", "~/app.js.map")], Some(MAP)).await;
    let again = bench.upload(path, &headers, &[("name", "~/app.js.map")], Some(with_id)).await;
    let other = bench.upload(path, &headers, &[("name", "~/other.js.map")], Some(MAP)).await;
    let listed = bench.call("GET", path, &headers, NONE).await;
    let query = "%7B%22method%22%3A%22equal%22%2C%22attribute%22%3A%22debugId%22%2C%22values%22%3A%5B%22c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00%22%5D%7D";
    let by_debug_id = bench.call("GET", &format!("{path}?queries[]={query}"), &headers, NONE).await;

    assert_eq!(first.status, 201, "{}", first.body);
    assert_eq!(again.status, 201, "{}", again.body);
    assert_eq!(again.body["$id"], first.body["$id"]);
    assert_eq!(again.body["debugId"], "c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00");
    assert_ne!(again.body["checksum"], first.body["checksum"]);
    assert_ne!(other.body["$id"], first.body["$id"]);
    assert_eq!(listed.body["total"], 2);
    assert_eq!(by_debug_id.body["total"], 1, "{}", by_debug_id.body);
    assert_eq!(files("replace").len(), 2);
}

#[utopia_async::test]
async fn an_upload_is_refused_without_a_map_a_release_or_the_scope() {
    let (bench, write, path) = bench("refused").await;
    let path = path.as_str();
    let headers = [("x-appwrite-key", write.as_str())];
    let read = key(&["errors.read"]);

    let invalid = bench.upload(path, &headers, &[("name", "~/app.js.map")], Some(b"console.log(1)")).await;
    let empty = bench.upload(path, &headers, &[("name", "~/app.js.map")], None).await;
    let unnamed = bench.upload(path, &headers, &[], Some(MAP)).await;
    let release =
        bench.upload("/v1/errors/releases/missing/artifacts", &headers, &[("name", "~/app.js.map")], Some(MAP)).await;
    let scope = bench.upload(path, &[("x-appwrite-key", read.as_str())], &[("name", "~/app.js.map")], Some(MAP)).await;
    let listed = bench.call("GET", "/v1/errors/releases/missing/artifacts", &headers, NONE).await;

    assert_eq!(invalid.refusal(), (400, "errors_artifact_invalid"));
    assert_eq!(empty.refusal(), (400, "storage_file_empty"));
    assert_eq!(unnamed.status, 400, "{}", unnamed.body);
    assert_eq!(release.refusal(), (404, "errors_release_not_found"));
    assert_eq!(scope.refusal(), (401, "general_unauthorized_scope"));
    assert_eq!(listed.refusal(), (404, "errors_release_not_found"));
}

#[utopia_async::test]
async fn deleting_a_release_deletes_its_artifacts() {
    let (bench, write, path) = bench("cascade").await;
    let path = path.as_str();
    let headers = [("x-appwrite-key", write.as_str())];
    let created = bench.upload(path, &headers, &[("name", "~/app.js.map")], Some(MAP)).await;

    let deleted = bench.call("DELETE", "/v1/errors/releases/cascade", &headers, NONE).await;
    let id = created.body["$id"].as_str().unwrap();
    let artifact = bench.db.get_document("errorArtifacts", id, Vec::new(), false).await.unwrap();

    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert!(artifact.is_empty());
    assert!(files("cascade").is_empty());
}
