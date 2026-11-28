//! [`Worker::consume`] and [`batched`](utopia_queue::batched) against a real JetStream server, on a queue provisioned as `Broker\Nats`
//! provisions it.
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
use utopia_queue::{Batch, Delivery, Failure, Flushed, Worker, batched};

/// A queue whose consumer gives each delivery `ack_wait` and retries on the same backoff.
async fn queue(name: &str, ack_wait: Duration) -> (Context, String, stream::Stream) {
    let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").expect("NATS_URL")).await.unwrap());
    let queue = format!("consume-{name}-{}", std::process::id());
    let _ = js.delete_stream(format!("Q_{}", queue.to_uppercase())).await;
    let stream = js
        .create_stream(stream::Config {
            name: format!("Q_{}", queue.to_uppercase()),
            subjects: vec![format!("q.{queue}.normal"), format!("q.{queue}.dead.>")],
            ..Default::default()
        })
        .await
        .unwrap();
    stream
        .create_consumer(consumer::pull::Config {
            durable_name: Some("worker".into()),
            filter_subject: format!("q.{queue}.normal"),
            ack_policy: consumer::AckPolicy::Explicit,
            max_deliver: 3,
            backoff: vec![ack_wait],
            ..Default::default()
        })
        .await
        .unwrap();
    (js, queue, stream)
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

/// Messages still to deliver or awaiting an acknowledgement, and those dead-lettered.
async fn left(stream: &stream::Stream, queue: &str) -> (u64, u64) {
    let mut worker: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
    let info = worker.info().await.unwrap();
    let mut dead: consumer::PullConsumer = stream
        .create_consumer(consumer::pull::Config { filter_subject: format!("q.{queue}.dead.>"), ..Default::default() })
        .await
        .unwrap();
    (info.num_pending + info.num_ack_pending as u64, dead.info().await.unwrap().num_pending)
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_task_queue_fills_each_slot_as_it_frees() {
    let (js, queue, stream) = queue("tasks", Duration::from_secs(30)).await;
    publish(&js, &queue, 3).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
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
    worker.consume(2, until(|| started.lock().unwrap().len() == 3), handler).await.unwrap();

    assert_eq!(most.load(Ordering::SeqCst), 2, "two calls at once, no more");
    assert_eq!(ended.into_inner().unwrap(), [1, 2, 0], "2 did not wait for 0");
    assert_eq!(left(&stream, &queue).await, (0, 0), "every message is committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn each_message_is_settled_by_its_result() {
    let (js, queue, stream) = queue("results", Duration::from_secs(1)).await;
    publish(&js, &queue, 3).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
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
    worker.consume(3, until(|| calls.lock().unwrap().len() == 4), handler).await.unwrap();

    let mut calls = calls.into_inner().unwrap();
    calls.sort();
    assert_eq!(calls, [0, 1, 2, 2], "only 2 comes back");
    assert_eq!(left(&stream, &queue).await, (0, 1), "1 is dead-lettered, the rest committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_lone_message_is_handed_over_at_once() {
    let (js, queue, stream) = queue("lone", Duration::from_secs(30)).await;
    publish(&js, &queue, 1).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let called = Mutex::new(None);

    // Room for ten: the receive takes the one waiting without waiting for more.
    let started = Instant::now();
    let handler = async |_: &Delivery| {
        *called.lock().unwrap() = Some(started.elapsed());
        Ok(())
    };
    worker.consume(10, until(|| called.lock().unwrap().is_some()), handler).await.unwrap();

    let called = called.into_inner().unwrap().unwrap();
    assert!(called < Duration::from_millis(100), "called after {called:?}");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_stop_lets_the_running_calls_finish_and_settles_them() {
    let (js, queue, stream) = queue("stop", Duration::from_secs(30)).await;
    publish(&js, &queue, 1).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let started = Mutex::new(None);

    let handler = async |_: &Delivery| {
        *started.lock().unwrap() = Some(Instant::now());
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        Ok(())
    };
    worker.consume(1, until(|| started.lock().unwrap().is_some()), handler).await.unwrap();

    let ran = started.into_inner().unwrap().unwrap().elapsed();
    assert!(ran >= Duration::from_millis(1_500), "consume returned after {ran:?}, before the call ended");
    assert_eq!(left(&stream, &queue).await, (0, 0), "the call's message is committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_call_longer_than_the_ack_wait_keeps_its_message() {
    let (js, queue, stream) = queue("long", Duration::from_secs(1)).await;
    publish(&js, &queue, 1).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let calls = AtomicUsize::new(0);

    let handler = async |_: &Delivery| {
        calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(3)).await;
        Ok(())
    };
    // A second slot free to take the message, were it redelivered.
    worker.consume(2, tokio::time::sleep(Duration::from_millis(500)), handler).await.unwrap();

    assert_eq!(calls.load(Ordering::SeqCst), 1, "the message was not redelivered while its call ran");
    let mut consumer: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
    assert_eq!(consumer.info().await.unwrap().num_redelivered, 0);
    assert_eq!(left(&stream, &queue).await, (0, 0));
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

/// A batch that records what it writes: each write's messages, and how long after the batch's
/// first message it came.
struct Recorder<'a> {
    written: &'a Mutex<Vec<(Vec<i64>, Duration)>>,
    held: Vec<(i64, u64)>,
    opened: Option<Instant>,
    /// Full at this many messages; 0 never.
    full_at: usize,
}

impl<'a> Recorder<'a> {
    fn new(written: &'a Mutex<Vec<(Vec<i64>, Duration)>>, full_at: usize) -> Self {
        Self { written, held: Vec::new(), opened: None, full_at }
    }
}

impl Batch for Recorder<'_> {
    /// 0 cannot be taken in.
    fn add(&mut self, delivery: &Delivery) -> Result<(), Failure> {
        if number(delivery) == 0 {
            return Err(Failure::Permanent);
        }
        self.opened.get_or_insert_with(Instant::now);
        self.held.push((number(delivery), delivery.attempts));
        Ok(())
    }

    fn full(&self) -> bool {
        self.held.len() == self.full_at
    }

    /// 2 fails its first write, and the rest are written.
    async fn flush(self) -> Flushed {
        let numbers = self.held.iter().map(|(n, _)| *n).collect();
        self.written.lock().unwrap().push((numbers, self.opened.unwrap().elapsed()));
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
    let (js, queue, stream) = queue("linger", Duration::from_secs(1)).await;
    publish(&js, &queue, 4).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let written = Mutex::new(Vec::new());

    let handler = batched(Duration::from_millis(500), || Recorder::new(&written, 0));
    worker.consume(10, until(|| written.lock().unwrap().len() == 2), handler).await.unwrap();

    let written = written.into_inner().unwrap();
    let mut first = written[0].0.clone();
    first.sort();
    assert_eq!(first, [1, 2, 3], "one write for the messages that arrived together, 0 refused by add");
    assert!(written[0].1 >= Duration::from_millis(500), "written {:?} after its first message", written[0].1);
    assert_eq!(written[1].0, [2], "only the message its write failed comes back");
    assert_eq!(left(&stream, &queue).await, (0, 1), "0 is dead-lettered, the rest committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_full_batch_is_written_at_once() {
    let (js, queue, stream) = queue("full", Duration::from_secs(30)).await;
    // 0 is refused, so 1 to 4 make two full batches.
    publish(&js, &queue, 5).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let written = Mutex::new(Vec::new());

    let handler = batched(Duration::from_secs(10), || Recorder::new(&written, 2));
    let stop = until(|| written.lock().unwrap().len() == 2);
    worker.consume(10, stop, handler).await.unwrap();

    let written = written.into_inner().unwrap();
    assert_eq!(written.iter().map(|(numbers, _)| numbers.len()).collect::<Vec<_>>(), [2, 2], "{written:?}");
    assert!(
        written.iter().all(|(_, after)| *after < Duration::from_secs(1)),
        "none waited out the linger: {written:?}"
    );
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}
