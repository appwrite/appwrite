//! Shadow mode (`appwrite_core::shadow`): every Sites read served by a shadow process writes
//! nothing to the databases and attempts no write the guards have to refuse, and answers as the
//! same read does live. Every Sites write is left to PHP: a shadow process refuses it.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::platform::DefaultHooks;
use appwrite_core::shadow::Shadow;
use support::{
    ClickHouse, Commands, all_rows, fake_redis, get, key, log, platform_with, pools, remove_databases, rows, seed,
    send, total,
};
use utopia_telemetry::NoTelemetry;

const READS: [&str; 8] = [
    "/v1/sites/st1",
    "/v1/sites",
    "/v1/sites/st1/deployments/d1",
    "/v1/sites/st1/deployments",
    "/v1/sites/st1/logs/l1",
    "/v1/sites/st1/logs",
    "/v1/sites/st1/variables/v1",
    "/v1/sites/st1/variables",
];

const WRITES: [(&str, &str); 4] =
    [("POST", "/v1/sites"), ("PUT", "/v1/sites/st1"), ("DELETE", "/v1/sites/st1"), ("DELETE", "/v1/sites/st1/logs/l1")];

#[utopia_async::test]
async fn shadow_sites_reads_write_nothing() {
    let pools = pools("shadow").await;
    let seeded = seed(&pools).await;
    let stored = Arc::new(Mutex::new(vec![log("l1", &seeded.st1, "completed", "2099-01-01 00:00:00.000")]));
    let logs = stored.clone();
    let clickhouse =
        ClickHouse::start(
            move |received| {
                if received.sql.contains("count()") { total(1) } else { rows(&logs.lock().unwrap()) }
            },
        );
    let before = all_rows(&seeded.platform, &seeded.project).await;
    let key = key(&["sites.read", "log.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let shadow = Arc::new(Shadow::default());
    let shadowed = platform_with(
        &pools,
        Some(&clickhouse),
        fake_redis(Commands::default()),
        Some(shadow.clone()),
        Arc::new(DefaultHooks),
        Arc::new(NoTelemetry),
    )
    .await;
    let mut shadow_bodies = Vec::new();
    for target in READS {
        let answer = get(&shadowed, target, &headers).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        shadow_bodies.push(answer.body);
    }
    for (method, target) in WRITES {
        let answer = send(&shadowed, method, target, &headers).await;
        assert_eq!(answer.status, 405, "{method} {target}: {}", answer.body);
    }
    assert_eq!(get(&shadowed, "/v1/sites/nope", &headers).await.status, 404);
    // Lists PHP serves: they are not the id of `/v1/sites/:siteId`.
    for list in ["frameworks", "templates", "specifications"] {
        let answer = get(&shadowed, &format!("/v1/sites/{list}"), &headers).await;
        let reason = answer.headers.get("x-appwrite-unported-reason").map(String::as_str);
        assert_eq!((answer.status, reason), (404, Some("notFound")), "{list}");
    }
    utopia_async::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(all_rows(&seeded.platform, &seeded.project).await, before, "a shadow read changed the databases");
    assert_eq!(shadow.blocked_total(), 0, "a shadow read attempted a write the guards had to refuse");

    let live = platform_with(
        &pools,
        Some(&clickhouse),
        fake_redis(Commands::default()),
        None,
        Arc::new(DefaultHooks),
        Arc::new(NoTelemetry),
    )
    .await;
    for (target, shadow_body) in READS.iter().zip(&shadow_bodies) {
        let answer = get(&live, target, &headers).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        assert_eq!(&answer.body, shadow_body, "{target}: live and shadow answers differ");
    }
    remove_databases("shadow");
}
