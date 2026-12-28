//! The cache round trips `GET /v1/account` makes, over a memory cache that
//! answers each operation after a network round trip: how many, how many
//! one after another, and the time they leave the request (printed; run with
//! `--release --nocapture` to compare). The first request to name an origin looks its custom
//! domain rule up while it resolves the project, not after.

mod support;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use appwrite_core::platform::DefaultHooks;
use php_std::types::Value as CacheValue;
use support::{ADA, Commands, fake_redis, get, platform, platform_configured, pools, seed};
use utopia_cache::{Adapter, Memory};

#[derive(Default)]
struct Trips {
    inner: Memory,
    log: Mutex<Vec<String>>,
    in_flight: std::sync::atomic::AtomicUsize,
    rounds: std::sync::atomic::AtomicUsize,
}

const RTT: Duration = Duration::from_micros(400);

impl Trips {
    async fn trip(&self, what: String) {
        use std::sync::atomic::Ordering::SeqCst;
        self.log.lock().unwrap().push(what);
        if self.in_flight.fetch_add(1, SeqCst) == 0 {
            self.rounds.fetch_add(1, SeqCst);
        }
        let _ = utopia_async::spawn_blocking(|| std::thread::sleep(RTT)).await;
        self.in_flight.fetch_sub(1, SeqCst);
    }
}

impl Adapter for Trips {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        self.trip(format!("load {key} {hash}")).await;
        self.inner.load(key, ttl, hash).await
    }
    async fn save(&self, key: &str, data: &CacheValue, hash: &str, ttl: i64) -> utopia_cache::Result<bool> {
        self.trip(format!("save {key}")).await;
        self.inner.save(key, data, hash, ttl).await
    }
    async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.trip(format!("touch {key}")).await;
        self.inner.touch(key, hash).await
    }
    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        self.trip(format!("list {key}")).await;
        self.inner.list(key).await
    }
    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.trip(format!("purge {key}")).await;
        self.inner.purge(key, hash).await
    }
    async fn flush(&self) -> utopia_cache::Result<bool> {
        self.inner.flush().await
    }
    async fn ping(&self) -> utopia_cache::Result<bool> {
        self.inner.ping().await
    }
    async fn size(&self) -> utopia_cache::Result<i64> {
        self.inner.size().await
    }
    fn name(&self, key: Option<&str>) -> &str {
        self.inner.name(key)
    }
    fn supports_versioning(&self) -> bool {
        true
    }
    async fn version(&self, key: &str) -> utopia_cache::Result<String> {
        self.trip(format!("version {key}")).await;
        self.inner.version(key).await
    }
    async fn load_versioned(&self, key: &str) -> utopia_cache::Result<utopia_cache::Snapshot> {
        self.trip(format!("load_versioned {key}")).await;
        self.inner.load_versioned(key).await
    }
    async fn compare_and_swap(
        &self,
        key: &str,
        data: &CacheValue,
        hash: &str,
        version: &str,
    ) -> utopia_cache::Result<Option<String>> {
        self.trip(format!("cas {key}")).await;
        self.inner.compare_and_swap(key, data, hash, version).await
    }
}

#[utopia_async::test]
async fn a_session_read_waits_on_one_cache_round_trip() {
    let pools = pools("round_trips").await;
    seed(&pools, "{}").await;
    let cache = Arc::new(Trips::default());
    let platform = platform(&pools, cache.clone(), fake_redis(Commands::default()), None).await;
    for _ in 0..3 {
        assert_eq!(get(&platform, "/v1/account", &[ADA]).await.status, 200);
    }
    support::settle().await;
    cache.log.lock().unwrap().clear();
    cache.rounds.store(0, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(get(&platform, "/v1/account", &[ADA]).await.status, 200);
    let trips = cache.log.lock().unwrap().clone();
    for line in &trips {
        println!("TRIP {line}");
    }
    // The project's generation, the users definition and Ada's document together: the user's
    // are read ahead from the project kept in process while its generation is checked.
    assert_eq!(trips.len(), 3);
    assert_eq!(cache.rounds.load(std::sync::atomic::Ordering::SeqCst), 1);
    let mut times = Vec::new();
    for _ in 0..200 {
        let start = Instant::now();
        get(&platform, "/v1/account", &[ADA]).await;
        times.push(start.elapsed());
    }
    times.sort();
    println!("P50 {:?} P99 {:?}", times[100], times[197]);
}

/// The cache round trips one after another of a first `GET /v1/account` on a new process and
/// an empty cache, sent with `headers` after Ada's session.
async fn first_rounds(
    pools: &std::collections::HashMap<String, appwrite_core::database::Connections>,
    headers: &[(&str, &str)],
) -> (usize, u16) {
    let cache = Arc::new(Trips::default());
    let platform = platform_configured(
        pools,
        cache.clone(),
        fake_redis(Commands::default()),
        None,
        "self-hosted",
        Arc::new(DefaultHooks),
        |config| {
            config.rules_md5 = true;
            // The origin the test sends is the console's: allowed, and without a rule.
            config.console_url = "https://app.example.com".to_owned();
        },
    )
    .await
    .module(&appwrite_account::Account);
    let mut sent = vec![ADA];
    sent.extend_from_slice(headers);
    let status = get(&platform, "/v1/account", &sent).await.status;
    (cache.rounds.load(std::sync::atomic::Ordering::SeqCst), status)
}

#[utopia_async::test]
async fn a_first_request_from_an_origin_looks_its_rule_up_with_the_project() {
    let pools = pools("round_trips_rule").await;
    seed(&pools, "{}").await;
    // What the process keeps across platforms (definitions, identities) is kept first.
    first_rounds(&pools, &[("origin", "https://app.example.com")]).await;
    let (alone, alone_status) = first_rounds(&pools, &[]).await;
    let (with_rule, rule_status) = first_rounds(&pools, &[("origin", "https://app.example.com")]).await;
    println!("ROUNDS without an origin {alone} ({alone_status}), with one {with_rule} ({rule_status})");
    assert_eq!(alone_status, 200);
    assert_eq!(rule_status, alone_status);
    // The rule's lookup (its definition and slot, the lease, the fill) runs while the project's
    // does: none of its round trips comes after the project's.
    assert!(with_rule <= alone, "{with_rule} rounds with an origin, {alone} without");
}
