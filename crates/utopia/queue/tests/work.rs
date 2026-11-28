//! [`Worker::work`] against a real JetStream server, on a queue provisioned as `Broker\Nats`
//! provisions it.
//!
//! Needs a JetStream server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 4222:4222 nats:2.12-alpine --jetstream
//! NATS_URL=nats://127.0.0.1:4222 cargo test -p utopia-queue --test work -- --ignored
//! ```

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use async_nats::jetstream::{self, Context, consumer, stream};
use utopia_queue::{Delivery, Failure, Limits, Worker};

/// A queue whose consumer gives each delivery `ack_wait` and retries on the same backoff.
async fn queue(name: &str, ack_wait: Duration) -> (Context, String, stream::Stream) {
    let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").expect("NATS_URL")).await.unwrap());
    let queue = format!("work-{name}-{}", std::process::id());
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

fn numbers(deliveries: &[Delivery]) -> Vec<i64> {
    deliveries.iter().map(|delivery| delivery.envelope.payload["n"].as_i64().unwrap()).collect()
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
    let (calls, ended, running, most) =
        (Mutex::new(Vec::new()), Mutex::new(Vec::new()), AtomicUsize::new(0), AtomicUsize::new(0));

    // 0 is slow, so 2 runs in the slot 1 frees while 0 still holds the other.
    let handler = async |deliveries: &[Delivery]| {
        let now = running.fetch_add(1, Ordering::SeqCst) + 1;
        most.fetch_max(now, Ordering::SeqCst);
        let numbers = numbers(deliveries);
        calls.lock().unwrap().push(numbers.clone());
        tokio::time::sleep(Duration::from_millis(if numbers == [0] { 1_000 } else { 100 })).await;
        running.fetch_sub(1, Ordering::SeqCst);
        ended.lock().unwrap().extend(numbers);
        [Ok(())]
    };
    let stop = until(|| calls.lock().unwrap().len() == 3);
    worker.work(Limits { concurrency: 2, batch: 1 }, stop, handler).await.unwrap();

    let calls = calls.into_inner().unwrap();
    assert!(calls.iter().all(|call| call.len() == 1), "one message per call: {calls:?}");
    assert_eq!(most.load(Ordering::SeqCst), 2, "two calls at once, no more");
    assert_eq!(ended.into_inner().unwrap(), [1, 2, 0], "2 did not wait for 0");
    assert_eq!(left(&stream, &queue).await, (0, 0), "every message is committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_batch_is_what_has_arrived_up_to_its_size() {
    let (js, queue, stream) = queue("batches", Duration::from_secs(30)).await;
    publish(&js, &queue, 10).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let calls = Mutex::new(Vec::new());

    let handler = async |deliveries: &[Delivery]| {
        calls.lock().unwrap().push(numbers(deliveries));
        vec![Ok(()); deliveries.len()]
    };
    let stop = until(|| calls.lock().unwrap().iter().map(Vec::len).sum::<usize>() == 10);
    worker.work(Limits { concurrency: 1, batch: 4 }, stop, handler).await.unwrap();

    let calls = calls.into_inner().unwrap();
    assert!(calls.iter().all(|call| call.len() <= 4), "no call over the batch size: {calls:?}");
    assert_eq!(calls[0], [0, 1, 2, 3], "a backlog fills the batch");
    assert_eq!(calls.concat(), (0..10).collect::<Vec<_>>());
    assert_eq!(left(&stream, &queue).await, (0, 0));
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_lone_message_does_not_wait_for_a_batch() {
    let (js, queue, stream) = queue("lone", Duration::from_secs(30)).await;
    publish(&js, &queue, 1).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let called = Mutex::new(None);

    let started = Instant::now();
    let handler = async |_: &[Delivery]| {
        *called.lock().unwrap() = Some(started.elapsed());
        [Ok(())]
    };
    worker
        .work(Limits { concurrency: 1, batch: 10 }, until(|| called.lock().unwrap().is_some()), handler)
        .await
        .unwrap();

    let called = called.into_inner().unwrap().unwrap();
    assert!(called < Duration::from_millis(100), "called after {called:?}");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn each_message_is_settled_by_its_own_result() {
    let (js, queue, stream) = queue("results", Duration::from_secs(1)).await;
    publish(&js, &queue, 3).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let calls = Mutex::new(Vec::new());

    // The first call commits 0, gives up on 1 and leaves 2 out, which retries it.
    let handler = async |deliveries: &[Delivery]| {
        let first = calls.lock().unwrap().is_empty();
        calls.lock().unwrap().push(numbers(deliveries));
        if first { vec![Ok(()), Err(Failure::Permanent)] } else { vec![Ok(()); deliveries.len()] }
    };
    let stop = until(|| calls.lock().unwrap().len() == 2);
    worker.work(Limits { concurrency: 1, batch: 3 }, stop, handler).await.unwrap();

    assert_eq!(calls.into_inner().unwrap(), [vec![0, 1, 2], vec![2]], "only 2 comes back");
    assert_eq!(left(&stream, &queue).await, (0, 1), "1 is dead-lettered, the rest committed");
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_stop_lets_the_running_calls_finish_and_settles_them() {
    let (js, queue, stream) = queue("stop", Duration::from_secs(30)).await;
    publish(&js, &queue, 1).await;
    let worker = Worker::join(js.clone(), &queue).await.unwrap();
    let started = Mutex::new(None);

    let handler = async |_: &[Delivery]| {
        *started.lock().unwrap() = Some(Instant::now());
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        [Ok(())]
    };
    let stop = until(|| started.lock().unwrap().is_some());
    worker.work(Limits { concurrency: 1, batch: 1 }, stop, handler).await.unwrap();

    let ran = started.into_inner().unwrap().unwrap().elapsed();
    assert!(ran >= Duration::from_millis(1_500), "work returned after {ran:?}, before the call ended");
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

    let handler = async |_: &[Delivery]| {
        calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(3)).await;
        [Ok(())]
    };
    // A second slot free to take the message, were it redelivered.
    let stop = tokio::time::sleep(Duration::from_millis(500));
    worker.work(Limits { concurrency: 2, batch: 1 }, stop, handler).await.unwrap();

    assert_eq!(calls.load(Ordering::SeqCst), 1, "the message was not redelivered while its call ran");
    let mut consumer: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
    assert_eq!(consumer.info().await.unwrap().num_redelivered, 0);
    assert_eq!(left(&stream, &queue).await, (0, 0));
    js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
}
