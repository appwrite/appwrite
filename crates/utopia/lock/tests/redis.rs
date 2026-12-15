//! [`Distributed`] against a real Redis server.
//!
//! Needs a Redis server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 6379:6379 redis:7-alpine
//! REDIS_URL=redis://127.0.0.1:6379 cargo test -p utopia-lock --test redis -- --ignored
//! ```

use std::time::Duration;

use redis::AsyncCommands;
use redis::aio::MultiplexedConnection;
use utopia_lock::{Distributed, Error, Lock, Wait};

/// A connection and a key no earlier run left a lease on.
async fn fresh(name: &str) -> (MultiplexedConnection, String) {
    let url = std::env::var("REDIS_URL").expect("REDIS_URL");
    let mut redis = redis::Client::open(url).unwrap().get_multiplexed_async_connection().await.unwrap();
    let key = format!("utopia-lock-test-{name}-{}", std::process::id());
    let _: () = redis.del(&key).await.unwrap();
    (redis, key)
}

async fn ttl(redis: &mut MultiplexedConnection, key: &str) -> i64 {
    redis.ttl(key).await.unwrap()
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_lease_excludes_others_until_released() {
    let (mut redis, key) = fresh("excludes").await;
    let a = Distributed::new(redis.clone(), &key, 30);
    let b = Distributed::new(redis.clone(), &key, 30);

    assert!(a.try_acquire().await.unwrap());
    assert!(a.is_held().await.unwrap());
    assert!(ttl(&mut redis, &key).await > 0, "the lease has the TTL");
    assert!(!b.try_acquire().await.unwrap());
    assert!(!b.acquire(Wait::For(Duration::from_millis(150))).await.unwrap());
    assert!(matches!(b.with_lock(Wait::None, async {}).await, Err(Error::Contention(_))));

    a.release().await.unwrap();
    assert!(!a.is_held().await.unwrap());
    let stored: Option<String> = redis.get(&key).await.unwrap();
    assert_eq!(stored, None, "release deletes the key");
    assert!(b.try_acquire().await.unwrap());
    b.release().await.unwrap();
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn only_the_holder_refreshes_and_releases() {
    let (mut redis, key) = fresh("holder").await;
    let a = Distributed::new(redis.clone(), &key, 30);
    let b = Distributed::new(redis.clone(), &key, 30);
    assert!(a.try_acquire().await.unwrap());

    let _: () = redis.expire(&key, 5).await.unwrap();
    assert!(a.refresh().await.unwrap());
    assert!(ttl(&mut redis, &key).await > 5, "refresh restores the TTL");

    assert!(!b.refresh().await.unwrap(), "no token, no refresh");
    b.release().await.unwrap();
    assert!(a.is_held().await.unwrap(), "a release without the token leaves the lease");

    a.release().await.unwrap();
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_stale_token_cannot_touch_a_successors_lease() {
    let (mut redis, key) = fresh("stale").await;
    let a = Distributed::new(redis.clone(), &key, 30);
    let b = Distributed::new(redis.clone(), &key, 30);
    assert!(a.try_acquire().await.unwrap());

    // a's lease expires while a still thinks it holds it, and b takes the key.
    let _: () = redis.del(&key).await.unwrap();
    assert!(b.try_acquire().await.unwrap());

    assert!(!a.is_held().await.unwrap());
    assert!(!a.refresh().await.unwrap());
    a.release().await.unwrap();
    assert!(b.is_held().await.unwrap(), "a's late release must not delete b's lease");

    b.release().await.unwrap();
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn an_adopted_token_refreshes_and_releases_the_lease() {
    let (redis, key) = fresh("adopt").await;
    let a = Distributed::new(redis.clone(), &key, 30);
    assert!(a.try_acquire().await.unwrap());

    let c = Distributed::new(redis.clone(), &key, 30);
    c.adopt(&a.token().unwrap()).unwrap();
    assert!(c.is_held().await.unwrap());
    assert!(c.refresh().await.unwrap());
    c.release().await.unwrap();
    assert!(!a.is_held().await.unwrap());
}

#[utopia_async::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn with_lock_releases_after_the_section() {
    let (redis, key) = fresh("section").await;
    let a = Distributed::new(redis.clone(), &key, 30);
    let b = Distributed::new(redis.clone(), &key, 30);
    let value = a.with_lock(Wait::None, async { 7 }).await.unwrap();
    assert_eq!(value, 7);
    assert!(b.try_acquire().await.unwrap(), "the section's lease is released");
    b.release().await.unwrap();
}
