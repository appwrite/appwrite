//! [`Publisher`] writes what `Broker\Nats` and `Broker\Redis` write.
//!
//! `fixtures/broker_nats.json` holds messages PHP's `Broker\Nats` stored, with the codec Cloud
//! runs (`Compat` over `Json`), recorded by `fixtures/record.php`: their subject, headers and
//! bytes. What this writes decodes to the same values as PHP's bytes, which is all a consumer
//! reads; the bytes can differ (PHP escapes `/` and non-ASCII characters). That test runs by
//! default. The rest need servers, so they do not:
//!
//! ```sh
//! docker run -d --rm -p 4222:4222 nats:2.12-alpine --jetstream
//! docker run -d --rm -p 6379:6379 redis:7-alpine
//! NATS_URL=nats://127.0.0.1:4222 REDIS_URL=redis://127.0.0.1:6379 \
//!     cargo test -p utopia-queue --test publish -- --ignored
//! ```

use std::collections::HashMap;
use std::time::Duration;

use async_nats::jetstream::{self, Context};
use futures_util::StreamExt;
use opentelemetry::KeyValue;
use opentelemetry_sdk::metrics::data::{AggregatedMetrics, MetricData};
use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader, SdkMeterProvider};
use serde::Deserialize;
use serde_json::{Value, json};
use utopia_queue::{Provision, Publisher, Worker, encode};

#[derive(Deserialize)]
struct Fixture {
    queue: String,
    subject: String,
    headers: HashMap<String, Vec<String>>,
    data: String,
}

fn fixtures() -> Vec<Fixture> {
    serde_json::from_str(include_str!("fixtures/broker_nats.json")).unwrap()
}

/// The envelope's parts, as a consumer reads them.
fn parts(data: &[u8]) -> (String, i64, Value) {
    let envelope: Value = serde_json::from_slice(data).unwrap();
    (envelope["pid"].as_str().unwrap().to_owned(), envelope["timestamp"].as_i64().unwrap(), envelope["payload"].clone())
}

#[test]
fn encodes_each_recorded_message_to_what_php_stored() {
    for fixture in fixtures() {
        let (pid, timestamp, payload) = parts(fixture.data.as_bytes());
        let bytes = encode(&fixture.queue, &payload, timestamp, &pid).unwrap();
        let ours: Value = serde_json::from_slice(&bytes).unwrap();
        let php: Value = serde_json::from_str(&fixture.data).unwrap();
        assert_eq!(ours, php, "queue {}", fixture.queue);
        // The envelope's keys in PHP's order.
        let keys: Vec<&String> = ours.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["pid", "queue", "timestamp", "payload"]);
    }
}

async fn js() -> Context {
    jetstream::new(async_nats::connect(std::env::var("NATS_URL").expect("NATS_URL")).await.unwrap())
}

/// A queue name no earlier run left a stream for.
async fn fresh(js: &Context, name: &str) -> String {
    let queue = format!("publish-{name}-{}", std::process::id());
    let stream = format!("Q_{}", queue.to_uppercase());
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;
    queue
}

async fn last(js: &Context, stream: &str) -> jetstream::message::StreamMessage {
    let mut stream = js.get_stream(stream).await.unwrap();
    let sequence = stream.info().await.unwrap().state.last_sequence;
    stream.get_raw_message(sequence).await.unwrap()
}

#[tokio::test]
#[ignore = "needs a JetStream server: NATS_URL"]
async fn stores_each_recorded_message_as_broker_nats_does_and_a_worker_reads_it() {
    let js = js().await;
    let publisher = Publisher::nats(js.clone(), Provision::default());
    for (n, fixture) in fixtures().into_iter().enumerate() {
        // The recorded queues, renamed per run; `v1.mails` keeps its dot.
        let queue = fresh(&js, &format!("{n}.{}", fixture.queue.replace('.', "-"))).await;
        let (_, _, payload) = parts(fixture.data.as_bytes());

        let pid = publisher.publish(&queue, &payload).await.unwrap();

        let stored = last(&js, &format!("Q_{}", queue.replace('.', "_").to_uppercase())).await;
        let subject = fixture.subject.replace(&fixture.queue.replace('.', "_"), &queue.replace('.', "_"));
        assert_eq!(stored.subject.as_str(), subject);
        let headers = &stored.headers;
        let mut names: Vec<String> = headers.iter().map(|(name, _)| name.to_string()).collect();
        let mut recorded: Vec<String> = fixture.headers.keys().cloned().collect();
        names.sort();
        recorded.sort();
        assert_eq!(names, recorded);
        assert_eq!(headers.get("Content-Type").unwrap().as_str(), fixture.headers["Content-Type"][0]);
        assert_eq!(headers.get("Nats-Msg-Id").unwrap().as_str(), pid);
        let (stored_pid, timestamp, stored_payload) = parts(&stored.payload);
        assert_eq!(stored_pid, pid);
        assert_eq!(stored.payload.as_ref(), encode(&queue, &payload, timestamp, &pid).unwrap().as_slice());
        let php: Value = serde_json::from_str(&fixture.data).unwrap();
        assert_eq!(php["payload"], stored_payload, "decodes to what PHP stored");
        assert_eq!(stored_payload, payload);

        let worker = Worker::join(js.clone(), &queue, &Provision::default()).await.unwrap();
        let mut deliveries = worker.receive(1, Duration::from_secs(2)).await.unwrap();
        let delivery = deliveries.pop().expect("the worker received the message");
        assert_eq!(delivery.envelope.pid, pid);
        assert_eq!(delivery.envelope.queue, queue);
        assert_eq!(delivery.envelope.payload, payload);
        worker.commit(delivery).await.unwrap();
    }
}

