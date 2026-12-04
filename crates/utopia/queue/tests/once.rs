//! [`Worker::consume_once`] against a real Redis server, which holds both the queue and the
//! claims, and a store that can store a write and still fail it.
//!
//! Needs a Redis server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 6379:6379 redis:7-alpine
//! REDIS_URL=redis://127.0.0.1:6379 cargo test -p utopia-queue --test once -- --ignored
//! ```

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use redis::AsyncCommands;
use redis::aio::ConnectionManager;
use serde_json::json;
use utopia_queue::{Batches, Claims, Delivery, Failed, Failure, Lease, Once, Publisher, Store, Worker};

/// What the next write does.
#[derive(Clone, Copy, Debug)]
enum Write {
    Store,
    /// Stored, but the answer never came: the next attempt must find it, not store it again.
    StoreUnanswered,
    Refuse,
}

/// The store's contents, shared by every batch.
#[derive(Default)]
struct Sink {
    /// How many times each id was written.
    stored: HashMap<String, usize>,
    writes: VecDeque<Write>,
    lookups: usize,
    /// Each batch's retried positions, as `settled` saw them.
    settled: Vec<HashSet<usize>>,
}

struct Memory {
    sink: Arc<Mutex<Sink>>,
    ids: Vec<String>,
}

impl Store for Memory {
    type Attempt = HashSet<String>;

    fn add(&mut self, delivery: &Delivery) -> Result<String, Failure> {
        let id = delivery.envelope.pid.clone();
        self.ids.push(id.clone());
        Ok(id)
    }

    async fn begin(&self, positions: &[usize]) -> Result<Self::Attempt, Failed> {
        let mut sink = self.sink.lock().unwrap();
        sink.lookups += 1;
        Ok(positions.iter().map(|at| &self.ids[*at]).filter(|id| sink.stored.contains_key(*id)).cloned().collect())
    }

    fn stored(&self, attempt: &Self::Attempt, position: usize) -> bool {
        attempt.contains(&self.ids[position])
    }

    async fn write(&self, _: &Self::Attempt, positions: &[usize], lease: &Lease) -> Result<(), Failed> {
        lease.check()?;
        let mut sink = self.sink.lock().unwrap();
        let write = sink.writes.pop_front().unwrap_or(Write::Store);
        if !matches!(write, Write::Refuse) {
            for at in positions {
                *sink.stored.entry(self.ids[*at].clone()).or_default() += 1;
            }
        }
        match write {
            Write::Store => Ok(()),
            Write::StoreUnanswered => Err(Failed::new("Insert", "no answer")
                .running_until(tokio::time::Instant::now() + Duration::from_millis(200))),
            Write::Refuse => Err(Failed::new("Insert", "refused")),
        }
    }

    fn settled(self, retried: &HashSet<usize>) {
        self.sink.lock().unwrap().settled.push(retried.clone());
    }
}

struct Run {
    worker: Worker,
    publisher: Publisher,
    redis: ConnectionManager,
    claims: Claims,
    queue: String,
    prefix: String,
}

async fn run(name: &str) -> Run {
    let url = std::env::var("REDIS_URL").expect("REDIS_URL");
    let queue = format!("once-{name}-{}", std::process::id());
    let redis = redis::Client::open(url.as_str()).unwrap().get_connection_manager().await.unwrap();
    let mut clean = redis.clone();
    let keys: Vec<String> = clean.keys(format!("*{queue}*")).await.unwrap();
    if !keys.is_empty() {
        let _: () = clean.del(keys).await.unwrap();
    }
    let prefix = format!("claims-{queue}");
    Run {
        worker: Worker::connect(&url, &queue).await.unwrap(),
        publisher: Publisher::connect(&url).await.unwrap(),
        claims: Claims::new(redis.clone(), prefix.clone()),
        redis,
        queue,
        prefix,
    }
}

fn once() -> Once {
    Once {
        batches: Batches { linger: Duration::from_millis(50), size: 10 },
        claim: Duration::from_secs(10),
        fresh: Duration::from_secs(5),
        waits: vec![Duration::from_millis(50)],
    }
}

