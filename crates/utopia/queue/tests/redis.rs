//! [`Worker`] against a real Redis server, on a queue as `Broker\Redis` keeps it.
//!
//! Needs a Redis server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 6379:6379 redis:7-alpine
//! REDIS_URL=redis://127.0.0.1:6379 cargo test -p utopia-queue --test redis -- --ignored
//! ```

use std::sync::Mutex;
use std::time::{Duration, Instant};

use redis::AsyncCommands;
use redis::aio::MultiplexedConnection;
use utopia_queue::{Consume, Failure, Publisher, Worker};

/// A fresh queue with nothing left of an earlier run, and the key each of its parts is under.
async fn queue(name: &str) -> (MultiplexedConnection, String) {
    let url = std::env::var("REDIS_URL").expect("REDIS_URL");
    let mut redis = redis::Client::open(url).unwrap().get_multiplexed_async_connection().await.unwrap();
    let queue = format!("redis-{name}-{}", std::process::id());
    let keys: Vec<String> = redis.keys(format!("utopia-queue.*{queue}*")).await.unwrap();
    if !keys.is_empty() {
        let _: () = redis.del(keys).await.unwrap();
    }
    (redis, queue)
}

fn key(kind: &str, queue: &str) -> String {
    format!("utopia-queue.{kind}.{queue}")
}

/// The queue's waiting and failed counts, as the publisher reads them.
async fn sizes(publisher: &Publisher, queue: &str) -> (u64, u64) {
    (publisher.size(queue, false).await.unwrap(), publisher.size(queue, true).await.unwrap())
}