#[tokio::test]
#[ignore = "needs a JetStream server: NATS_URL"]
async fn provisions_a_missing_stream_from_the_dsn_and_publishes_into_it() {
    let js = js().await;
    let queue = fresh(&js, "missing").await;
    let dsn =
        format!("{}?replicas=1&maxBytes=1048576&discard=new&duplicateWindow=60", std::env::var("NATS_URL").unwrap());
    let publisher = Publisher::connect(&dsn).await.unwrap();

    publisher.publish(&queue, &json!({ "n": 1 })).await.unwrap();

    let stream = format!("Q_{}", queue.to_uppercase());
    let info = js.get_stream(&stream).await.unwrap().info().await.unwrap().clone();
    assert_eq!(info.config.max_bytes, 1_048_576);
    assert_eq!(info.config.duplicate_window, Duration::from_secs(60));
    assert_eq!(info.state.messages, 1);
    assert!(js.get_stream(format!("{stream}_DEAD")).await.is_ok(), "the dead stream is provisioned with it");
}

#[tokio::test]
#[ignore = "needs a JetStream server: NATS_URL"]
async fn many_go_in_one_batch_and_a_republished_id_is_stored_once() {
    let js = js().await;
    let queue = fresh(&js, "many").await;
    let publisher = Publisher::nats(js.clone(), Provision::default());

    let pids = publisher.publish_many(&queue, &[json!({ "n": 1 }), json!({ "n": 2 })]).await.unwrap();
    assert_eq!(pids.len(), 2);
    assert_ne!(pids[0], pids[1]);

    // A republish of a stored id, as a retry after a lost acknowledgement sends it.
    let stream = format!("Q_{}", queue.to_uppercase());
    let first = last(&js, &stream).await;
    let mut headers = async_nats::HeaderMap::new();
    headers.insert("Nats-Msg-Id", pids[1].as_str());
    let ack =
        js.publish_with_headers(first.subject.clone(), headers, first.payload.clone()).await.unwrap().await.unwrap();
    assert!(ack.duplicate);
    assert_eq!(js.get_stream(&stream).await.unwrap().info().await.unwrap().state.messages, 2);
}

#[tokio::test]
#[ignore = "needs a JetStream server: NATS_URL"]
async fn waits_for_an_owner_read_that_gets_no_answer_and_publishes_once() {
    let js = js().await;
    let queue = fresh(&js, "unread").await;
    let stream = format!("Q_{}", queue.to_uppercase());
    Worker::join(js.clone(), &queue, &Provision::default()).await.unwrap();

    // The stream takes publishes throughout; its API, under a prefix of this test's, answers late.
    let client = async_nats::connect(std::env::var("NATS_URL").unwrap()).await.unwrap();
    let publisher = Publisher::nats(jetstream::with_prefix(client.clone(), &queue), Provision::default());
    let (late, info) = (format!("{queue}.STREAM.INFO.{stream}"), format!("$JS.API.STREAM.INFO.{stream}"));
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(400)).await;
        let mut reads = client.subscribe(late).await.unwrap();
        let read = reads.next().await.unwrap();
        let info = client.request(info, "".into()).await.unwrap();
        client.publish(read.reply.unwrap(), info.payload).await.unwrap();
    });
    let payload = json!({ "n": 1 });
    let published = tokio::time::timeout(Duration::from_secs(15), publisher.publish(&queue, &payload)).await;
    let published = published.expect("the publish did not end").unwrap();

    let stored = last(&js, &stream).await;
    assert_eq!(stored.headers.get("Nats-Msg-Id").unwrap().as_str(), published);
    assert_eq!(js.get_stream(&stream).await.unwrap().info().await.unwrap().state.messages, 1);
}

