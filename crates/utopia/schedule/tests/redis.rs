//! [`RedisStore`] against a real Redis server.
//!
//! Needs a Redis server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 6379:6379 redis:7-alpine
//! REDIS_URL=redis://127.0.0.1:6379 cargo test -p utopia-schedule --test redis -- --ignored
//! ```

mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::*;
use redis::AsyncCommands;
use redis::aio::MultiplexedConnection;
use time::OffsetDateTime;
use utopia_schedule::{Claim, Options, RedisStore, Scheduler, Store};

/// A connection, and a store on a key no earlier run left a claim in.
async fn fresh(name: &str) -> (MultiplexedConnection, RedisStore<MultiplexedConnection>) {
    let url = std::env::var("REDIS_URL").expect("REDIS_URL");
    let mut redis = redis::Client::open(url).unwrap().get_multiplexed_async_connection().await.unwrap();
    let key = format!("utopia-schedule-test-{name}-{}", std::process::id());
    let _: () = redis.del(&key).await.unwrap();
    (redis.clone(), RedisStore::new(redis, key))
}

const WATERMARK: f64 = 1_787_022_060.0;

/// The moment `seconds` after the Unix epoch, to the microsecond.
fn moment(seconds: f64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos((seconds * 1e6).round() as i128 * 1_000).unwrap()
}

