//! The Redis stores against a real Redis server: the PHP E2E tests
//! (`packages/abuse/tests/E2E/{,SlidingWindow/,TokenBucket/,Challenge/Nonce/}Base.php`
//! over `RedisTest` and `RedisPoolTest`) and the Redis-relevant cases of `TimeLimitTest.php`
//! and `TokenBucketTest.php`, ported, plus concurrent hits on one key.
//!
//! Needs a Redis server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 6379:6379 redis:7-alpine
//! REDIS_URL=redis://127.0.0.1:6379 cargo test -p utopia-abuse --test redis -- --ignored
//! ```
//!
//! Every test counts under keys that hold its name and the process id, removed before it starts.
//! The logs test reads every `abuse__*` key, so it alone runs in database 9.

use std::future::Future;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use redis::AsyncCommands;
use redis::aio::{ConnectionManagerConfig, MultiplexedConnection};
use utopia_abuse::challenge::{Nonce, nonce, params};
use utopia_abuse::time_limit::Counter;
use utopia_abuse::{Adapter, Connection, Error, SlidingWindow, Stack, TimeLimit, TokenBucket, Verdict};
use utopia_abuse::{sliding_window, time_limit, token_bucket};

/// A window start for the tests that set the clock: a multiple of 3600, so also of 60 and 600.
const T: i64 = 1_699_999_200;

fn url() -> String {
    std::env::var("REDIS_URL").expect("REDIS_URL")
}

async fn connect() -> MultiplexedConnection {
    redis::Client::open(url()).unwrap().get_multiplexed_async_connection().await.unwrap()
}

/// A connection and a key prefix no earlier run left keys under.
async fn fresh(name: &str) -> (MultiplexedConnection, String) {
    let mut redis = connect().await;
    let prefix = format!("abuse-rs-{name}-{}", std::process::id());
    let keys = keys(&mut redis, &prefix).await;
    if !keys.is_empty() {
        let _: () = redis.del(keys).await.unwrap();
    }
    (redis, prefix)
}

/// Every key holding `prefix`, sorted.
async fn keys(redis: &mut MultiplexedConnection, prefix: &str) -> Vec<String> {
    let mut keys: Vec<String> = redis.keys(format!("*{prefix}*")).await.unwrap();
    keys.sort();
    keys
}

async fn get(redis: &mut MultiplexedConnection, key: &str) -> Option<String> {
    redis.get(key).await.unwrap()
}

async fn ttl(redis: &mut MultiplexedConnection, key: &str) -> i64 {
    redis.ttl(key).await.unwrap()
}

/// A pool of `size` connections to `REDIS_URL`, as the PHP `RedisPoolTest`s build theirs.
fn stack(size: usize) -> Stack {
    let client = redis::Client::open(url()).unwrap();
    Stack::new(size, move || {
        let client = client.clone();
        async move { Ok(Connection::Redis(client.get_connection_manager().await?)) }
    })
}

/// The time limit's Redis key: `abuse__<key>__<window start>`.
fn window_key(key: &str, window: i64) -> String {
    format!("abuse__{key}__{window}")
}