impl Run {
    /// Consumes until `done` holds for the sink or 10s pass, then stops. Returns each failed
    /// attempt's kind and number.
    async fn consume(&self, sink: &Arc<Mutex<Sink>>, done: impl Fn(&Sink) -> bool) -> Vec<(&'static str, usize)> {
        self.consume_until(sink, async {
            let deadline = Instant::now() + Duration::from_secs(10);
            while !done(&sink.lock().unwrap()) && Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
    }

    async fn consume_until(&self, sink: &Arc<Mutex<Sink>>, stop: impl Future) -> Vec<(&'static str, usize)> {
        let failures = Mutex::new(Vec::new());
        self.worker
            .consume_once(
                &once(),
                &self.claims,
                stop,
                &|failed: &Failed, attempt| failures.lock().unwrap().push((failed.kind, attempt)),
                || Memory { sink: sink.clone(), ids: Vec::new() },
            )
            .await
            .unwrap();
        failures.into_inner().unwrap()
    }

    async fn list(&self, kind: &str) -> Vec<String> {
        self.redis.clone().lrange(format!("utopia-queue.{kind}.{}", self.queue), 0, -1).await.unwrap()
    }
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_write_that_was_stored_without_an_answer_is_found_not_written_again() {
    let run = run("unanswered").await;
    run.publisher.publish_with_id(&run.queue, "event-1", &json!({"n": 1})).await.unwrap();
    let sink = Arc::new(Mutex::new(Sink { writes: [Write::StoreUnanswered].into(), ..Sink::default() }));

    let failures = run.consume(&sink, |sink| !sink.settled.is_empty()).await;

    let failed = run.list("failed").await;
    let claim: Option<String> = run.redis.clone().get(format!("{}:event-1", run.prefix)).await.unwrap();
    let sink = sink.lock().unwrap();
    assert_eq!(sink.stored, HashMap::from([("event-1".to_owned(), 1)]));
    assert_eq!(failures, [("Insert", 1)]);
    assert_eq!(sink.lookups, 2, "the second attempt looked before it wrote");
    assert_eq!(sink.settled, [HashSet::new()], "committed");
    assert!(failed.is_empty());
    assert_eq!(claim, None, "released once stored");
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn copies_in_one_batch_are_stored_once_and_all_committed() {
    let run = run("copies").await;
    let payload = json!({"n": 1});
    let other = json!({"n": 2});
    run.publisher
        .publish_many_with_ids(&run.queue, &[("event-1", &payload), ("event-2", &other), ("event-1", &payload)])
        .await
        .unwrap();
    let sink = Arc::new(Mutex::new(Sink::default()));

    let failures = run.consume(&sink, |sink| sink.stored.len() == 2 && !sink.settled.is_empty()).await;

    let failed = run.list("failed").await;
    let sink = sink.lock().unwrap();
    assert_eq!(sink.stored, HashMap::from([("event-1".to_owned(), 1), ("event-2".to_owned(), 1)]));
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(sink.lookups, 1, "the copy is settled as the first, not claimed and looked up after it");
    assert!(sink.settled.iter().all(HashSet::is_empty), "{:?}", sink.settled);
    assert!(failed.is_empty());
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_message_already_stored_by_an_earlier_delivery_is_committed_without_a_write() {
    let run = run("redelivered").await;
    run.publisher.publish_with_id(&run.queue, "event-1", &json!({"n": 1})).await.unwrap();
    let sink = Arc::new(Mutex::new(Sink::default()));
    sink.lock().unwrap().stored.insert("event-1".to_owned(), 1);

    run.consume(&sink, |sink| !sink.settled.is_empty()).await;

    let sink = sink.lock().unwrap();
    assert_eq!(sink.stored, HashMap::from([("event-1".to_owned(), 1)]));
    assert_eq!(sink.settled, [HashSet::new()]);
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_message_another_worker_has_claimed_goes_back_to_the_queue_unstored() {
    let run = run("elsewhere").await;
    let _: () = run.redis.clone().set_ex(format!("{}:event-1", run.prefix), "another-worker", 30).await.unwrap();
    run.publisher.publish_with_id(&run.queue, "event-1", &json!({"n": 1})).await.unwrap();
    let sink = Arc::new(Mutex::new(Sink::default()));

    run.consume(&sink, |sink| !sink.settled.is_empty()).await;

    let failed = run.list("failed").await;
    let claim: Option<String> = run.redis.clone().get(format!("{}:event-1", run.prefix)).await.unwrap();
    let sink = sink.lock().unwrap();
    assert!(sink.stored.is_empty());
    assert_eq!(sink.lookups, 0, "not looked up without the claim");
    assert_eq!(sink.settled, [HashSet::from([0])]);
    assert_eq!(failed, ["event-1"], "rejected under its own pid");
    assert_eq!(claim.as_deref(), Some("another-worker"), "the other worker's claim is left alone");
}

#[tokio::test]
#[ignore = "needs a Redis server at REDIS_URL"]
async fn a_stop_while_the_store_refuses_hands_the_message_back_and_leaves_its_claim() {
    let run = run("stop").await;
    run.publisher.publish_with_id(&run.queue, "event-1", &json!({"n": 1})).await.unwrap();
    let sink = Arc::new(Mutex::new(Sink { writes: vec![Write::Refuse; 1_000].into(), ..Sink::default() }));
    let refused = {
        let sink = sink.clone();
        async move {
            while sink.lock().unwrap().lookups < 3 {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }
    };

    let failures = run.consume_until(&sink, refused).await;

    let failed = run.list("failed").await;
    let claim: Option<String> = run.redis.clone().get(format!("{}:event-1", run.prefix)).await.unwrap();
    let sink = sink.lock().unwrap();
    assert!(sink.stored.is_empty());
    assert!(failures.len() >= 3 && failures.iter().all(|(kind, _)| *kind == "Insert"), "{failures:?}");
    assert_eq!(sink.settled, [HashSet::from([0])]);
    assert_eq!(failed, ["event-1"]);
    assert!(claim.is_some(), "a refused write may still be running, so its claim lapses by itself");
}