/// A claim, its moments in Unix seconds.
fn claim(token: &str, expires_at: f64, covered_until: Option<f64>, synced_until: Option<f64>) -> Claim {
    Claim {
        token: token.into(),
        expires_at: moment(expires_at),
        covered_until: covered_until.map(moment),
        synced_until: synced_until.map(moment),
    }
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn an_empty_store_holds_no_claim() {
    let (_, store) = fresh("empty").await;
    assert_eq!(store.load().await.unwrap(), None);
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn the_first_claim_takes_the_key_and_no_later_one_can() {
    let (_, store) = fresh("first").await;

    assert!(store.swap(None, &claim("leader", 100.5, None, None)).await.unwrap());
    assert!(!store.swap(None, &claim("standby", 200.0, None, None)).await.unwrap());

    assert_eq!(store.load().await.unwrap(), Some(claim("leader", 100.5, None, None)));
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn every_field_of_the_claim_round_trips_in_the_shared_record() {
    let (mut redis, store) = fresh("fields").await;
    let stored = claim("leader", 1_787_022_090.25, Some(WATERMARK + 0.000_001), Some(WATERMARK - 30.5));

    assert!(store.swap(None, &stored).await.unwrap());
    assert_eq!(store.load().await.unwrap(), Some(stored));

    // The record `utopia-php/schedule` reads and writes: fixed six-decimal moments.
    let record: HashMap<String, String> = redis.hgetall(store.key()).await.unwrap();
    assert_eq!(record["token"], "leader");
    assert_eq!(record["expiresAt"], "1787022090.250000");
    assert_eq!(record["coveredUntil"], "1787022060.000001");
    assert_eq!(record["syncedUntil"], "1787022029.500000");
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_claim_php_wrote_before_it_recorded_syncs_still_loads() {
    let (mut redis, store) = fresh("legacy").await;
    let fields = [("token", "php"), ("expiresAt", "100.500000"), ("coveredUntil", "")];
    let _: () = redis.hset_multiple(store.key(), &fields).await.unwrap();

    assert_eq!(store.load().await.unwrap(), Some(claim("php", 100.5, None, None)));
    assert!(store.swap(Some("php"), &claim("rust", 200.0, Some(WATERMARK), None)).await.unwrap());
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_stale_token_cannot_overwrite_its_successor() {
    let (_, store) = fresh("stale").await;
    store.swap(None, &claim("leader", 100.0, Some(WATERMARK), None)).await.unwrap();
    assert!(store.swap(Some("leader"), &claim("standby", 200.0, Some(WATERMARK + 60.0), None)).await.unwrap());

    // The deposed leader's late commit would rewind coverage.
    assert!(!store.swap(Some("leader"), &claim("leader", 300.0, Some(WATERMARK), None)).await.unwrap());

    let held = store.load().await.unwrap().unwrap();
    assert_eq!((held.token.as_str(), held.covered_until), ("standby", Some(moment(WATERMARK + 60.0))));
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_released_claim_keeps_its_watermark_and_can_be_taken() {
    let (_, store) = fresh("released").await;
    store.swap(None, &claim("leader", 100.0, Some(WATERMARK), None)).await.unwrap();
    assert!(store.swap(Some("leader"), &claim("", 0.0, Some(WATERMARK), None)).await.unwrap());

    assert_eq!(store.load().await.unwrap(), Some(claim("", 0.0, Some(WATERMARK), None)));
    // An empty token is a released claim, not a missing one.
    assert!(!store.swap(None, &claim("next", 200.0, None, None)).await.unwrap());
    assert!(store.swap(Some(""), &claim("next", 200.0, Some(WATERMARK), None)).await.unwrap());
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn the_key_never_expires() {
    // A TTL would delete the watermark along with the lease.
    let (mut redis, store) = fresh("ttl").await;
    store.swap(None, &claim("leader", 1.0, Some(WATERMARK), None)).await.unwrap();

    let ttl: i64 = redis.ttl(store.key()).await.unwrap();
    assert_eq!(ttl, -1);
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_key_of_another_type_is_an_error_not_an_empty_store() {
    let (mut redis, store) = fresh("wrongtype").await;
    let _: () = redis.set(store.key(), "not a hash").await.unwrap();

    assert!(store.load().await.is_err());
    assert!(store.swap(None, &claim("leader", 100.0, None, None)).await.is_err());
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_field_that_is_not_a_moment_is_an_error() {
    let (mut redis, store) = fresh("garbled").await;
    let _: () = redis.hset_multiple(store.key(), &[("token", "leader"), ("expiresAt", "soon")]).await.unwrap();

    let failed = store.load().await.unwrap_err();
    assert_eq!(failed.to_string(), "Claim field `expiresAt` holds \"soon\", which is not a moment");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn only_one_of_many_contenders_takes_a_fresh_claim() {
    let (_, store) = fresh("contend").await;
    let store = Arc::new(store);

    let contenders: Vec<_> = (0..32)
        .map(|i| {
            let store = store.clone();
            tokio::spawn(async move { store.swap(None, &claim(&format!("c{i}"), 100.0, None, None)).await })
        })
        .collect();
    let mut winners = 0;
    for contender in contenders {
        winners += usize::from(contender.await.unwrap().unwrap());
    }

    assert_eq!(winners, 1);
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn two_schedulers_sharing_redis_elect_one_leader() {
    let (_, store) = fresh("elect").await;
    let clock = clock("2026-08-18 03:00:30");
    let table = Table::new(rows([("fn", cron("* * * * *"))]));
    let build = |token: &str| {
        let options = Options { token: Some(token.into()), lease: Some(secs(60)), ..Options::default() };
        Scheduler::new(table.clone(), store.clone(), clock.clone(), options).unwrap()
    };
    let (mut first, mut second) = (build("first"), build("second"));
    first.reconcile(false).await.unwrap();
    second.reconcile(false).await.unwrap();

    first.tick().await.unwrap();
    first.commit().await.unwrap();
    clock.advance(secs(45)); // 03:01:15
    assert_eq!(runs(&first.tick().await.unwrap()), ["fn@03:01:00"]);
    assert!(second.tick().await.unwrap().is_empty(), "the claim is held");
    first.commit().await.unwrap();

    // The leader goes quiet past its lease; the standby resumes at the shared watermark.
    clock.advance(secs(120)); // 03:03:15
    assert_eq!(runs(&second.tick().await.unwrap()), ["fn@03:02:00", "fn@03:03:00"]);
    second.commit().await.unwrap();
    assert!(first.tick().await.unwrap().is_empty(), "and the old leader stands by");
}