/// The sliding window's Redis key: `abuse__{<key>}__<window start>`.
fn bucket_key(key: &str, window: i64) -> String {
    format!("abuse__{{{key}}}__{window}")
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

/// Waits for the clock to tick into a new second and returns it.
async fn fresh_second() -> i64 {
    let start = now();
    loop {
        let second = now();
        if second != start {
            return second;
        }
        utopia_async::sleep(Duration::from_millis(1)).await;
    }
}

async fn wait_until(timestamp: i64) {
    while now() < timestamp {
        utopia_async::sleep(Duration::from_millis(10)).await;
    }
}

/// Runs `n` copies of `task` at once, each on its own task, and returns their results.
async fn concurrently<T, Fut>(n: usize, task: impl Fn() -> Fut) -> Vec<T>
where
    T: Send + 'static,
    Fut: Future<Output = T> + Send + 'static,
{
    let handles: Vec<_> = (0..n).map(|_| utopia_async::spawn(task())).collect();
    let mut results = Vec::with_capacity(n);
    for handle in handles {
        results.push(handle.await.unwrap());
    }
    results
}

fn admitted(verdicts: &[Verdict]) -> usize {
    verdicts.iter().filter(|v| !v.limited).count()
}

// ---- TimeLimit (E2E/Base.php, TimeLimitTest.php) ------------------------------------

/// The time limit cases every store runs, as `E2E/Base.php` runs them over `Redis` and
/// `RedisPool`, at a set clock.
async fn time_limit_cases<S: time_limit::Store + Clone>(prefix: &str, store: S) {
    // testStaticKey, testDynamicKey, testDynamicKeyWith2Params, testDynamicKeyFastRequests.
    let limit = TimeLimit::new(format!("{prefix}-static"), 2, 3600, store.clone()).unwrap();
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(limit.check_at(T).await.unwrap().limited);

    let limit = TimeLimit::new(format!("{prefix}-two-params-") + "{{ip}}-{{email}}", 2, 3600, store.clone())
        .unwrap()
        .with_params([("{{ip}}", "0.0.0.10"), ("{{email}}", "test@test.com")]);
    assert_eq!(limit.key(), format!("{prefix}-two-params-0.0.0.10-test@test.com"));
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(limit.check_at(T).await.unwrap().limited);

    let limit = TimeLimit::new(format!("{prefix}-fast-") + "{{ip}}", 10, 3600, store.clone())
        .unwrap()
        .with_param("{{ip}}", "0.0.0.10");
    for _ in 0..10 {
        assert!(!limit.check_at(T).await.unwrap().limited);
    }
    assert!(limit.check_at(T).await.unwrap().limited);

    // testRemaining, testResetTime.
    let limit = TimeLimit::new(format!("{prefix}-remaining"), 3, 3600, store.clone()).unwrap();
    for remaining in [2, 1, 0] {
        assert_eq!(
            limit.check_at(T + 17).await.unwrap(),
            Verdict { limited: false, limit: 3, remaining, reset: T + 3600 }
        );
    }
    assert_eq!(
        limit.check_at(T + 17).await.unwrap(),
        Verdict { limited: true, limit: 3, remaining: 0, reset: T + 3600 }
    );
    assert_eq!(limit.peek_at(T + 17).await.unwrap().reset, T + 3600);

    // testPeekDoesNotConsume.
    let limit = TimeLimit::new(format!("{prefix}-peek"), 2, 3600, store.clone()).unwrap();
    for _ in 0..3 {
        assert_eq!(
            limit.peek_at(T).await.unwrap(),
            Verdict { limited: false, limit: 2, remaining: 1, reset: T + 3600 }
        );
    }
    assert_eq!(limit.check_at(T).await.unwrap().remaining, 1);
    assert_eq!(limit.peek_at(T).await.unwrap(), Verdict { limited: false, limit: 2, remaining: 0, reset: T + 3600 });
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert_eq!(limit.peek_at(T).await.unwrap(), Verdict { limited: true, limit: 2, remaining: 0, reset: T + 3600 });
    assert!(limit.check_at(T).await.unwrap().limited);

    // testWithParamsKeepsOriginalKey, testWithParamsClonesCountIndependently.
    let base = TimeLimit::new(format!("{prefix}-reuse-") + "{ip}", 2, 3600, store.clone()).unwrap();
    let first = base.with_param("{ip}", "10.0.0.1");
    assert!(!first.check_at(T).await.unwrap().limited);
    assert!(!first.check_at(T).await.unwrap().limited);
    let second = first.with_param("{ip}", "10.0.0.2");
    assert_eq!(base.key(), format!("{prefix}-reuse-") + "{ip}");
    assert_eq!(first.key(), format!("{prefix}-reuse-10.0.0.1"));
    assert_eq!(second.key(), format!("{prefix}-reuse-10.0.0.2"));
    assert!(!second.check_at(T).await.unwrap().limited);
    assert!(!second.check_at(T).await.unwrap().limited);
    assert!(second.check_at(T).await.unwrap().limited);
    assert!(first.check_at(T).await.unwrap().limited);

    // testReset, testResetRestoresQuota.
    let limit = TimeLimit::new(format!("{prefix}-reset"), 5, 600, store.clone()).unwrap();
    for _ in 0..5 {
        assert!(!limit.check_at(T).await.unwrap().limited);
    }
    assert!(limit.check_at(T).await.unwrap().limited);
    limit.reset_at(T).await.unwrap();
    for _ in 0..5 {
        assert!(!limit.check_at(T).await.unwrap().limited);
    }
    assert!(limit.check_at(T).await.unwrap().limited);
    let limit = TimeLimit::new(format!("{prefix}-reset-loop"), 2, 600, store.clone()).unwrap();
    for _ in 0..15 {
        assert!(!limit.check_at(T).await.unwrap().limited);
        limit.reset_at(T).await.unwrap();
    }

    // testReleaseGivesBackOneHit, testReleaseGivesBackOneHitWithoutGoingNegative.
    let limit = TimeLimit::new(format!("{prefix}-release"), 2, 600, store.clone()).unwrap();
    limit.release_at(T).await.unwrap();
    assert_eq!(limit.peek_at(T).await.unwrap().remaining, 1, "releasing an empty window does not go below zero");
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(limit.check_at(T).await.unwrap().limited);
    limit.release_at(T).await.unwrap();
    assert!(!limit.check_at(T).await.unwrap().limited, "a released hit can be taken again");
    assert!(limit.check_at(T).await.unwrap().limited);

    // testInstanceFollowsTheClockAcrossWindows: the next window counts from zero.
    let limit = TimeLimit::new(format!("{prefix}-windows"), 1, 60, store.clone()).unwrap();
    let first = limit.check_at(T).await.unwrap();
    assert!(!first.limited);
    assert!(limit.check_at(T + 59).await.unwrap().limited);
    let second = limit.check_at(T + 60).await.unwrap();
    assert!(!second.limited);
    assert_eq!(second.reset, first.reset + 60);
    assert!(limit.check_at(T + 60).await.unwrap().limited);
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn time_limit_redis_counts_like_php() {
    let (redis, prefix) = fresh("tl-cases").await;
    time_limit_cases(&prefix, time_limit::Redis::new(redis)).await;
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn time_limit_redis_pool_counts_like_php() {
    let (_, prefix) = fresh("tl-pool-cases").await;
    time_limit_cases(&prefix, time_limit::RedisPool::new(stack(2))).await;
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn time_limit_keys_are_the_ones_php_writes() {
    let (mut redis, prefix) = fresh("tl-keys").await;
    let limit = TimeLimit::new("ip:{ip}:".to_owned() + &prefix, 5, 60, time_limit::Redis::new(redis.clone()))
        .unwrap()
        .with_param("{ip}", "203.0.113.7");
    let key = window_key(&format!("ip:203.0.113.7:{prefix}"), T);

    limit.check_at(T + 17).await.unwrap();
    limit.check_at(T + 42).await.unwrap();
    assert_eq!(keys(&mut redis, &prefix).await, std::slice::from_ref(&key));
    assert_eq!(get(&mut redis, &key).await.as_deref(), Some("2"));
    assert!((1..=60).contains(&ttl(&mut redis, &key).await), "the counter expires with the window");

    // A count PHP wrote is read the same way.
    let _: () = redis.set(&key, "4").await.unwrap();
    assert_eq!(limit.peek_at(T).await.unwrap().remaining, 0);
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(limit.check_at(T).await.unwrap().limited);
    assert_eq!(get(&mut redis, &key).await.as_deref(), Some("5"), "a limited hit is not counted");

    // reset sets the count to zero and keeps a TTL; release never goes below zero.
    limit.reset_at(T).await.unwrap();
    assert_eq!(get(&mut redis, &key).await.as_deref(), Some("0"));
    assert!((1..=60).contains(&ttl(&mut redis, &key).await));
    limit.release_at(T).await.unwrap();
    assert_eq!(get(&mut redis, &key).await.as_deref(), Some("0"));

    // The next window is another key.
    limit.check_at(T + 60).await.unwrap();
    assert_eq!(keys(&mut redis, &prefix).await, [key, window_key(&format!("ip:203.0.113.7:{prefix}"), T + 60)]);
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn time_limit_zero_limit_stores_nothing() {
    let (mut redis, prefix) = fresh("tl-zero").await;
    let limit = TimeLimit::new(prefix.clone(), 0, 60, time_limit::Redis::new(redis.clone())).unwrap();
    for _ in 0..5 {
        assert_eq!(
            limit.check_at(T + 17).await.unwrap(),
            Verdict { limited: false, limit: 0, remaining: 0, reset: T + 60 }
        );
    }
    assert!(!limit.peek_at(T).await.unwrap().limited);
    limit.release_at(T).await.unwrap();
    assert!(keys(&mut redis, &prefix).await.is_empty());
}

/// testNewWindowAllowsSameInstance, on the clock.
#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn time_limit_new_window_allows_the_same_instance() {
    let (redis, prefix) = fresh("tl-clock").await;
    let limit = TimeLimit::new(prefix, 1, 1, time_limit::Redis::new(redis)).unwrap();
    let now = fresh_second().await;
    assert!(!limit.check().await.unwrap().limited);
    assert!(limit.check().await.unwrap().limited);
    wait_until(now + 1).await;
    assert!(!limit.check().await.unwrap().limited);
}

#[utopia_async::test(threads = 4)]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn time_limit_concurrent_hits_admit_exactly_the_limit() {
    let (mut redis, prefix) = fresh("tl-race").await;
    let limit = TimeLimit::new(prefix.clone(), 10, 3600, time_limit::Redis::new(redis.clone())).unwrap();
    let verdicts = concurrently(64, || {
        let limit = limit.clone();
        async move { limit.check_at(T).await.unwrap() }
    })
    .await;
    assert_eq!(admitted(&verdicts), 10);
    assert_eq!(get(&mut redis, &window_key(&prefix, T)).await.as_deref(), Some("10"));

    let key = format!("{prefix}-pool");
    let limit = TimeLimit::new(key.clone(), 10, 3600, time_limit::RedisPool::new(stack(8))).unwrap();
    let verdicts = concurrently(64, || {
        let limit = limit.clone();
        async move { limit.check_at(T).await.unwrap() }
    })
    .await;
    assert_eq!(admitted(&verdicts), 10);
    assert_eq!(get(&mut redis, &window_key(&key, T)).await.as_deref(), Some("10"));
}

// ---- SlidingWindow (E2E/SlidingWindow/Base.php) -------------------------------------

async fn sliding_window_cases<S: sliding_window::Store + Clone>(prefix: &str, store: S) {
    // testStaticKey, testDynamicKey, testDynamicKeyWith2Params, testFastRequests.
    let limit = SlidingWindow::new(format!("{prefix}-static"), 2, 60, store.clone()).unwrap();
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(limit.check_at(T).await.unwrap().limited);

    let limit = SlidingWindow::new(format!("{prefix}-two-params-") + "{{ip}}-{{email}}", 2, 60, store.clone())
        .unwrap()
        .with_params([("{{ip}}", "0.0.0.10"), ("{{email}}", "test@test.com")]);
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(!limit.check_at(T).await.unwrap().limited);
    assert!(limit.check_at(T).await.unwrap().limited);

    let limit = SlidingWindow::new(format!("{prefix}-fast"), 10, 60, store.clone()).unwrap();
    for _ in 0..10 {
        assert!(!limit.check_at(T).await.unwrap().limited);
    }
    assert!(limit.check_at(T).await.unwrap().limited);

    // testRemaining, testResetTime.
    let limit = SlidingWindow::new(format!("{prefix}-remaining"), 3, 3600, store.clone()).unwrap();
    limit.reset_at(T).await.unwrap();
    assert_eq!(limit.peek_at(T).await.unwrap().remaining, 2);
    assert_eq!(limit.peek_at(T).await.unwrap().remaining, 2);
    for remaining in [2, 1, 0] {
        assert_eq!(
            limit.check_at(T + 17).await.unwrap(),
            Verdict { limited: false, limit: 3, remaining, reset: T + 3600 }
        );
    }
    assert_eq!(
        limit.check_at(T + 17).await.unwrap(),
        Verdict { limited: true, limit: 3, remaining: 0, reset: T + 3600 }
    );

    // testParamReuse.
    let base = SlidingWindow::new(format!("{prefix}-reuse-") + "{ip}", 1, 3600, store.clone()).unwrap();
    let a = base.with_param("{ip}", "a");
    let b = a.with_param("{ip}", "b");
    assert_eq!(a.key(), format!("{prefix}-reuse-a"));
    assert_eq!(b.key(), format!("{prefix}-reuse-b"));
    assert!(!a.check_at(T).await.unwrap().limited);
    assert!(a.check_at(T).await.unwrap().limited);
    assert!(!b.check_at(T).await.unwrap().limited);
    assert!(b.check_at(T).await.unwrap().limited);

    // testReset.
    let limit = SlidingWindow::new(format!("{prefix}-reset"), 5, 600, store.clone()).unwrap();
    for _ in 0..5 {
        assert!(!limit.check_at(T).await.unwrap().limited);
    }
    assert!(limit.check_at(T).await.unwrap().limited);
    limit.reset_at(T).await.unwrap();
    for _ in 0..5 {
        assert!(!limit.check_at(T).await.unwrap().limited);
    }
    assert!(limit.check_at(T).await.unwrap().limited);

    // The previous window weighs in by the part of it the sliding window still covers.
    let limit = SlidingWindow::new(format!("{prefix}-slide"), 4, 60, store.clone()).unwrap();
    for _ in 0..4 {
        assert!(!limit.check_at(T).await.unwrap().limited);
    }
    assert!(limit.check_at(T + 60).await.unwrap().limited, "all of the previous window counts at its end");
    assert_eq!(limit.peek_at(T + 90).await.unwrap().remaining, 1, "half of it counts halfway");
    assert_eq!(
        limit.check_at(T + 90).await.unwrap(),
        Verdict { limited: false, limit: 4, remaining: 1, reset: T + 120 }
    );
    assert_eq!(
        limit.check_at(T + 90).await.unwrap(),
        Verdict { limited: false, limit: 4, remaining: 0, reset: T + 120 }
    );
    assert!(limit.check_at(T + 90).await.unwrap().limited);
    assert!(!limit.check_at(T + 180).await.unwrap().limited, "two windows on, nothing counts");
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn sliding_window_redis_counts_like_php() {
    let (redis, prefix) = fresh("sw-cases").await;
    sliding_window_cases(&prefix, sliding_window::Redis::new(redis, 7200)).await;
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn sliding_window_redis_pool_counts_like_php() {
    let (_, prefix) = fresh("sw-pool-cases").await;
    sliding_window_cases(&prefix, sliding_window::RedisPool::new(stack(2), 7200)).await;
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn sliding_window_keys_are_the_ones_php_writes() {
    let (mut redis, prefix) = fresh("sw-keys").await;
    let limit = SlidingWindow::new(prefix.clone(), 5, 60, sliding_window::Redis::new(redis.clone(), 120)).unwrap();
    limit.check_at(T + 5).await.unwrap();
    limit.check_at(T + 65).await.unwrap();
    let (previous, current) = (bucket_key(&prefix, T), bucket_key(&prefix, T + 60));
    assert_eq!(keys(&mut redis, &prefix).await, [previous.clone(), current.clone()]);
    assert_eq!(get(&mut redis, &previous).await.as_deref(), Some("1"));
    assert_eq!(get(&mut redis, &current).await.as_deref(), Some("1"));
    assert!((1..=120).contains(&ttl(&mut redis, &current).await), "a bucket lives the store's ttl");

    // reset deletes the current bucket and the one before.
    limit.reset_at(T + 65).await.unwrap();
    assert!(keys(&mut redis, &prefix).await.is_empty());
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn sliding_window_guards_and_unlimited() {
    let (mut redis, prefix) = fresh("sw-guard").await;

    // testTtlGuard.
    let guard = SlidingWindow::new(prefix.clone(), 1, 10, sliding_window::Redis::new(redis.clone(), 5));
    assert!(matches!(guard, Err(Error::InvalidArgument(_))));
    let guard = SlidingWindow::new(prefix.clone(), 1, 10, sliding_window::RedisPool::new(stack(1), 19));
    assert!(matches!(guard, Err(Error::InvalidArgument(_))));

    // testUnlimited.
    let limit = SlidingWindow::new(prefix.clone(), 0, 1, sliding_window::Redis::new(redis.clone(), 2)).unwrap();
    for _ in 0..20 {
        assert!(!limit.check().await.unwrap().limited);
    }
    assert!(keys(&mut redis, &prefix).await.is_empty());
}

/// testWindowExpiry, on the clock.
#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn sliding_window_expiry_allows_the_same_instance() {
    let (redis, prefix) = fresh("sw-clock").await;
    let limit = SlidingWindow::new(prefix, 1, 1, sliding_window::Redis::new(redis, 2)).unwrap();
    let now = fresh_second().await;
    let first = limit.check().await.unwrap();
    assert!(!first.limited);
    assert_eq!(first.reset, now + 1);
    assert!(limit.check().await.unwrap().limited);
    wait_until(now + 2).await;
    let second = limit.check().await.unwrap();
    assert!(!second.limited);
    assert!(second.reset > first.reset);
}

#[utopia_async::test(threads = 4)]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn sliding_window_concurrent_hits_admit_exactly_the_limit() {
    let (mut redis, prefix) = fresh("sw-race").await;
    let limit = SlidingWindow::new(prefix.clone(), 10, 3600, sliding_window::Redis::new(redis.clone(), 7200)).unwrap();
    let verdicts = concurrently(64, || {
        let limit = limit.clone();
        async move { limit.check_at(T).await.unwrap() }
    })
    .await;
    assert_eq!(admitted(&verdicts), 10);
    assert_eq!(get(&mut redis, &bucket_key(&prefix, T)).await.as_deref(), Some("10"));

    let key = format!("{prefix}-pool");
    let limit = SlidingWindow::new(key.clone(), 10, 3600, sliding_window::RedisPool::new(stack(8), 7200)).unwrap();
    let verdicts = concurrently(64, || {
        let limit = limit.clone();
        async move { limit.check_at(T).await.unwrap() }
    })
    .await;
    assert_eq!(admitted(&verdicts), 10);
    assert_eq!(get(&mut redis, &bucket_key(&key, T)).await.as_deref(), Some("10"));
}

// ---- TokenBucket (E2E/TokenBucket/Base.php, TokenBucketTest.php) --------------------

const TF: f64 = T as f64;

async fn token_bucket_cases<S: token_bucket::Store + Clone>(prefix: &str, store: S) {
    // testStaticKey, testDynamicKey, testDynamicKeyWith2Params, testBurst.
    let limit = TokenBucket::new(format!("{prefix}-static"), 2, 0.001, store.clone()).unwrap();
    assert!(!limit.check_at(TF).await.unwrap().limited);
    assert!(!limit.check_at(TF).await.unwrap().limited);
    assert!(limit.check_at(TF).await.unwrap().limited);

    let limit = TokenBucket::new(format!("{prefix}-two-params-") + "{{ip}}-{{email}}", 2, 0.001, store.clone())
        .unwrap()
        .with_params([("{{ip}}", "0.0.0.10"), ("{{email}}", "test@test.com")]);
    assert!(!limit.check_at(TF).await.unwrap().limited);
    assert!(!limit.check_at(TF).await.unwrap().limited);
    assert!(limit.check_at(TF).await.unwrap().limited);

    let limit = TokenBucket::new(format!("{prefix}-burst"), 10, 0.001, store.clone()).unwrap();
    for _ in 0..10 {
        assert!(!limit.check_at(TF).await.unwrap().limited);
    }
    assert!(limit.check_at(TF).await.unwrap().limited);

    // testRemaining.
    let limit = TokenBucket::new(format!("{prefix}-remaining"), 3, 0.001, store.clone()).unwrap();
    limit.reset_at(TF).await.unwrap();
    assert_eq!(limit.peek_at(TF).await.unwrap().remaining, 2);
    assert_eq!(limit.peek_at(TF).await.unwrap().remaining, 2);
    assert_eq!(limit.check_at(TF).await.unwrap().remaining, 2);
    assert_eq!(limit.check_at(TF).await.unwrap().remaining, 1);
    assert_eq!(limit.check_at(TF).await.unwrap().remaining, 0);
    let verdict = limit.check_at(TF).await.unwrap();
    assert_eq!((verdict.limited, verdict.limit, verdict.remaining), (true, 3, 0));

    // testRefill and testResetTime at a set clock: a token a second, full again when the
    // missing tokens have dripped back.
    let limit = TokenBucket::new(format!("{prefix}-refill"), 2, 1.0, store.clone()).unwrap();
    assert_eq!(limit.check_at(TF).await.unwrap(), Verdict { limited: false, limit: 2, remaining: 1, reset: T + 1 });
    assert_eq!(limit.check_at(TF).await.unwrap(), Verdict { limited: false, limit: 2, remaining: 0, reset: T + 2 });
    assert!(limit.check_at(TF).await.unwrap().limited);
    assert!(limit.check_at(TF + 0.5).await.unwrap().limited, "half a token is not enough");
    assert!(!limit.check_at(TF + 1.0).await.unwrap().limited, "the half tokens add up to one");
    assert!(limit.check_at(TF + 1.0).await.unwrap().limited);
    assert_eq!(limit.peek_at(TF + 100.0).await.unwrap().remaining, 1, "never past the capacity");

    // testParamReuse.
    let base = TokenBucket::new(format!("{prefix}-reuse-") + "{ip}", 1, 0.001, store.clone()).unwrap();
    let a = base.with_param("{ip}", "a");
    let b = a.with_param("{ip}", "b");
    assert_ne!(a.key(), b.key());
    assert!(!a.check_at(TF).await.unwrap().limited);
    assert!(a.check_at(TF).await.unwrap().limited);
    assert!(!b.check_at(TF).await.unwrap().limited);
    assert!(b.check_at(TF).await.unwrap().limited);

    // testReset.
    let limit = TokenBucket::new(format!("{prefix}-reset"), 5, 0.001, store.clone()).unwrap();
    for _ in 0..5 {
        assert!(!limit.check_at(TF).await.unwrap().limited);
    }
    assert!(limit.check_at(TF).await.unwrap().limited);
    limit.reset_at(TF).await.unwrap();
    for _ in 0..5 {
        assert!(!limit.check_at(TF).await.unwrap().limited);
    }
    assert!(limit.check_at(TF).await.unwrap().limited);
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn token_bucket_redis_counts_like_php() {
    let (redis, prefix) = fresh("tb-cases").await;
    token_bucket_cases(&prefix, token_bucket::Redis::new(redis)).await;
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn token_bucket_redis_pool_counts_like_php() {
    let (_, prefix) = fresh("tb-pool-cases").await;
    token_bucket_cases(&prefix, token_bucket::RedisPool::new(stack(2))).await;
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn token_bucket_keys_are_the_ones_php_writes() {
    let (mut redis, prefix) = fresh("tb-keys").await;
    let key = format!("abuse__{prefix}");
    let limit = TokenBucket::new(prefix.clone(), 3, 0.5, token_bucket::Redis::new(redis.clone())).unwrap();
    limit.check_at(TF).await.unwrap();
    assert_eq!(keys(&mut redis, &prefix).await, std::slice::from_ref(&key));
    let hash: Vec<(String, String)> = redis.hgetall(&key).await.unwrap();
    let mut hash = hash;
    hash.sort();
    assert_eq!(hash, [("last_refill".to_owned(), T.to_string()), ("tokens".to_owned(), "2".to_owned())]);
    assert!((1..=7).contains(&ttl(&mut redis, &key).await), "ceil(tokens / refill rate) + 1");

    // TokenBucketTest: a fractional balance PHP left behind.
    let _: () = redis.hset_multiple(&key, &[("tokens", "1.5"), ("last_refill", "1000")]).await.unwrap();
    let limit = TokenBucket::new(prefix.clone(), 2, 0.1, token_bucket::Redis::new(redis.clone())).unwrap();
    assert_eq!(limit.peek_at(1000.0).await.unwrap(), Verdict { limited: false, limit: 2, remaining: 0, reset: 1005 });
    assert_eq!(limit.check_at(1000.0).await.unwrap(), Verdict { limited: false, limit: 2, remaining: 0, reset: 1015 });
    assert_eq!(limit.check_at(1000.0).await.unwrap(), Verdict { limited: true, limit: 2, remaining: 0, reset: 1015 });
    assert_eq!(redis.hget::<_, _, String>(&key, "tokens").await.unwrap(), "0.5");

    // reset deletes the bucket.
    limit.reset_at(1000.0).await.unwrap();
    assert!(keys(&mut redis, &prefix).await.is_empty());
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn token_bucket_guards_and_unlimited() {
    let (mut redis, prefix) = fresh("tb-guard").await;

    // testRefillRateGuard.
    let guard = TokenBucket::new(prefix.clone(), 1, 0.0, token_bucket::Redis::new(redis.clone()));
    assert!(matches!(guard, Err(Error::InvalidArgument(_))));

    // testUnlimited.
    let limit = TokenBucket::new(prefix.clone(), 0, 1.0, token_bucket::Redis::new(redis.clone())).unwrap();
    for _ in 0..20 {
        assert!(!limit.check().await.unwrap().limited);
    }
    assert!(keys(&mut redis, &prefix).await.is_empty());
}

/// testRefill and testResetTime, on the clock.
#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn token_bucket_refills_the_same_instance() {
    let (redis, prefix) = fresh("tb-clock").await;
    let limit = TokenBucket::new(prefix.clone(), 1, 1.0, token_bucket::Redis::new(redis.clone())).unwrap();
    let start = fresh_second().await;
    let first = limit.check().await.unwrap();
    assert!(!first.limited);
    assert!(limit.check().await.unwrap().limited);
    wait_until(start + 2).await;
    let second = limit.check().await.unwrap();
    assert!(!second.limited);
    assert!(second.reset > first.reset);

    let limit = TokenBucket::new(format!("{prefix}-reset-time"), 2, 1.0, token_bucket::Redis::new(redis)).unwrap();
    let before = now();
    let verdict = limit.check().await.unwrap();
    let after = now();
    assert!(verdict.reset >= before);
    assert!(verdict.reset <= after + 3);
}

#[utopia_async::test(threads = 4)]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn token_bucket_concurrent_hits_admit_exactly_the_capacity() {
    let (mut redis, prefix) = fresh("tb-race").await;
    let limit = TokenBucket::new(prefix.clone(), 10, 0.001, token_bucket::Redis::new(redis.clone())).unwrap();
    let verdicts = concurrently(64, || {
        let limit = limit.clone();
        async move { limit.check_at(TF).await.unwrap() }
    })
    .await;
    assert_eq!(admitted(&verdicts), 10);
    let tokens: String = redis.hget(format!("abuse__{prefix}"), "tokens").await.unwrap();
    assert_eq!(tokens, "0");

    let key = format!("{prefix}-pool");
    let limit = TokenBucket::new(key, 10, 0.001, token_bucket::RedisPool::new(stack(8))).unwrap();
    let verdicts = concurrently(64, || {
        let limit = limit.clone();
        async move { limit.check_at(TF).await.unwrap() }
    })
    .await;
    assert_eq!(admitted(&verdicts), 10);
}

// ---- Challenge nonces (E2E/Challenge/Nonce/Base.php) --------------------------------

async fn nonce_cases<S: nonce::Store>(prefix: &str, store: impl Fn() -> S) {
    // testFirstClaimSucceedsAndLaterClaimsFail.
    let nonces = Nonce::new(&format!("{prefix}-once"), store(), &params::<&str, &str>([]));
    assert!(nonces.consume(b"0f1e2d3c", 60).await.unwrap());
    assert!(!nonces.consume(b"0f1e2d3c", 60).await.unwrap());

    // testParamsSeparateKeySpaces.
    let nonces = Nonce::new(&(format!("{prefix}-params:") + "{project}"), store(), &params::<&str, &str>([]));
    assert!(nonces.with_param("{project}", "p1").consume(b"abc", 60).await.unwrap());
    assert!(nonces.with_param("{project}", "p2").consume(b"abc", 60).await.unwrap());
    assert!(!nonces.with_param("{project}", "p1").consume(b"abc", 60).await.unwrap());

    // testClaimExpires.
    let nonces = Nonce::new(&format!("{prefix}-expires"), store(), &params::<&str, &str>([]));
    assert!(nonces.consume(b"abc", 1).await.unwrap());
    assert!(!nonces.consume(b"abc", 1).await.unwrap());
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while !nonces.consume(b"abc", 1).await.unwrap() {
        assert!(std::time::Instant::now() < deadline, "the claim did not expire within 5 seconds");
        utopia_async::sleep(Duration::from_millis(50)).await;
    }

    // testEmptyNonceNeverClaims.
    assert!(
        !Nonce::new(&format!("{prefix}-empty"), store(), &params::<&str, &str>([])).consume(b"", 60).await.unwrap()
    );
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn nonce_redis_claims_once() {
    let (mut redis, prefix) = fresh("nonce").await;
    let conn = redis.clone();
    nonce_cases(&prefix, || nonce::Redis::new(conn.clone())).await;

    // The key is the pattern, `:` and the nonce, claimed for the ttl.
    let nonces =
        Nonce::new(&(format!("{prefix}-key:") + "{project}"), nonce::Redis::new(conn), &params([("{project}", "p1")]));
    assert!(nonces.consume(b"xyz", 60).await.unwrap());
    let key = format!("{prefix}-key:p1:xyz");
    assert_eq!(get(&mut redis, &key).await.as_deref(), Some("1"));
    assert!((1..=60).contains(&ttl(&mut redis, &key).await));
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn nonce_redis_pool_claims_once() {
    let (_, prefix) = fresh("nonce-pool").await;
    nonce_cases(&prefix, || nonce::RedisPool::new(stack(1))).await;
}

/// RedisPoolTest::testUnreachableRedisThrows.
#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn nonce_redis_pool_unreachable_redis_fails() {
    // Nothing listens on port 1, so the pool cannot make a connection.
    let client = redis::Client::open("redis://127.0.0.1:1").unwrap();
    let pool = Stack::new(1, move || {
        let client = client.clone();
        async move {
            let config = ConnectionManagerConfig::new()
                .set_number_of_retries(0)
                .set_connection_timeout(Some(Duration::from_millis(500)));
            Ok(Connection::Redis(client.get_connection_manager_with_config(config).await?))
        }
    });
    let nonces = Nonce::new("nonce", nonce::RedisPool::new(pool), &params::<&str, &str>([]));
    let error = nonces.consume(b"abc", 60).await.unwrap_err();
    assert_eq!(error.php_class(), "RedisException");
}

#[utopia_async::test(threads = 4)]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn nonce_concurrent_claims_admit_exactly_one() {
    let (redis, prefix) = fresh("nonce-race").await;
    let nonces = Nonce::new(&prefix, nonce::Redis::new(redis), &params::<&str, &str>([]));
    let claims = concurrently(64, || {
        let nonces = nonces.clone();
        async move { nonces.consume(b"abc", 60).await.unwrap() }
    })
    .await;
    assert_eq!(claims.iter().filter(|c| **c).count(), 1);

    let nonces = Nonce::new(&format!("{prefix}-pool"), nonce::RedisPool::new(stack(8)), &params::<&str, &str>([]));
    let claims = concurrently(64, || {
        let nonces = nonces.clone();
        async move { nonces.consume(b"abc", 60).await.unwrap() }
    })
    .await;
    assert_eq!(claims.iter().filter(|c| **c).count(), 1);
}

// ---- Logs (E2E/RedisPoolTest.php) ---------------------------------------------------

/// The prefixes of the keys the logs test writes.
const LOG_KEYS: [&str; 2] = ["abuse__redis-pool-logs-", "abuse__tb-logs"];

/// Deletes the keys the logs test wrote, and only those.
async fn clear(redis: &mut MultiplexedConnection) {
    for prefix in LOG_KEYS {
        let keys: Vec<String> = redis.keys(format!("{prefix}*")).await.unwrap();
        if !keys.is_empty() {
            let _: () = redis.del(keys).await.unwrap();
        }
    }
}

/// Logs list every `abuse__*` key, so the test needs a database holding no other: it stops
/// rather than delete keys it did not write.
async fn assert_no_foreign_keys(redis: &mut MultiplexedConnection) {
    let keys: Vec<String> = redis.keys("abuse__*").await.unwrap();
    let foreign: Vec<&String> = keys.iter().filter(|k| !LOG_KEYS.iter().any(|p| k.starts_with(p))).collect();
    assert!(
        foreign.is_empty(),
        "database 9 holds abuse keys this test did not write ({} of them, e.g. {:?}); run it on a Redis whose database 9 has none",
        foreign.len(),
        foreign.first()
    );
}

/// testGetLogsSupportsNullableLimit and testGetLogsAppliesOffset, and the token buckets'
/// logs. They list every `abuse__*` key, so they run in database 9 and need it free of other
/// `abuse__*` keys.
#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn redis_pool_logs_list_the_keys() {
    let client = redis::Client::open(url()).unwrap();
    let info = client.get_connection_info().clone();
    let info = info.clone().set_redis_settings(info.redis_settings().clone().set_db(9));
    let client = redis::Client::open(info).unwrap();
    let mut redis = client.get_multiplexed_async_connection().await.unwrap();
    let pool = std::sync::Arc::new({
        let client = client.clone();
        Stack::new(2, move || {
            let client = client.clone();
            async move { Ok(Connection::Redis(client.get_connection_manager().await?)) }
        })
    });

    assert_no_foreign_keys(&mut redis).await;
    clear(&mut redis).await;
    let limit =
        TimeLimit::new("redis-pool-logs-null-limit", 1, 60, time_limit::RedisPool::shared(pool.clone())).unwrap();
    assert!(!limit.check().await.unwrap().limited);
    assert!(!limit.logs(None, None).await.unwrap().is_empty());

    clear(&mut redis).await;
    for (key, value) in [("a", "1"), ("b", "2"), ("c", "3")] {
        let _: () = redis.set(format!("abuse__redis-pool-logs-offset-{key}__1"), value).await.unwrap();
    }
    let limit = TimeLimit::new("redis-pool-logs-offset", 1, 60, time_limit::RedisPool::shared(pool.clone())).unwrap();
    assert_eq!(
        limit.logs(Some(1), Some(1)).await.unwrap(),
        [Counter { key: "abuse__redis-pool-logs-offset-b__1".into(), value: Some(b"2".to_vec()) }]
    );

    clear(&mut redis).await;
    let limit = TokenBucket::new("tb-logs", 3, 0.5, token_bucket::RedisPool::shared(pool)).unwrap();
    limit.check_at(TF).await.unwrap();
    let logs = limit.logs(None, None).await.unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].key, "abuse__tb-logs");
    let mut fields = logs[0].fields.clone();
    fields.sort();
    assert_eq!(fields, [("last_refill".to_owned(), T.to_string().into_bytes()), ("tokens".to_owned(), b"2".to_vec())]);
    clear(&mut redis).await;
}
