//! The resource a read's usage counts against. CE fills what the request left unset with the
//! project (`app/controllers/general.php`'s `fillMissingResource()`). Cloud's usage hook (its
//! `general.php`) renders the route's `usage.resource` label as the metrics' `resourcePath` and
//! fills nothing: no Storage read sets a resource, so the metrics name none, and the stats
//! worker reads the bucket from the path. `listBuckets` has no label: the project's, as in CE.

mod support;

use std::sync::Arc;

use appwrite_core::platform::{DefaultHooks, Hooks};
use serde_json::Value as Json;
use support::{
    ADA, Arguments, Commands, get, key, messages, platform_with, pools, recording_redis, remove_databases, seed,
};
use utopia_cache::Memory;

/// An edition whose usage hook reads `usage.resource`, as Cloud's does.
struct ResourcePaths;

impl Hooks for ResourcePaths {
    fn usage_resource_path(&self) -> bool {
        true
    }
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

const NETWORK: [&str; 3] = ["network.requests", "network.inbound", "network.outbound"];

/// `(resourceType, resourceId, resourceInternalId, resourcePath)` of each metric each read of
/// `reads` queued, which are all the network's.
async fn resources(test: &str, hooks: Arc<dyn Hooks>, reads: &[&str]) -> Vec<Vec<[String; 4]>> {
    let pools = pools(test).await;
    seed(&pools).await;
    let sent = Arguments::default();
    let redis = recording_redis(Commands::default(), sent.clone());
    let platform = platform_with(&pools, Arc::new(Memory::new()), redis, None, hooks).await;
    let read = key(&["buckets.read"]);
    let mut out = Vec::new();
    for target in reads {
        let caller = if *target == "/v1/storage/buckets" || target.matches('/').count() == 4 {
            ("x-appwrite-key", read.as_str())
        } else {
            ADA
        };
        let answer = get(&platform, target, &[caller]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        let message = published(&sent).await;
        let text = |value: &Json| value.as_str().unwrap_or_default().to_owned();
        let metrics: Vec<Json> = message["payload"]["metrics"].as_array().cloned().unwrap_or_default();
        let keys: Vec<String> = metrics.iter().map(|m| text(&m["key"])).collect();
        assert_eq!(keys, NETWORK, "{target}");
        out.push(
            metrics
                .iter()
                .map(|m| {
                    [
                        text(&m["resourceType"]),
                        text(&m["resourceId"]),
                        text(&m["resourceInternalId"]),
                        text(&m["resourcePath"]),
                    ]
                })
                .collect(),
        );
    }
    remove_databases(test);
    out
}

const READS: [&str; 4] = [
    "/v1/storage/buckets",
    "/v1/storage/buckets/public",
    "/v1/storage/buckets/public/files",
    "/v1/storage/buckets/public/files/a",
];

#[utopia_async::test]
async fn ce_counts_every_read_against_the_project() {
    for metrics in resources("usage-ce", Arc::new(DefaultHooks), &READS).await {
        for metric in metrics {
            assert_eq!((metric[0].as_str(), metric[1].as_str(), metric[3].as_str()), ("project", "p1", ""));
            assert!(!metric[2].is_empty());
        }
    }
}

/// Each read's `usage.resource` (`Buckets/Get.php:32`, `Buckets/Files/Get.php:36`,
/// `Buckets/Files/XList.php:45`), rendered; `Buckets/XList.php` has none.
#[utopia_async::test]
async fn an_edition_reads_the_usage_resource() {
    let all = resources("usage-edition", Arc::new(ResourcePaths), &READS).await;
    let paths = ["", "bucket/public", "bucket/public", "bucket/public/file/a"];
    for ((target, metrics), path) in READS.iter().zip(all).zip(paths) {
        for metric in metrics {
            if path.is_empty() {
                assert_eq!(
                    (metric[0].as_str(), metric[1].as_str(), metric[3].as_str()),
                    ("project", "p1", ""),
                    "{target}"
                );
            } else {
                let empty = String::new();
                assert_eq!(metric, [empty.clone(), empty.clone(), empty, path.to_owned()], "{target}");
            }
        }
    }
}
