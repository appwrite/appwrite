//! A batching worker's `messaging.process.duration`, against a real JetStream server. Its own
//! test binary, because it installs the global meter provider.
//!
//! ```sh
//! docker run -d --rm -p 4222:4222 nats:2.12-alpine --jetstream
//! NATS_URL=nats://127.0.0.1:4222 cargo test -p utopia-queue --test batch_metrics -- --ignored
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_nats::jetstream;
use opentelemetry_sdk::metrics::data::{AggregatedMetrics, MetricData};
use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader, SdkMeterProvider};
use utopia_queue::{Batch, Batches, Delivery, Failure, Flushed, Provision, Worker};

/// Takes 100 ms to write.
struct Slow<'a> {
    written: &'a AtomicBool,
}

impl Batch for Slow<'_> {
    fn add(&mut self, _: &Delivery) -> Result<(), Failure> {
        Ok(())
    }

    async fn flush(self) -> Flushed {
        tokio::time::sleep(Duration::from_millis(100)).await;
        self.written.store(true, Ordering::Relaxed);
        Ok(Vec::new())
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a JetStream server at NATS_URL"]
async fn a_batched_message_is_timed_by_the_write_not_the_wait_for_its_batch() {
    let exporter = InMemoryMetricExporter::default();
    let provider = SdkMeterProvider::builder().with_reader(PeriodicReader::builder(exporter.clone()).build()).build();
    opentelemetry::global::set_meter_provider(provider.clone());

    let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").expect("NATS_URL")).await.unwrap());
    let queue = format!("batch-metrics-{}", std::process::id());
    let stream = format!("Q_{}", queue.to_uppercase());
    let _ = js.delete_stream(&stream).await;
    let worker = Worker::join(js.clone(), &queue, &Provision::default()).await.unwrap();
    for n in 0..2 {
        let body = format!(r#"{{"pid":"{n}","queue":"{queue}","timestamp":0,"payload":{{}}}}"#);
        js.publish(format!("q.{queue}.normal"), body.into()).await.unwrap().await.unwrap();
    }

    // Two messages wait a second for a batch of ten that never fills, then take 100 ms to write.
    let written = AtomicBool::new(false);
    let stop = async {
        while !written.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let batches = Batches { linger: Duration::from_secs(1), size: 10 };
    worker.consume_batch(batches, stop, || Slow { written: &written }).await.unwrap();
    let _ = js.delete_stream(&stream).await;
    let _ = js.delete_stream(format!("{stream}_DEAD")).await;

    provider.force_flush().unwrap();
    let exported = exporter.get_finished_metrics().unwrap();
    let (count, sum) = exported
        .iter()
        .flat_map(|resource| resource.scope_metrics())
        .flat_map(|scope| scope.metrics())
        .find(|metric| metric.name() == "messaging.process.duration")
        .map(|metric| match metric.data() {
            AggregatedMetrics::F64(MetricData::Histogram(h)) => {
                let point = h.data_points().next().unwrap();
                (point.count(), point.sum())
            }
            _ => panic!("messaging.process.duration is not a histogram"),
        })
        .expect("messaging.process.duration was not exported");

    // One sample per message, each the write it waited on and not the linger before it.
    assert_eq!(count, 2);
    let each = sum / 2.0;
    assert!((0.1..0.5).contains(&each), "processed in {each}s each");
}
