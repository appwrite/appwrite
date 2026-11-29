//! A worker provisioning its queue as `Broker\Nats` does, against a real JetStream server.
//!
//! Needs a JetStream server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 4222:4222 nats:2.11-alpine -js
//! NATS_URL=nats://127.0.0.1:4222 cargo test -p utopia-queue --test provision -- --ignored
//! ```

#![cfg(feature = "nats")]

use std::collections::HashMap;
use std::time::Duration;

use async_nats::jetstream::{self, Context, consumer, stream};
use utopia_queue::jetstream::Worker;

async fn fresh(name: &str) -> (Context, String, String) {
    let url = std::env::var("NATS_URL").expect("NATS_URL");
    let js = jetstream::new(async_nats::connect(&url).await.unwrap());
    let queue = format!("provision-{name}-{}", std::process::id());
    let stream = format!("Q_{}", queue.to_uppercase());
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;
    (js, queue, url)
}

async fn consumer_config(js: &Context, queue: &str) -> consumer::Config {
    let stream = format!("Q_{}", queue.to_uppercase());
    let mut consumer: consumer::PullConsumer = js.get_consumer_from_stream("worker", &stream).await.unwrap();
    consumer.info().await.unwrap().config.clone()
}

#[utopia_async::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_worker_creates_the_queue_nothing_has_published_to() {
    let (js, queue, dsn) = fresh("cold").await;
    Worker::connect(&format!("{dsn}?backoff=5,30&maxDeliver=4&maxAckPending=50&deadMaxAge=3600"), &queue)
        .await
        .unwrap();

    let stream = format!("Q_{}", queue.to_uppercase());
    let identity = format!("12:utopia-queue:{queue}");
    let work = js.get_stream(&stream).await.unwrap().cached_info().config.clone();
    assert_eq!(work.subjects, [format!("q.{queue}.normal")]);
    assert_eq!(work.retention, stream::RetentionPolicy::WorkQueue);
    assert_eq!(work.duplicate_window, Duration::from_secs(120));
    assert_eq!(work.metadata.get("utopia_queue_identity"), Some(&identity));

    let dead = js.get_stream(format!("{stream}_DEAD")).await.unwrap().cached_info().config.clone();
    assert_eq!(dead.subjects, [format!("q.{queue}.dead"), format!("q.{queue}.dead.>")]);
    assert_eq!(dead.max_age, Duration::from_secs(3600));

    let worker = consumer_config(&js, &queue).await;
    assert_eq!(worker.max_deliver, 5, "one past the budget, for the worker to dead-letter");
    assert_eq!(worker.ack_wait, Duration::from_secs(5), "the first backoff step");
    assert_eq!(worker.backoff, [Duration::from_secs(5), Duration::from_secs(30)]);
    assert_eq!(worker.max_ack_pending, 50);
    assert_eq!(worker.metadata.get("utopia_queue_spare_delivery").map(String::as_str), Some("1"));
    js.delete_stream(&stream).await.unwrap();
    js.delete_stream(format!("{stream}_DEAD")).await.unwrap();
}

#[utopia_async::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_changed_dsn_rewrites_the_consumer() {
    let (js, queue, dsn) = fresh("change").await;
    Worker::connect(&format!("{dsn}?maxAckPending=100"), &queue).await.unwrap();
    Worker::connect(&format!("{dsn}?maxAckPending=200"), &queue).await.unwrap();

    assert_eq!(consumer_config(&js, &queue).await.max_ack_pending, 200);
    let stream = format!("Q_{}", queue.to_uppercase());
    js.delete_stream(&stream).await.unwrap();
    js.delete_stream(format!("{stream}_DEAD")).await.unwrap();
}

#[utopia_async::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_stream_another_queue_owns_is_refused() {
    let (js, queue, dsn) = fresh("owned").await;
    let stream = format!("Q_{}", queue.to_uppercase());
    js.create_stream(stream::Config {
        name: stream.clone(),
        subjects: vec![format!("q.{queue}.normal")],
        retention: stream::RetentionPolicy::WorkQueue,
        metadata: HashMap::from([("utopia_queue_identity".into(), "5:other:queue".into())]),
        ..Default::default()
    })
    .await
    .unwrap();

    assert!(Worker::connect(&dsn, &queue).await.is_err());
    let config = js.get_stream(&stream).await.unwrap().cached_info().config.clone();
    assert_eq!(
        config.metadata.get("utopia_queue_identity").map(String::as_str),
        Some("5:other:queue"),
        "the other queue's stream is left as it was"
    );
    assert!(js.get_stream(format!("{stream}_DEAD")).await.is_err(), "nothing else was created");
    js.delete_stream(&stream).await.unwrap();
}
