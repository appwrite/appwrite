//! [`Worker::consume`] and [`Worker::consume_batch`] against a real JetStream server, on a queue the
//! worker provisions as `Broker\Nats` does.
//!
//! Needs a JetStream server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 4222:4222 nats:2.12-alpine --jetstream
//! NATS_URL=nats://127.0.0.1:4222 cargo test -p utopia-queue --test consume -- --ignored
//! ```

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use async_nats::jetstream::{self, Context, consumer, stream};
use futures_util::StreamExt;
use utopia_queue::{Batch, Batches, Consume, Delivery, Failure, Flushed, Provision, Publisher, Worker};

/// A fresh queue, provisioned by its worker: each delivery gets `ack_wait`, three attempts, and
/// retries on the same backoff.
async fn queue(name: &str, ack_wait: Duration) -> (Context, String, stream::Stream, Worker) {
    let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").expect("NATS_URL")).await.unwrap());
    let queue = format!("consume-{name}-{}", std::process::id());
    let stream = format!("Q_{}", queue.to_uppercase());
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;
    let provision = Provision { ack_wait, max_deliver: 3, backoff: Some(vec![ack_wait]), ..Default::default() };
    let worker = Worker::join(js.clone(), &queue, &provision).await.unwrap();
    let stream = js.get_stream(&stream).await.unwrap();
    (js, queue, stream, worker)
}