/// The envelope `Broker\Redis::publish()` writes with its default codec.
fn envelope(queue: &str, pid: &str, timestamp: i64) -> String {
    format!(r#"{{"pid":"{pid}","queue":"{queue}","timestamp":{timestamp},"payload":{{"pid":"{pid}"}}}}"#)
}

/// Pushes each pid's envelope as `Broker\Redis::publish()` does.
async fn publish(redis: &mut MultiplexedConnection, queue: &str, pids: &[&str]) {
    for pid in pids {
        let _: () = redis.lpush(key("queue", queue), envelope(queue, pid, 1)).await.unwrap();
    }
}

/// Consumes until `count` messages have been handled, for at most 10 s, and returns the pids
/// handled.
async fn consume(worker: &Worker, count: usize, handler: impl Fn(&str) -> Result<(), Failure>) -> Vec<(String, u64)> {
    let handled = Mutex::new(Vec::new());
    let deadline = Instant::now() + Duration::from_secs(10);
    let done = async {
        while handled.lock().unwrap().len() < count && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let consume = Consume::fixed(2, 2);
    worker
        .consume(consume, done, async |delivery| {
            handled.lock().unwrap().push((delivery.envelope.pid.clone(), delivery.attempts));
            handler(&delivery.envelope.pid)
        })
        .await
        .unwrap();
    let mut handled = handled.into_inner().unwrap();
    handled.sort();
    handled
}

async fn get(redis: &mut MultiplexedConnection, key: &str) -> Option<String> {
    redis.get(key).await.unwrap()
}

async fn list(redis: &mut MultiplexedConnection, key: &str) -> Vec<String> {
    redis.lrange(key, 0, -1).await.unwrap()
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_committed_message_leaves_nothing_behind() {
    let (mut redis, queue) = queue("commit").await;
    publish(&mut redis, &queue, &["a", "b", "c"]).await;
    let worker = Worker::connect(&std::env::var("REDIS_URL").unwrap(), &queue).await.unwrap();

    let handled = consume(&worker, 3, |_| Ok(())).await;

    assert_eq!(handled, [("a".into(), 0), ("b".into(), 0), ("c".into(), 0)]);
    let stats = |kind| format!("utopia-queue.stats.{queue}.{kind}");
    assert_eq!(get(&mut redis, &stats("total")).await.as_deref(), Some("3"));
    assert_eq!(get(&mut redis, &stats("success")).await.as_deref(), Some("3"));
    assert_eq!(get(&mut redis, &stats("processing")).await.as_deref(), Some("0"));
    assert!(list(&mut redis, &key("processing", &queue)).await.is_empty());
    let left: Vec<String> = redis.keys(format!("utopia-queue.*.{queue}.[abc]")).await.unwrap();
    assert!(left.is_empty(), "no job, claim or owner key is left: {left:?}");
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_rejected_message_waits_on_the_failed_list_for_retry() {
    let (mut redis, queue) = queue("reject").await;
    publish(&mut redis, &queue, &["kept", "lost"]).await;
    let publisher = Publisher::connect(&std::env::var("REDIS_URL").unwrap()).await.unwrap();
    assert_eq!(sizes(&publisher, &queue).await, (2, 0), "both wait");
    let worker = Worker::connect(&std::env::var("REDIS_URL").unwrap(), &queue).await.unwrap();

    consume(&worker, 2, |pid| if pid == "lost" { Err(Failure::Retry) } else { Ok(()) }).await;

    assert_eq!(list(&mut redis, &key("failed", &queue)).await, ["lost"]);
    assert_eq!(sizes(&publisher, &queue).await, (0, 1), "none waits, the rejected one counts as failed");
    // retry() requeues it from the payload the rejection keeps.
    let job = get(&mut redis, &format!("utopia-queue.jobs.{queue}.lost")).await.expect("the payload is kept");
    assert!(job.contains(r#""pid":"lost""#), "{job}");
    assert_eq!(get(&mut redis, &format!("utopia-queue.stats.{queue}.failed")).await.as_deref(), Some("1"));
    assert!(list(&mut redis, &key("processing", &queue)).await.is_empty());
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_message_no_worker_can_read_is_set_aside_on_the_poison_list() {
    let (mut redis, queue) = queue("poison").await;
    // Nested as deep as a PHP job may be, a message is still read; past the reader's bound it is not.
    let nested = |pid: &str, levels: usize| {
        let payload = format!("{}{}", "[".repeat(levels), "]".repeat(levels));
        format!(r#"{{"pid":"{pid}","queue":"{queue}","timestamp":1,"payload":{payload}}}"#)
    };
    let (deep, deeper) = (nested("deep", 514), nested("deeper", 5_000));
    let _: () = redis.lpush(key("queue", &queue), "not an envelope").await.unwrap();
    let _: () = redis.lpush(key("queue", &queue), &deeper).await.unwrap();
    let _: () = redis.lpush(key("queue", &queue), &deep).await.unwrap();
    publish(&mut redis, &queue, &["after"]).await;
    let worker = Worker::connect(&std::env::var("REDIS_URL").unwrap(), &queue).await.unwrap();

    let handled = consume(&worker, 2, |_| Ok(())).await;

    assert_eq!(handled, [("after".into(), 0), ("deep".into(), 0)]);
    assert_eq!(list(&mut redis, &key("poison", &queue)).await, [deeper.as_str(), "not an envelope"]);
}

/// What a worker that died holding messages leaves: a claim whose heartbeat lapsed, and a
/// reservation it never claimed.
#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn what_a_dead_worker_held_runs_again() {
    let (mut redis, queue) = queue("reap").await;
    let jobs = format!("utopia-queue.jobs.{queue}.claimed");
    let _: () = redis.set(&jobs, envelope(&queue, "claimed", 0)).await.unwrap();
    let _: () = redis.set(format!("utopia-queue.owners.{queue}.claimed"), "dead").await.unwrap();
    let _: () = redis.lpush(key("processing", &queue), "claimed").await.unwrap();
    let _: () = redis.set(format!("utopia-queue.stats.{queue}.processing"), 1).await.unwrap();
    let reservation = format!("utopia-queue.reservations.{queue}.dead");
    let _: () = redis.lpush(&reservation, envelope(&queue, "reserved", 1)).await.unwrap();
    let _: () = redis.zadd(key("reservations", &queue), &reservation, 1).await.unwrap();
    let worker = Worker::connect(&std::env::var("REDIS_URL").unwrap(), &queue).await.unwrap();

    let handled = consume(&worker, 2, |_| Ok(())).await;

    // The claim comes back under a fresh pid, one attempt on.
    assert_eq!(handled.len(), 2, "{handled:?}");
    assert!(handled.contains(&("reserved".into(), 0)), "{handled:?}");
    assert!(
        handled.iter().any(|(pid, attempts)| pid != "reserved" && pid != "claimed" && *attempts == 1),
        "{handled:?}"
    );
    assert_eq!(get(&mut redis, &jobs).await, None);
    assert!(list(&mut redis, &key("processing", &queue)).await.is_empty());
    assert_eq!(get(&mut redis, &format!("utopia-queue.stats.{queue}.processing")).await.as_deref(), Some("0"));
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn adaptive_persists_hint_in_redis_and_warm_starts_replacement_worker() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let (mut redis, queue) = queue("adaptive-hint").await;
    let pids: Vec<String> = (0..100).map(|i| format!("msg-{i}")).collect();
    let refs: Vec<&str> = pids.iter().map(String::as_str).collect();
    publish(&mut redis, &queue, &refs).await;

    let url = std::env::var("REDIS_URL").unwrap();
    let pod1 = Worker::connect(&url, &queue).await.unwrap();
    let count1 = AtomicUsize::new(0);
    let stop1 = async {
        let deadline = Instant::now() + Duration::from_secs(10);
        while count1.load(Ordering::SeqCst) < 60 && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    pod1.consume(Consume::adaptive(1, 16), stop1, async |_| {
        tokio::time::sleep(Duration::from_millis(10)).await;
        count1.fetch_add(1, Ordering::SeqCst);
        Ok(())
    })
    .await
    .unwrap();

    let hint = get(&mut redis, &key("adaptive", &queue)).await.expect("pod 1 should write Redis adaptive hint");
    let limit = serde_json::from_str::<serde_json::Value>(&hint).unwrap()["limit"].as_f64().expect("hint limit");

    // Publish a fresh batch so `pod1` draining early cannot starve `pod2`.
    let pod2_pids: Vec<String> = (100..140).map(|i| format!("msg-{i}")).collect();
    let pod2_refs: Vec<&str> = pod2_pids.iter().map(String::as_str).collect();
    publish(&mut redis, &queue, &pod2_refs).await;

    let pod2 = Worker::connect(&url, &queue).await.unwrap();
    let in_flight = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let count2 = AtomicUsize::new(0);
    let stop2 = async {
        let deadline = Instant::now() + Duration::from_secs(10);
        while count2.load(Ordering::SeqCst) < 12 && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    pod2.consume(Consume::adaptive(1, 16), stop2, async |_| {
        let cur = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        if count2.load(Ordering::SeqCst) == 0 {
            peak.fetch_max(cur, Ordering::SeqCst);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        in_flight.fetch_sub(1, Ordering::SeqCst);
        count2.fetch_add(1, Ordering::SeqCst);
        Ok(())
    })
    .await
    .unwrap();

    let peak = peak.load(Ordering::SeqCst);
    let warm = (limit * 0.5).floor().max(1.0) as usize;
    assert!(
        peak >= warm,
        "replacement worker should start warm from the Redis hint: limit {limit}, so at least {warm} handlers before the first finishes, saw {peak}"
    );
}
