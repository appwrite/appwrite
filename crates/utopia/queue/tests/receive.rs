//! [`Worker::receive`] against a real JetStream server.
//!
//! Needs a JetStream server, so it does not run by default:
//!
//! ```sh
//! docker run -d --rm -p 4222:4222 nats:2.12-alpine --jetstream
//! NATS_URL=nats://127.0.0.1:4222 cargo test -p utopia-queue --test receive -- --ignored
//! ```

use std::time::Duration;

use async_nats::jetstream;
use utopia_queue::{Provision, Worker};

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_receive_at_max_ack_pending_returns_what_it_has() {
    let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").expect("NATS_URL")).await.unwrap());
    let queue = format!("receive-pending-{}", std::process::id());
    let stream = format!("Q_{}", queue.to_uppercase());
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;
    let worker =
        Worker::join(js.clone(), &queue, &Provision { max_ack_pending: Some(1), ..Default::default() }).await.unwrap();
    for n in 0..2 {
        let body = format!(r#"{{"pid":"{n}","queue":"{queue}","timestamp":0,"payload":{{"n":{n}}}}}"#);
        js.publish(format!("q.{queue}.normal"), body.into()).await.unwrap().await.unwrap();
    }

    // The first message takes the consumer's only slot, so the top-up gets nothing.
    let received = tokio::time::timeout(Duration::from_secs(1), worker.receive(2, Duration::from_secs(1)))
        .await
        .expect("the top-up holds the receive until another message is acknowledged")
        .unwrap();
    assert_eq!(received.len(), 1);
    js.delete_stream(&stream).await.unwrap();
    js.delete_stream(format!("{stream}_DEAD")).await.unwrap();
}

#[tokio::test]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn is_last_attempt_is_set_on_final_jetstream_delivery() {
    let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").expect("NATS_URL")).await.unwrap());
    let queue = format!("receive-last-attempt-{}", std::process::id());
    let stream = format!("Q_{}", queue.to_uppercase());
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;
    let worker = Worker::join(
        js.clone(),
        &queue,
        &Provision { max_deliver: 2, backoff: Some(vec![Duration::from_millis(50)]), ..Default::default() },
    )
    .await
    .unwrap();
    let body = format!(r#"{{"pid":"p1","queue":"{queue}","timestamp":0,"payload":{{"n":1}}}}"#);
    js.publish(format!("q.{queue}.normal"), body.into()).await.unwrap().await.unwrap();

    let first = worker.receive(1, Duration::from_secs(2)).await.unwrap().pop().unwrap();
    assert_eq!(first.attempts, 0);
    assert!(!first.is_last_attempt);
    worker.reject(first, false).await.unwrap();

    let second = worker.receive(1, Duration::from_secs(2)).await.unwrap().pop().unwrap();
    assert_eq!(second.attempts, 1);
    assert!(second.is_last_attempt);
    worker.commit(second).await.unwrap();

    js.delete_stream(&stream).await.unwrap();
    js.delete_stream(format!("{stream}_DEAD")).await.unwrap();
}