#[tokio::test]
#[ignore = "needs a JetStream server: NATS_URL"]
async fn refuses_a_stream_another_queue_owns_and_counts_what_it_refused() {
    let exporter = InMemoryMetricExporter::default();
    let provider = SdkMeterProvider::builder().with_reader(PeriodicReader::builder(exporter.clone()).build()).build();
    opentelemetry::global::set_meter_provider(provider.clone());
    let js = js().await;
    // `a.b` and `a_b` share the stream Q_A_B.
    let owner = fresh(&js, "own_er").await;
    let other = owner.replacen('_', ".", 1);
    Worker::join(js.clone(), &owner, &Provision::default()).await.unwrap();

    let error = Publisher::nats(js.clone(), Provision::default()).publish(&other, &json!({})).await.unwrap_err();
    assert!(error.to_string().contains("already belongs to queue"), "{error}");

    // Nor once the same publisher has found the stream to be its owner's.
    let publisher = Publisher::nats(js.clone(), Provision::default());
    publisher.publish(&owner, &json!({})).await.unwrap();
    let error = publisher.publish_many(&other, &[json!({}), json!({})]).await.unwrap_err();
    assert!(error.to_string().contains("already belongs to queue"), "{error}");

    provider.force_flush().unwrap();
    let exported = exporter.get_finished_metrics().unwrap();
    let failures = exported
        .last()
        .unwrap()
        .scope_metrics()
        .flat_map(|scope| scope.metrics())
        .find(|metric| metric.name() == "messaging.publish.failures")
        .expect("messaging.publish.failures was not exported");
    let AggregatedMetrics::U64(MetricData::Sum(sum)) = failures.data() else {
        panic!("messaging.publish.failures is not a counter")
    };
    let failed = |queue: &str| {
        let name = KeyValue::new("messaging.destination.name", queue.to_owned());
        sum.data_points().find(|point| point.attributes().eq([&name])).map(|point| point.value())
    };
    assert_eq!((failed(&owner), failed(&other)), (Some(0), Some(3)));
}

#[tokio::test]
#[ignore = "needs a Redis server: REDIS_URL"]
async fn pushes_onto_the_list_broker_redis_reads() {
    let url = std::env::var("REDIS_URL").expect("REDIS_URL");
    let queue = format!("publish-redis-{}", std::process::id());
    let publisher = Publisher::connect(&url).await.unwrap();

    let pid = publisher.publish(&queue, &json!({ "n": 1 })).await.unwrap();
    let pids = publisher.publish_many(&queue, &[json!({ "n": 2 })]).await.unwrap();

    let worker = Worker::connect(&url, &queue).await.unwrap();
    let mut received = Vec::new();
    for _ in 0..2 {
        let delivery = worker.receive(1, Duration::from_secs(2)).await.unwrap().pop().expect("a message");
        received.push((delivery.envelope.pid.clone(), delivery.envelope.payload["n"].as_i64().unwrap()));
        worker.commit(delivery).await.unwrap();
    }
    assert_eq!(received, vec![(pid, 1), (pids[0].clone(), 2)]);
}

/// Seconds the oldest message waits in the tests of `age`.
const WAITED: u64 = 90;

/// An envelope written `ago` seconds before now.
fn written(queue: &str, ago: u64) -> Vec<u8> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    encode(queue, &json!({}), (now - ago) as i64, "written").unwrap()
}

#[tokio::test]
#[ignore = "needs a JetStream server: NATS_URL"]
async fn the_age_on_nats_is_the_wait_of_the_oldest_message_no_worker_has_taken() {
    let js = js().await;
    let queue = fresh(&js, "age").await;
    let publisher = Publisher::nats(js.clone(), Provision::default());
    assert_eq!(publisher.age(&queue).await.unwrap(), 0, "a queue nothing has created");

    let worker = Worker::join(js.clone(), &queue, &Provision::default()).await.unwrap();
    assert_eq!(publisher.age(&queue).await.unwrap(), 0, "a queue with nothing on it");

    js.publish(format!("q.{queue}.normal"), written(&queue, WAITED).into()).await.unwrap().await.unwrap();
    publisher.publish(&queue, &json!({})).await.unwrap();
    let age = publisher.age(&queue).await.unwrap();
    assert!((WAITED..WAITED + 30).contains(&age), "{age}");

    // Taken but not settled: what waits now is the message published just now.
    let taken = worker.receive(1, Duration::from_secs(2)).await.unwrap();
    assert_eq!(taken.len(), 1);
    assert!(publisher.age(&queue).await.unwrap() < 30);
}

#[tokio::test]
#[ignore = "needs a Redis server: REDIS_URL"]
async fn the_age_on_redis_is_the_wait_of_the_oldest_message() {
    let url = std::env::var("REDIS_URL").expect("REDIS_URL");
    let queue = format!("publish-age-{}", std::process::id());
    let publisher = Publisher::connect(&url).await.unwrap();
    assert_eq!(publisher.age(&queue).await.unwrap(), 0, "an empty queue");

    let mut redis = redis::Client::open(url).unwrap().get_multiplexed_async_connection().await.unwrap();
    let key = format!("utopia-queue.queue.{queue}");
    redis::cmd("LPUSH").arg(&key).arg(written(&queue, WAITED)).exec_async(&mut redis).await.unwrap();
    publisher.publish(&queue, &json!({})).await.unwrap();
    let age = publisher.age(&queue).await.unwrap();
    redis::cmd("DEL").arg(&key).exec_async(&mut redis).await.unwrap();
    assert!((WAITED..WAITED + 30).contains(&age), "{age}");
}
