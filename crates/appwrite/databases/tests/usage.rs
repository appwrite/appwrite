//! The resource a read's usage counts against. CE fills what the request left unset with the
//! project (`app/controllers/general.php`'s `fillMissingResource()`), so the network metrics
//! are the project's. Cloud's usage hook (its `general.php`) renders the route's
//! `usage.resource` label as the metrics' `resourcePath` and fills nothing, so the network
//! metrics keep the database `Documents\Get` and `XList` set (`setResource('database')`).

mod support;

use std::sync::Arc;

use appwrite_core::platform::{DefaultHooks, Hooks};
use serde_json::Value as Json;
use support::{
    Arguments, Commands, Stack, key, messages, platform_with, pools, recording_redis, remove_databases, seed,
};
use utopia_cache::Memory;

/// An edition whose usage hook reads `usage.resource`, as Cloud's does.
struct ResourcePaths;

impl Hooks for ResourcePaths {
    fn usage_resource_path(&self) -> bool {
        true
    }
}

async fn stack(test: &str, hooks: Arc<dyn Hooks>) -> Stack {
    let pools = pools(test).await;
    let seeded = seed(&pools).await;
    let sent = Arguments::default();
    let redis = recording_redis(Commands::default(), sent.clone());
    let platform = platform_with(&pools, Arc::new(Memory::new()), redis, None, "self-hosted", hooks)
        .await
        .module(&appwrite_databases::Databases);
    Stack { platform, seeded, sent }
}

/// The usage message the request queued: polled until the shutdown job's background task
/// publishes it, failing after 10 seconds. Each request queues exactly one.
async fn published(sent: &Arguments) -> Json {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let mut queued = messages(sent, "LPUSH", "utopia-queue.queue.v1-stats-usage");
        if !queued.is_empty() {
            assert_eq!(queued.len(), 1, "a request queued more than one usage message: {queued:?}");
            sent.lock().unwrap().clear();
            return queued.remove(0);
        }
        assert!(std::time::Instant::now() < deadline, "no usage message was queued within 10 seconds");
        utopia_async::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// `(key, resourceType, resourceId, resourceInternalId, resourcePath)` of each metric queued.
async fn metrics(stack: &Stack) -> Vec<[String; 5]> {
    let message = published(&stack.sent).await;
    let text = |value: &Json| value.as_str().unwrap_or_default().to_owned();
    message["payload"]["metrics"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            [
                text(&m["key"]),
                text(&m["resourceType"]),
                text(&m["resourceId"]),
                text(&m["resourceInternalId"]),
                text(&m["resourcePath"]),
            ]
        })
        .collect()
}

const KEYS: [&str; 4] = ["databases.operations.reads", "network.requests", "network.inbound", "network.outbound"];

#[utopia_async::test]
async fn ce_counts_the_network_against_the_project() {
    let stack = stack("usage-ce", Arc::new(DefaultHooks)).await;
    let key = key(&["documents.read"]);
    let answer = stack.get("/v1/databases/legacy/collections/books/documents/b1", &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let legacy = stack.seeded.legacy.clone();
    let project = stack.seeded.project.clone();
    let expected: Vec<[String; 5]> = KEYS
        .iter()
        .map(|k| {
            let (kind, id, internal) = if k.starts_with("databases.") {
                ("database", "legacy", legacy.as_str())
            } else {
                ("project", "p1", project.as_str())
            };
            [k.to_string(), kind.to_owned(), id.to_owned(), internal.to_owned(), String::new()]
        })
        .collect();
    assert_eq!(metrics(&stack).await, expected);
    remove_databases("usage-ce");
}

/// PHP: `Usage\Context::setHostname()`, given the `Origin`, else the request's own host.
#[utopia_async::test]
async fn the_network_metrics_name_the_origin_s_host() {
    let stack = stack("usage-origin", Arc::new(DefaultHooks)).await;
    let key = key(&["documents.read"]);
    for (origin, hostname) in [("null", "null"), ("https://Example.com:443", "example.com")] {
        let headers = [("x-appwrite-key", key.as_str()), ("origin", origin)];
        let answer = stack.get("/v1/databases/legacy/collections/books/documents/b1", &headers).await;
        assert_eq!(answer.status, 200, "{origin}: {}", answer.raw);
        let message = published(&stack.sent).await;
        let metrics = message["payload"]["metrics"].as_array().unwrap();
        for key in ["network.requests", "network.inbound", "network.outbound"] {
            let metric = metrics.iter().find(|metric| metric["key"] == key).unwrap();
            assert_eq!(metric["hostname"], hostname, "{origin}: {metric}");
        }
    }
    remove_databases("usage-origin");
}

/// Each read's `usage.resource` (`Documents/Get.php:47`, `Documents/XList.php:59`,
/// `TablesDB/Tables/Rows/Get.php:38`, `TablesDB/Tables/Rows/XList.php:40`), rendered.
#[utopia_async::test]
async fn an_edition_reads_the_usage_resource() {
    let stack = stack("usage-edition", Arc::new(ResourcePaths)).await;
    let documents = key(&["documents.read", "rows.read"]);
    let legacy = stack.seeded.legacy.clone();
    for (target, path) in [
        ("/v1/databases/legacy/collections/books/documents/b1", "database/legacy/collection/books/document/b1"),
        ("/v1/databases/legacy/collections/books/documents", "database/legacy/collection/books/documents"),
        ("/v1/tablesdb/tables/tables/people/rows/r1", "database/tables/table/people"),
        ("/v1/tablesdb/tables/tables/people/rows", "database/tables/table/people"),
    ] {
        let answer = stack.get(target, &[("x-appwrite-key", &documents)]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.raw);
        let metrics = metrics(&stack).await;
        let keys: Vec<&str> = metrics.iter().map(|m| m[0].as_str()).collect();
        assert_eq!(keys, KEYS, "{target}");
        let database = if target.starts_with("/v1/tablesdb/") { "tables" } else { "legacy" };
        for metric in &metrics {
            // The network metrics keep the database the read set, as PHP's context does.
            assert_eq!((metric[1].as_str(), metric[2].as_str()), ("database", database), "{target}: {metric:?}");
            assert_eq!(metric[4], path, "{target}: {metric:?}");
        }
        if database == "legacy" {
            assert!(metrics.iter().all(|m| m[3] == legacy), "{target}: {metrics:?}");
        }
    }
    // A write can include body fields with the same names as path parameters.
    let key = key(&["documents.read", "documents.write"]);
    let body = serde_json::json!({"databaseId": "other", "collectionId": "other", "data": {"title": "Changed"}});
    let answer = support::send_json(
        &stack.platform,
        "PATCH",
        "/v1/databases/legacy/collections/books/documents/b1",
        &[("x-appwrite-key", &key)],
        Some(&body),
    )
    .await;
    assert_eq!(answer.status, 200, "{}", answer.raw);
    let written = metrics(&stack).await;
    assert!(!written.is_empty());
    assert!(written.iter().all(|metric| metric[4] == "database/legacy/collection/books/document/b1"));
    remove_databases("usage-edition");
}