/// Publishes messages numbered `0..count` in the envelope `Broker\Nats` writes.
async fn publish(js: &Context, queue: &str, count: i64) {
    for n in 0..count {
        let body = format!(r#"{{"pid":"{n}","queue":"{queue}","timestamp":0,"payload":{{"n":{n}}}}}"#);
        js.publish(format!("q.{queue}.normal"), body.into()).await.unwrap().await.unwrap();
    }
}

fn number(delivery: &Delivery) -> i64 {
    delivery.envelope.payload["n"].as_i64().unwrap()
}

/// Until `done` holds, checking every 20 ms, for at most 10 s.
async fn until(done: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The queue's waiting and failed counts, as the publisher reads them.
async fn sizes(publisher: &Publisher, queue: &str) -> (u64, u64) {
    (publisher.size(queue, false).await.unwrap(), publisher.size(queue, true).await.unwrap())
}

/// Messages still to deliver or awaiting an acknowledgement, and those dead-lettered.
async fn left(js: &Context, queue: &str) -> (u64, u64) {
    let stream = format!("Q_{}", queue.to_uppercase());
    let mut worker: consumer::PullConsumer = js.get_consumer_from_stream("worker", &stream).await.unwrap();
    let info = worker.info().await.unwrap();
    let dead = js.get_stream(format!("{stream}_DEAD")).await.unwrap().cached_info().state.messages;
    (info.num_pending + info.num_ack_pending as u64, dead)
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_task_queue_fills_each_slot_as_it_frees() {
    let (js, queue, stream, worker) = queue("tasks", Duration::from_secs(30)).await;
    publish(&js, &queue, 3).await;
    let (started, ended, running, most) =
        (Mutex::new(Vec::new()), Mutex::new(Vec::new()), AtomicUsize::new(0), AtomicUsize::new(0));

    // 0 is slow, so 2 runs in the slot 1 frees while 0 still holds the other.
    let handler = async |delivery: &Delivery| {
        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
        most.fetch_max(now, Ordering::SeqCst);
        started.lock().unwrap().push(number(delivery));
        tokio::time::sleep(Duration::from_millis(if number(delivery) == 0 { 1_000 } else { 100 })).await;
        running.fetch_sub(1, Ordering::SeqCst);
        ended.lock().unwrap().push(number(delivery));
        Ok(())
    };
    worker.consume(Consume::fixed(2, 0), until(|| started.lock().unwrap().len() == 3), handler).await.unwrap();

    assert_eq!(most.load(Ordering::SeqCst), 2, "two calls at once, no more");
    assert_eq!(ended.into_inner().unwrap(), [1, 2, 0], "2 did not wait for 0");
    assert_eq!(left(&js, &queue).await, (0, 0), "every message is committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn each_message_is_settled_by_its_result() {
    let (js, queue, stream, worker) = queue("results", Duration::from_secs(1)).await;
    publish(&js, &queue, 3).await;
    let publisher = Publisher::nats(js.clone(), Provision::default());
    assert_eq!(sizes(&publisher, &queue).await, (3, 0), "all three wait");
    let calls = Mutex::new(Vec::new());

    // 0 is committed, 1 given up on, and 2 retried once.
    let handler = async |delivery: &Delivery| {
        calls.lock().unwrap().push(number(delivery));
        match (number(delivery), delivery.attempts) {
            (1, _) => Err(Failure::Permanent),
            (2, 0) => Err(Failure::Retry),
            _ => Ok(()),
        }
    };
    worker.consume(Consume::fixed(3, 0), until(|| calls.lock().unwrap().len() == 4), handler).await.unwrap();

    let mut calls = calls.into_inner().unwrap();
    calls.sort();
    assert_eq!(calls, [0, 1, 2, 2], "only 2 comes back");
    assert_eq!(left(&js, &queue).await, (0, 1), "1 is dead-lettered, the rest committed");
    assert_eq!(sizes(&publisher, &queue).await, (0, 1), "the publisher counts the same");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_lone_message_is_handed_over_at_once() {
    let (js, queue, stream, worker) = queue("lone", Duration::from_secs(30)).await;
    publish(&js, &queue, 1).await;
    let called = Mutex::new(None);

    // Room for ten: the receive takes the one waiting without waiting for more.
    let started = Instant::now();
    let handler = async |_: &Delivery| {
        *called.lock().unwrap() = Some(started.elapsed());
        Ok(())
    };
    worker.consume(Consume::fixed(10, 0), until(|| called.lock().unwrap().is_some()), handler).await.unwrap();

    let called = called.into_inner().unwrap().unwrap();
    assert!(called < Duration::from_millis(100), "called after {called:?}");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_stop_lets_the_running_calls_finish_and_settles_them() {
    let (js, queue, stream, worker) = queue("stop", Duration::from_secs(30)).await;
    publish(&js, &queue, 1).await;
    let started = Mutex::new(None);

    let handler = async |_: &Delivery| {
        *started.lock().unwrap() = Some(Instant::now());
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        Ok(())
    };
    worker.consume(Consume::fixed(1, 0), until(|| started.lock().unwrap().is_some()), handler).await.unwrap();

    let ran = started.into_inner().unwrap().unwrap().elapsed();
    assert!(ran >= Duration::from_millis(1_500), "consume returned after {ran:?}, before the call ended");
    assert_eq!(left(&js, &queue).await, (0, 0), "the call's message is committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_queue_consumed_until_empty_returns() {
    let (js, queue, stream, worker) = queue("empty", Duration::from_secs(30)).await;
    publish(&js, &queue, 2).await;
    let calls = AtomicUsize::new(0);

    let handler = async |_: &Delivery| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };
    let consume = worker.consume(Consume::fixed(1, 0).until_empty(), std::future::pending::<()>(), handler);
    tokio::time::timeout(Duration::from_secs(20), consume).await.expect("the queue is empty").unwrap();

    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(left(&js, &queue).await, (0, 0), "every message is committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_call_longer_than_the_ack_wait_keeps_its_message() {
    let (js, queue, stream, worker) = queue("long", Duration::from_secs(1)).await;
    publish(&js, &queue, 1).await;
    let calls = AtomicUsize::new(0);

    let handler = async |_: &Delivery| {
        calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(3)).await;
        Ok(())
    };
    // A second slot free to take the message, were it redelivered.
    worker.consume(Consume::fixed(2, 0), tokio::time::sleep(Duration::from_millis(500)), handler).await.unwrap();

    assert_eq!(calls.load(Ordering::SeqCst), 1, "the message was not redelivered while its call ran");
    let mut consumer: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
    assert_eq!(consumer.info().await.unwrap().num_redelivered, 0);
    assert_eq!(left(&js, &queue).await, (0, 0));
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_quiet_queue_is_served_by_one_open_request() {
    let (js, queue, stream, worker) = queue("quiet", Duration::from_secs(30)).await;
    // Every pull request the worker sends, as the server receives it.
    let client = async_nats::connect(std::env::var("NATS_URL").unwrap()).await.unwrap();
    let name = stream.cached_info().config.name.clone();
    let mut requests = client.subscribe(format!("$JS.API.CONSUMER.MSG.NEXT.{name}.worker")).await.unwrap();
    client.flush().await.unwrap();
    let calls = AtomicUsize::new(0);

    let handler = async |_: &Delivery| {
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };
    let consume = Consume::fixed(10, 0);
    let (consumed, ()) =
        tokio::join!(worker.consume(consume, until(|| calls.load(Ordering::SeqCst) == 5), handler), async {
            // Five messages, each alone on the queue when it arrives.
            for n in 0..5 {
                tokio::time::sleep(Duration::from_millis(100)).await;
                let body = format!(r#"{{"pid":"{n}","queue":"{queue}","timestamp":0,"payload":{{"n":{n}}}}}"#);
                js.publish(format!("q.{queue}.normal"), body.into()).await.unwrap().await.unwrap();
            }
        });
    consumed.unwrap();

    let mut sent = 0;
    while tokio::time::timeout(Duration::from_millis(100), requests.next()).await.is_ok_and(|request| request.is_some())
    {
        sent += 1;
    }
    assert!(sent <= 2, "{sent} pull requests for five messages");
    assert_eq!(left(&js, &queue).await, (0, 0));
    js.delete_stream(name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_prefetched_message_is_held_while_it_waits() {
    // Each message waits behind the one before for longer than the ack wait.
    let (js, queue, stream, worker) = queue("prefetch", Duration::from_secs(1)).await;
    publish(&js, &queue, 3).await;
    let (calls, waiting) = (Mutex::new(Vec::new()), Mutex::new(None));

    let handler = async |delivery: &Delivery| {
        if calls.lock().unwrap().is_empty() {
            let mut consumer: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
            *waiting.lock().unwrap() = Some(consumer.info().await.unwrap().num_ack_pending);
        }
        calls.lock().unwrap().push(number(delivery));
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        Ok(())
    };
    // Stopped with two still waiting, which the stop runs before consume returns.
    let consume = Consume::fixed(1, 2);
    worker.consume(consume, until(|| calls.lock().unwrap().len() == 1), handler).await.unwrap();

    assert_eq!(waiting.into_inner().unwrap(), Some(3), "the two behind the first were taken ahead");
    assert_eq!(calls.into_inner().unwrap(), [0, 1, 2], "each ran once, in order, the stop notwithstanding");
    let mut consumer: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
    assert_eq!(consumer.info().await.unwrap().num_redelivered, 0, "none came back while it waited");
    assert_eq!(left(&js, &queue).await, (0, 0));
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn no_prefetch_takes_no_more_than_the_slots() {
    let (js, queue, stream, worker) = queue("slots", Duration::from_secs(30)).await;
    publish(&js, &queue, 3).await;
    let (calls, held) = (AtomicUsize::new(0), Mutex::new(Vec::new()));

    let handler = async |_: &Delivery| {
        let mut consumer: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
        let pending = consumer.info().await.unwrap().num_ack_pending;
        held.lock().unwrap().push(pending);
        calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };
    let consume = Consume::fixed(1, 0);
    worker.consume(consume, until(|| calls.load(Ordering::SeqCst) == 3), handler).await.unwrap();

    assert_eq!(held.into_inner().unwrap(), [1, 1, 1], "one message held at a time");
    assert_eq!(left(&js, &queue).await, (0, 0));
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

/// One write: its messages, how long after the batch opened it began, and when it began
/// and ended.
type Write = (Vec<i64>, Duration, Instant, Instant);

/// A batch that records what it writes.
struct Recorder<'a> {
    written: &'a Mutex<Vec<Write>>,
    held: Vec<(i64, u64)>,
    opened: Instant,
    /// Full at this many messages; 0 never.
    full_at: usize,
    /// How long a write takes.
    takes: Duration,
}

impl<'a> Recorder<'a> {
    fn new(written: &'a Mutex<Vec<Write>>, full_at: usize, takes: Duration) -> Self {
        // The worker sets the deadline just after constructing the batch. Rejecting
        // delivery 0 takes time and does not restart the linger for delivery 1.
        Self { written, held: Vec::new(), opened: Instant::now(), full_at, takes }
    }
}

impl Batch for Recorder<'_> {
    /// 0 cannot be taken in.
    fn add(&mut self, delivery: &Delivery) -> Result<(), Failure> {
        if number(delivery) == 0 {
            return Err(Failure::Permanent);
        }
        self.held.push((number(delivery), delivery.attempts));
        Ok(())
    }

    fn full(&self) -> bool {
        self.held.len() == self.full_at
    }

    /// 2 fails its first write, and the rest are written.
    async fn flush(self) -> Flushed {
        let began = Instant::now();
        tokio::time::sleep(self.takes).await;
        let numbers = self.held.iter().map(|(n, _)| *n).collect();
        let after = began - self.opened;
        self.written.lock().unwrap().push((numbers, after, began, Instant::now()));
        Ok(self
            .held
            .iter()
            .enumerate()
            .filter(|(_, held)| **held == (2, 0))
            .map(|(at, _)| (at, Failure::Retry))
            .collect())
    }
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_batch_is_written_once_its_linger_ends() {
    // 2 comes back 1 s after its failed write.
    let (js, queue, stream, worker) = queue("linger", Duration::from_secs(1)).await;
    publish(&js, &queue, 4).await;
    let written = Mutex::new(Vec::new());

    let batches = Batches { linger: Duration::from_millis(500), size: 10 };
    let stop = until(|| written.lock().unwrap().len() == 2);
    worker.consume_batch(batches, stop, || Recorder::new(&written, 0, Duration::ZERO)).await.unwrap();

    let written = written.into_inner().unwrap();
    let mut first = written[0].0.clone();
    first.sort();
    assert_eq!(first, [1, 2, 3], "one write for the messages that arrived together, 0 refused by add");
    assert!(written[0].1 >= batches.linger, "written {:?} after the batch opened", written[0].1);
    assert_eq!(written[1].0, [2], "only the message its write failed comes back");
    assert_eq!(left(&js, &queue).await, (0, 1), "0 is dead-lettered, the rest committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_full_batch_is_written_at_once() {
    let (js, queue, stream, worker) = queue("full", Duration::from_secs(30)).await;
    // 0 is refused, so 1 to 4 make two full batches.
    publish(&js, &queue, 5).await;
    let written = Mutex::new(Vec::new());

    let batches = Batches { linger: Duration::from_secs(10), size: 10 };
    let stop = until(|| written.lock().unwrap().len() == 2);
    worker.consume_batch(batches, stop, || Recorder::new(&written, 2, Duration::ZERO)).await.unwrap();

    let written = written.into_inner().unwrap();
    assert_eq!(written.iter().map(|w| w.0.len()).collect::<Vec<_>>(), [2, 2], "{written:?}");
    assert!(written.iter().all(|w| w.1 < Duration::from_secs(1)), "none waited out the linger: {written:?}");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_batch_of_size_messages_is_written_at_once() {
    let (js, queue, stream, worker) = queue("size", Duration::from_secs(30)).await;
    publish(&js, &queue, 7).await;
    let written = Mutex::new(Vec::new());

    let batches = Batches { linger: Duration::from_secs(10), size: 3 };
    let stop = until(|| written.lock().unwrap().len() == 2);
    worker.consume_batch(batches, stop, || Recorder::new(&written, 0, Duration::ZERO)).await.unwrap();

    let written = written.into_inner().unwrap();
    assert_eq!(written.iter().map(|w| w.0.len()).collect::<Vec<_>>(), [3, 3], "{written:?}");
    assert!(written.iter().all(|w| w.1 < Duration::from_secs(1)), "none waited out the linger: {written:?}");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn one_batch_is_written_at_a_time() {
    let (js, queue, stream, worker) = queue("one-write", Duration::from_secs(30)).await;
    // 0 is refused, so 1 to 6 make six full batches of one.
    publish(&js, &queue, 7).await;
    let written = Mutex::new(Vec::new());

    let batches = Batches { linger: Duration::from_secs(10), size: 10 };
    let stop = until(|| written.lock().unwrap().len() == 6);
    worker.consume_batch(batches, stop, || Recorder::new(&written, 1, Duration::from_millis(100))).await.unwrap();

    let written = written.into_inner().unwrap();
    assert!(written.windows(2).all(|w| w[1].2 >= w[0].3), "a write began before the last ended: {written:?}");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_linger_longer_than_the_ack_wait_keeps_its_messages() {
    let (js, queue, stream, worker) = queue("batch-hold", Duration::from_secs(1)).await;
    publish(&js, &queue, 2).await;
    let written = Mutex::new(Vec::new());

    let batches = Batches { linger: Duration::from_millis(2_500), size: 10 };
    let stop = until(|| written.lock().unwrap().len() == 1);
    worker.consume_batch(batches, stop, || Recorder::new(&written, 0, Duration::from_millis(1_500))).await.unwrap();

    let written = written.into_inner().unwrap();
    assert_eq!(written[0].0, [1], "1 was not redelivered into its own batch while it waited");
    assert_eq!(left(&js, &queue).await, (0, 1), "nothing comes back after the write");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn adaptive_persists_hint_in_jetstream_kv_and_warm_starts_replacement_worker() {
    let (js, queue, stream, pod1) = queue("adaptive-hint", Duration::from_secs(30)).await;
    publish(&js, &queue, 100).await;

    let count1 = AtomicUsize::new(0);
    pod1.consume(Consume::adaptive(1, 16), until(|| count1.load(Ordering::SeqCst) >= 60), async |_: &Delivery| {
        tokio::time::sleep(Duration::from_millis(10)).await;
        count1.fetch_add(1, Ordering::SeqCst);
        Ok(())
    })
    .await
    .unwrap();

    let hints = js.get_key_value("utopia_queue_adaptive_r1").await.expect("pod 1 should create the hint bucket");
    let hint = hints.get(queue.to_lowercase()).await.unwrap().expect("pod 1 should write the NATS KV adaptive hint");
    let limit = serde_json::from_slice::<serde_json::Value>(&hint).unwrap()["limit"].as_f64().expect("hint limit");

    // Publish a fresh batch so `pod1` draining early cannot starve `pod2`.
    publish(&js, &queue, 40).await;

    // Replacement worker joins the same queue and should start warm from the JetStream KV hint.
    let pod2 = Worker::join(js.clone(), &queue, &Provision::default()).await.unwrap();
    let in_flight = AtomicUsize::new(0);
    let peak = AtomicUsize::new(0);
    let count2 = AtomicUsize::new(0);
    pod2.consume(Consume::adaptive(1, 16), until(|| count2.load(Ordering::SeqCst) >= 12), async |_: &Delivery| {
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
        "replacement worker should start warm from the NATS KV hint: limit {limit}, so at least {warm} handlers before the first finishes, saw {peak}"
    );
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}
