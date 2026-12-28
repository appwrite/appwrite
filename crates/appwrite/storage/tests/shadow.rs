//! Shadow mode (`appwrite_core::shadow`): every Storage read served by a
//! shadow process writes nothing to the databases, the cache or Redis, and
//! attempts no write the guards have to refuse; every Storage write is
//! refused before it reaches a route. The same reads without shadow mode
//! answer the same and queue what PHP's `api` shutdown hooks queue for them:
//! the usage job, with the request's network metrics alone, and no event or
//! audit (no Storage read carries an `event`, `audits.*` or `usage.metric`
//! label).

mod support;

use std::sync::Arc;

use appwrite_core::shadow::Shadow;
use support::{
    ADA, Arguments, Commands, CountingCache, effects, fake_redis, get, key, messages, platform, pools, recording_redis,
    remove_databases, rows, seed, send, settle,
};

/// The reads, each with whether it needs a key (`buckets.read`).
const READS: [(&str, bool); 6] = [
    ("/v1/storage/buckets", true),
    ("/v1/storage/buckets/public", true),
    ("/v1/storage/buckets/public/files", false),
    ("/v1/storage/buckets/public/files/a", false),
    ("/v1/storage/buckets/secure/files", false),
    ("/v1/storage/buckets/secure/files/mine", false),
];

/// The PHP Storage writes (`Modules/Storage/Services/Http.php`).
const WRITES: [(&str, &str); 6] = [
    ("POST", "/v1/storage/buckets"),
    ("PUT", "/v1/storage/buckets/public"),
    ("DELETE", "/v1/storage/buckets/public"),
    ("POST", "/v1/storage/buckets/public/files"),
    ("PUT", "/v1/storage/buckets/public/files/a"),
    ("DELETE", "/v1/storage/buckets/public/files/a"),
];

#[utopia_async::test]
async fn shadow_storage_reads_write_nothing() {
    let pools = pools("shadow").await;
    let (platform_db, project_db) = seed(&pools).await;
    let before = rows(&platform_db, &project_db).await;
    let read = key(&["buckets.read"]);
    let caller = |with_key: bool| if with_key { ("x-appwrite-key", read.as_str()) } else { ADA };

    let commands = Commands::default();
    let cache = Arc::new(CountingCache::default());
    let shadow = Arc::new(Shadow::default());
    let shadowed = platform(&pools, cache.clone(), fake_redis(commands.clone()), Some(shadow.clone())).await;
    let mut shadow_bodies = Vec::new();
    for (target, with_key) in READS {
        let answer = get(&shadowed, target, &[caller(with_key)]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        shadow_bodies.push(answer.body);
    }
    for (method, target) in WRITES {
        let answer = send(&shadowed, method, target, &[ADA]).await;
        assert_eq!(answer.status, 405, "{method} {target}: {}", answer.body);
    }
    // Errors write nothing either.
    assert_eq!(get(&shadowed, "/v1/storage/buckets", &[]).await.status, 401);
    assert_eq!(get(&shadowed, "/v1/storage/buckets/closed/files", &[ADA]).await.status, 401);
    assert_eq!(get(&shadowed, "/v1/storage/buckets/secure/files/theirs", &[ADA]).await.status, 404);
    settle().await;
    assert_eq!(rows(&platform_db, &project_db).await, before, "a shadow read changed the databases");
    assert_eq!(cache.writes(), 0, "a shadow read wrote to the cache");
    assert_eq!(effects(&commands), Vec::<String>::new(), "a shadow read sent Redis commands");
    assert_eq!(shadow.blocked_total(), 0, "a shadow read attempted a write the guards had to refuse");

    // Live: the same answers, and the cache and the queues are written.
    let cache = Arc::new(CountingCache::default());
    let sent = Arguments::default();
    let live = platform(&pools, cache.clone(), recording_redis(Commands::default(), sent.clone()), None).await;
    for ((target, with_key), shadow_body) in READS.iter().zip(&shadow_bodies) {
        let answer = get(&live, target, &[caller(*with_key)]).await;
        assert_eq!(answer.status, 200, "{target}: {}", answer.body);
        assert_eq!(&answer.body, shadow_body, "{target}: live and shadow answers differ");
    }
    settle().await;
    assert!(cache.writes() > 0, "the live reads wrote nothing to the cache: the count would miss a shadow write");

    let queued: Vec<String> = sent
        .lock()
        .unwrap()
        .iter()
        .filter(|args| args.first().is_some_and(|command| command.eq_ignore_ascii_case("LPUSH")))
        .map(|args| args[1].clone())
        .collect();
    let usage = "utopia-queue.queue.v1-stats-usage";
    assert_eq!(queued, vec![usage; READS.len()], "the live reads queued more than their usage");
    for message in messages(&sent, "LPUSH", usage) {
        let metrics: Vec<&str> =
            message["payload"]["metrics"].as_array().unwrap().iter().map(|m| m["key"].as_str().unwrap()).collect();
        assert_eq!(metrics, ["network.requests", "network.inbound", "network.outbound"], "{message}");
    }
    remove_databases("shadow");
}
