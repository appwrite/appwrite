//! The executions queue's worker: writes function and site execution snapshots to ClickHouse.
//!
//! It reads the queue from NATS JetStream or Redis, wherever the API publishes it.
//!
//! Each message is an execution, a batch of them, or a cancelled execution's delete. Messages are
//! collected into batches, each written in one insert at most LINGER after its first message, so
//! a pod makes about two inserts a second. A batch is written at once when it holds MOST_MESSAGES messages, MOST_ROWS rows,
//! MOST_BYTES of documents, or an execution's first snapshot (`waiting` or `scheduled`): the API
//! answers the create before it is written. A message is acknowledged once ClickHouse has stored it, so a killed worker loses
//! nothing.
//!
//! An insert that fails is retried on the queue's backoff, unless ClickHouse refused the rows
//! themselves: then each message is written on its own, so only the one that holds the bad row
//! fails, and it is dead-lettered, since a retry cannot change its rows. A message that holds no
//! execution is dead-lettered at once for the same reason.
//!
//! Configuration is [`config::Config`]: the environment, over the YAML file named as the first
//! argument, if there is one. A value that is not valid stops the worker at its start.
//!
//! Spans go to stdout through utopia-span: one `worker.executions` span per insert, written only
//! when it failed, is not `info`, or was a retry.

mod config;
mod snapshot;

use std::cell::RefCell;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use opentelemetry::KeyValue;
use opentelemetry_otlp::{MetricExporter, WithExportConfig};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use utopia_clickhouse::{Client as ClickHouse, Error as ClickHouseError};
use utopia_config::{Config as _, Environment, Errors, File, Yaml};
use utopia_dsn::Dsn;
use utopia_query::builder::Format;
use utopia_queue::{Batch, Batches, Delivery, Flushed, Worker};
use utopia_span::exporter::SentryField;
use utopia_span::{Exporter, Failure, Sentry, Span, Stdout};

use crate::config::Config;
use crate::snapshot::Versions;

/// `Store::TABLE`.
const TABLE: &str = "executions";
/// How long a batch waits for more messages after its first.
const LINGER: Duration = Duration::from_millis(500);
/// A batch of this many messages is written without waiting out its linger. A pod holds at most
/// twice as many, one batch being written and the next filling; the consumer's maxAckPending caps
/// them further.
const MOST_MESSAGES: usize = 2_500;
/// Nor one with this many rows: a message can hold several executions.
const MOST_ROWS: usize = 2_500;
/// Nor one with this many bytes of serialized rows (documents carry an execution's logs and errors).
const MOST_BYTES: usize = 16 << 20;
/// The span of an insert, as `app/worker.php` names the PHP worker's.
const ACTION: &str = "worker.executions";
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    let config = match load() {
        Ok(config) => config,
        Err(errors) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            Span::new("process.start").finish_with(None, Some(Failure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };
    // reqwest is built without a provider of its own, for ClickHouse and the metrics exporter.
    let _ = rustls::crypto::ring::default_provider().install_default();
    Span::set_exporters(exporters(&config));
    let start = span(&config, "process.start");
    // Outside the runtime: the exporter's blocking HTTP client runs its own.
    let meters = match meters(&config) {
        Ok(meters) => meters,
        Err(error) => {
            start.finish_with(None, Some(error));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            start.finish_with(None, Some(Failure::from_error(&error)));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };
    let code = runtime.block_on(async {
        let stop = match utopia_queue::shutdown() {
            Ok(stop) => stop,
            Err(error) => {
                start.finish_with(None, Some(Failure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };
        match connect(&config).await {
            Ok((clickhouse, worker)) => {
                start.finish();
                run(&config, &clickhouse, &worker, stop).await;
                span(&config, "process.stop").finish();
                ExitCode::SUCCESS
            }
            Err(error) => {
                start.finish_with(None, Some(error));
                ExitCode::FAILURE
            }
        }
    });
    drop(runtime);
    // Exports what was recorded since the last minute's export.
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    Span::flush(SENTRY_FLUSH);
    code
}

/// The configuration: the environment, over the YAML file named as the first argument, if any.
fn load() -> Result<Config, Errors> {
    let environment = Environment::new();
    match std::env::args_os().nth(1) {
        Some(path) => Config::load(&[&File::new(path, Yaml), &environment]),
        None => Config::load(&[&environment]),
    }
}

/// The meter provider utopia-queue records into, exporting as the PHP workers' telemetry does
/// (`app/worker.php`): OTLP over HTTP once a minute, as service `executions` in namespace
/// `_APP_EDITION`. Without `_APP_TELEMETRY_ENDPOINT_METRICS` nothing is installed and the metrics
/// are no-ops.
fn meters(config: &Config) -> Result<Option<SdkMeterProvider>, Failure> {
    let Some(endpoint) = config.metrics.clone() else {
        return Ok(None);
    };
    let exporter = MetricExporter::builder()
        .with_http()
        .with_endpoint(endpoint)
        .build()
        .map_err(|error| Failure::from_error(&error))?;
    let mut resource = Resource::builder_empty()
        .with_service_name("executions")
        .with_attribute(KeyValue::new("service.namespace", config.edition.clone()));
    if let Some(host) = config.hostname.clone() {
        resource = resource.with_attribute(KeyValue::new("service.instance.id", host));
    }
    let meters = SdkMeterProvider::builder()
        .with_resource(resource.build())
        .with_reader(PeriodicReader::builder(exporter).with_interval(Duration::from_secs(60)).build())
        .build();
    opentelemetry::global::set_meter_provider(meters.clone());
    Ok(Some(meters))
}

/// A span with what every span of this worker carries, as `app/worker.php` sets it.
fn span(config: &Config, action: &str) -> Span {
    let span = Span::new(action);
    span.set("queue.name", config.queue.name.as_str());
    if let Some(region) = &config.region {
        span.set("region", region.as_str());
    }
    span
}

/// A `worker.*` span is written only when it failed, is not `info`, or is a retry. Every other
/// span, such as `process.start`, is written.
fn sample(span: &Span) -> bool {
    if span.error().is_some() || !span.action().starts_with("worker.") {
        return true;
    }
    span.get("level").as_str() != Some("info") || span.get("message.attempt").to_number() > 1.0
}

/// Stdout plus Sentry when `_APP_LOGGING_CONFIG` holds a valid `sentry://PROJECT_ID:KEY@HOST/` DSN,
/// matching `app/init/span.php`.
fn exporters(config: &Config) -> Vec<Arc<dyn Exporter>> {
    let mut exporters: Vec<Arc<dyn Exporter>> = vec![Arc::new(Stdout::new().sampler(sample))];
    if let Some(sentry) = sentry(config) {
        exporters.push(Arc::new(sentry));
    }
    exporters
}

fn sentry(config: &Config) -> Option<Sentry> {
    let raw = config.logging.as_ref()?.expose();
    match parse_sentry_dsn(raw).and_then(|dsn| Sentry::new(&dsn).map_err(|error| error.to_string())) {
        Ok(mut sentry) => {
            let environment = if config.environment == "production" { "production" } else { "staging" };
            sentry = sentry.environment(environment).release(config.version.clone()).classifier(|key| match key {
                "region" | "project.id" | "project.region" => SentryField::Tag,
                _ => SentryField::Context,
            });
            if let Some(server) = config.service_identifier.as_ref().or(config.hostname.as_ref()) {
                sentry = sentry.server_name(server.clone());
            }
            Some(sentry)
        }
        Err(error) => {
            eprintln!("Invalid _APP_LOGGING_CONFIG, error reporting is disabled: {error}");
            None
        }
    }
}

fn parse_sentry_dsn(raw: &str) -> Result<String, String> {
    let dsn = Dsn::parse(raw).map_err(|error| error.to_string())?;
    if dsn.scheme() != "sentry" {
        return Err("Only the sentry:// scheme is supported".to_string());
    }
    let project = String::from_utf8_lossy(dsn.user().unwrap_or_default());
    let key = String::from_utf8_lossy(dsn.password().unwrap_or_default());
    let host = dsn.host();
    if project.is_empty() || key.is_empty() || host.is_empty() {
        return Err("Invalid Sentry DSN: must include project ID, key, and host".to_string());
    }
    let port = dsn.port().map_or_else(String::new, |port| format!(":{port}"));
    Ok(format!("https://{key}@{host}{port}/{project}"))
}

async fn connect(config: &Config) -> Result<(ClickHouse, Worker), Failure> {
    let clickhouse = ClickHouse::from_dsn(config.database.dsn.expose())
        .map_err(|error| Failure::from_error(&error))?
        // Written at once rather than through ClickHouse's insert buffer: the batch already is the buffer.
        .with_setting("async_insert", "0");
    let worker = Worker::connect(config.queue.dsn.expose(), &config.queue.name)
        .await
        .map_err(|error| Failure::from_error(&error))?;
    Ok((clickhouse, worker))
}

/// Works the queue until `stop`.
async fn run(config: &Config, clickhouse: &ClickHouse, worker: &Worker, stop: impl Future) {
    let versions = RefCell::new(Versions::default());
    let batch = || Inserts {
        config,
        clickhouse,
        versions: &versions,
        held: Vec::new(),
        rows: 0,
        bytes: 0,
        first: false,
        attempt: 1,
    };
    worker
        .run_batch(
            Batches { linger: LINGER, size: MOST_MESSAGES },
            stop,
            |error| span(config, ACTION).finish_with(None, Some(Failure::from_error(&error))),
            batch,
        )
        .await;
}

/// One insert's worth of executions: each message's serialized NDJSON rows, in the order they were
/// added.
struct Inserts<'a> {
    config: &'a Config,
    clickhouse: &'a ClickHouse,
    versions: &'a RefCell<Versions>,
    held: Vec<Vec<u8>>,
    rows: usize,
    bytes: usize,
    /// It holds an execution's first snapshot.
    first: bool,
    /// The latest delivery among its messages: the insert is a retry if any of them is, and the
    /// sampler writes retries.
    attempt: i64,
}

impl Batch for Inserts<'_> {
    /// Takes in a message's rows. One that holds no execution is dead-lettered.
    fn add(&mut self, delivery: &Delivery) -> Result<(), utopia_queue::Failure> {
        let (body, count, first) =
            snapshot::rows(&delivery.envelope.payload, self.config.retention, &mut self.versions.borrow_mut())
                .and_then(|rows| {
                    let first = rows.iter().any(snapshot::is_first);
                    let count = rows.len();
                    let mut body =
                        Format::JSONEachRow.serialize(&rows, None).map_err(|error| error.to_string())?.into_bytes();
                    body.push(b'\n');
                    Ok((body, count, first))
                })
                .map_err(|error| {
                    let refused = span(self.config, ACTION);
                    refused.set("message.id", delivery.envelope.pid.as_str()).set("message.attempt", attempt(delivery));
                    if let Some(project) = delivery.envelope.payload["project"]["$id"].as_str() {
                        refused.set("project.id", project);
                    }
                    refused.finish_with(None, Some(Failure::new("Exception", error)));
                    utopia_queue::Failure::Permanent
                })?;
        self.rows += count;
        self.bytes += body.len();
        self.first |= first;
        self.attempt = self.attempt.max(attempt(delivery));
        self.held.push(body);
        Ok(())
    }

    fn full(&self) -> bool {
        self.first || self.rows >= MOST_ROWS || self.bytes >= MOST_BYTES
    }

    /// Writes every row in one insert. When ClickHouse refused the rows themselves, writes each
    /// message on its own instead, so only the one holding the bad row fails.
    async fn flush(mut self) -> Flushed {
        if self.held.is_empty() {
            return Ok(Vec::new());
        }
        let insert = span(self.config, ACTION);
        insert
            .set("message.count", self.held.len() as i64)
            .set("executions.count", self.rows as i64)
            .set("message.attempt", self.attempt);
        let result = if self.held.len() == 1 {
            let body = self.held.pop().expect("checked non-empty");
            self.clickhouse.insert_json_each_row(TABLE, body).await
        } else {
            let mut body = Vec::with_capacity(self.bytes);
            for chunk in &self.held {
                body.extend_from_slice(chunk);
            }
            self.clickhouse.insert_json_each_row(TABLE, body).await
        };
        insert.finish_with(None, result.as_ref().err().map(span_failure));
        match result {
            Ok(()) => Ok(Vec::new()),
            // A batch of one already is its message on its own.
            Err(error) if !refused(&error) || self.held.is_empty() => Err(outcome(&error)),
            Err(_) => {
                let mut failed = Vec::new();
                for (index, body) in self.held.into_iter().enumerate() {
                    let alone = span(self.config, ACTION);
                    alone.set("message.count", 1).set("message.attempt", self.attempt);
                    let result = self.clickhouse.insert_json_each_row(TABLE, body).await;
                    alone.finish_with(None, result.as_ref().err().map(span_failure));
                    if let Err(error) = result {
                        failed.push((index, outcome(&error)));
                    }
                }
                Ok(failed)
            }
        }
    }
}

/// Which delivery of the message this is, from 1.
fn attempt(delivery: &Delivery) -> i64 {
    delivery.attempts as i64 + 1
}

/// ClickHouse refused the rows themselves (HTTP 400 or a query build failure): the same rows fail
/// however often they are sent.
fn refused(error: &ClickHouseError) -> bool {
    error.is_bad_request() || matches!(error, ClickHouseError::Query(_))
}

fn span_failure(error: &ClickHouseError) -> Failure {
    Failure::new(error.kind(), error.to_string())
}

/// Refused rows are dead-lettered, since no retry changes them. Anything else is retried.
fn outcome(error: &ClickHouseError) -> utopia_queue::Failure {
    if refused(error) { utopia_queue::Failure::Permanent } else { utopia_queue::Failure::Retry }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Instant;

    use async_nats::jetstream::{self, Context, consumer};
    use serde_json::Value;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use utopia_queue::Provision;

    use super::*;

    /// An insert ClickHouse refuses leaves the execution on the queue, the retry it stores
    /// acknowledges it, and a message without an execution is dead-lettered without an insert.
    /// Against a JetStream server: `NATS_URL=nats://localhost:4222 cargo test -- --include-ignored`.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn a_refused_insert_is_retried_not_acknowledged() {
        let (js, queue, worker) = queue("refused", Duration::from_secs(1)).await;
        publish(&js, &queue, execution("e1", "completed")).await;
        publish(&js, &queue, serde_json::json!({"project": {"$id": "p1"}})).await;
        let (clickhouse, inserts) = clickhouse(&[500, 200]).await;
        let config = config();

        // The retry comes back after the consumer's 1 s backoff.
        run(&config, &clickhouse, &worker, until(|| inserts.lock().unwrap().len() == 2)).await;

        assert_eq!(left(&js, &queue).await, (0, 1), "the stored execution is acknowledged, the other dead");
        let inserts = inserts.lock().unwrap().clone();
        assert_eq!(inserts.len(), 2, "the refused insert and its retry");
        for (_, body) in &inserts {
            let row: Value = serde_json::from_str(body.trim_end()).unwrap();
            assert_eq!((&row["projectId"], &row["id"]), (&"p1".into(), &"e1".into()));
        }
        remove(&js, &queue).await;
    }

    /// When ClickHouse refuses a batch's rows, each message is written on its own: the one that
    /// holds the bad row is dead-lettered, and the others are stored and acknowledged.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn a_refused_row_fails_only_its_message() {
        let (js, queue, worker) = queue("split", Duration::from_secs(30)).await;
        publish(&js, &queue, execution("e1", "processing")).await;
        publish(&js, &queue, execution("e2", "processing")).await;
        // The batch, then e1 on its own, then e2 on its own.
        let (clickhouse, inserts) = clickhouse(&[400, 200, 400]).await;
        let config = config();

        run(&config, &clickhouse, &worker, until(|| inserts.lock().unwrap().len() == 3)).await;

        let inserts: Vec<Vec<Value>> = inserts.lock().unwrap().iter().map(|(_, body)| ids(body)).collect();
        assert_eq!(inserts, [vec!["e1", "e2"], vec!["e1"], vec!["e2"]]);
        assert_eq!(left(&js, &queue).await, (0, 1), "only e2 is dead-lettered");
        remove(&js, &queue).await;
    }

    /// Messages that arrive apart, in separate receives, are written in one insert when they fall
    /// in one linger: a pod's inserts a second do not depend on how messages arrive.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn messages_received_apart_are_written_together() {
        let (js, queue, worker) = queue("linger", Duration::from_secs(30)).await;
        let (clickhouse, inserts) = clickhouse(&[200]).await;
        let config = config();

        tokio::join!(run(&config, &clickhouse, &worker, until(|| !inserts.lock().unwrap().is_empty())), async {
            publish(&js, &queue, execution("e1", "processing")).await;
            tokio::time::sleep(LINGER / 2).await;
            publish(&js, &queue, execution("e2", "processing")).await;
        });

        let inserts = inserts.lock().unwrap().clone();
        assert_eq!(inserts.iter().map(|(_, body)| ids(body)).collect::<Vec<_>>(), [vec!["e1", "e2"]]);
        assert_eq!(left(&js, &queue).await, (0, 0));
        remove(&js, &queue).await;
    }

    /// An execution's first snapshot is written without waiting out the linger: the API has
    /// answered the create already, and the execution is not readable until it is stored.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn a_first_snapshot_is_written_at_once() {
        let (js, queue, worker) = queue("first", Duration::from_secs(30)).await;
        let (clickhouse, inserts) = clickhouse(&[200]).await;
        let config = config();
        let mut written = None;

        tokio::join!(run(&config, &clickhouse, &worker, until(|| !inserts.lock().unwrap().is_empty())), async {
            let published = Instant::now();
            publish(&js, &queue, execution("e1", "waiting")).await;
            until(|| !inserts.lock().unwrap().is_empty()).await;
            written = Some(published.elapsed());
        });

        assert!(written.unwrap() < LINGER / 2, "written after {written:?}, not at once");
        assert_eq!(left(&js, &queue).await, (0, 0));
        remove(&js, &queue).await;
    }

    /// The configuration of an install that sets only the required ClickHouse DSN.
    fn config() -> Config {
        let dsn = "http://appwrite:secret@clickhouse:8123/appwrite";
        Config::load(&[&Environment::from_iter([("_APP_CONNECTIONS_DB_USAGE", dsn)])]).unwrap()
    }

    fn execution(id: &str, status: &str) -> Value {
        serde_json::json!({"project": {"$id": "p1"}, "execution": {"$id": id, "status": status}})
    }

    fn ids(body: &str) -> Vec<Value> {
        body.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()["id"].clone()).collect()
    }

    /// Until `done` holds, checking every 20 ms, for at most 10 s.
    async fn until(done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Messages still to deliver or awaiting an acknowledgement, and those dead-lettered.
    async fn left(js: &Context, queue: &str) -> (u64, u64) {
        let stream = format!("Q_{}", queue.to_uppercase());
        let mut worker: consumer::PullConsumer = js.get_consumer_from_stream("worker", &stream).await.unwrap();
        let info = worker.info().await.unwrap();
        let dead = js.get_stream(format!("{stream}_DEAD")).await.unwrap().cached_info().state.messages;
        (info.num_pending + info.num_ack_pending as u64, dead)
    }

    /// A fresh queue, provisioned by its worker, whose retries come back after `ack_wait`.
    async fn queue(name: &str, ack_wait: Duration) -> (Context, String, Worker) {
        let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").unwrap()).await.unwrap());
        let queue = format!("test-executions-{name}-{}", std::process::id());
        let stream = format!("Q_{}", queue.to_uppercase());
        let _ = js.delete_stream(&stream).await;
        let _ = js.delete_stream(format!("{stream}_DEAD")).await;
        let provision = Provision { ack_wait, max_deliver: 3, backoff: Some(vec![ack_wait]), ..Default::default() };
        let worker = Worker::join(js.clone(), &queue, &provision).await.unwrap();
        (js, queue, worker)
    }

    /// Deletes the queue's streams.
    async fn remove(js: &Context, queue: &str) {
        let stream = format!("Q_{}", queue.to_uppercase());
        js.delete_stream(&stream).await.unwrap();
        js.delete_stream(format!("{stream}_DEAD")).await.unwrap();
    }

    /// Publishes `payload` in the envelope `Broker\Nats` writes.
    async fn publish(js: &Context, queue: &str, payload: Value) {
        let message = serde_json::json!({"pid": "1", "queue": queue, "timestamp": 0, "payload": payload});
        js.publish(format!("q.{queue}.normal"), message.to_string().into()).await.unwrap().await.unwrap();
    }

    /// A ClickHouse that answers each insert with the next of `statuses`. Each insert is recorded
    /// as its request target and body.
    async fn clickhouse(statuses: &[u16]) -> (ClickHouse, Arc<Mutex<Vec<(String, String)>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let inserts = Arc::new(Mutex::new(Vec::new()));
        let (statuses, seen) = (statuses.to_vec(), inserts.clone());
        tokio::spawn(async move {
            for status in statuses {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                let body = loop {
                    let read = socket.read(&mut buffer).await.unwrap();
                    request.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&request).into_owned();
                    let Some(end) = text.find("\r\n\r\n") else {
                        continue;
                    };
                    let length: usize = text[..end]
                        .lines()
                        .find_map(|line| {
                            let line = line.to_ascii_lowercase();
                            line.strip_prefix("content-length:").map(|value| value.trim().parse().unwrap())
                        })
                        .unwrap_or(0);
                    if text.len() >= end + 4 + length {
                        let target = text.split(' ').nth(1).unwrap_or_default().to_string();
                        break (target, text[end + 4..end + 4 + length].to_string());
                    }
                };
                seen.lock().unwrap().push(body);
                let response = format!("HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        let dsn = format!("http://appwrite:secret@127.0.0.1:{port}/appwrite");
        (ClickHouse::from_dsn(&dsn).unwrap(), inserts)
    }

    #[test]
    fn worker_spans_sample_errors_non_info_and_retries_only() {
        let ok = Span::new(ACTION);
        ok.set("level", "info").set("message.attempt", 1).set("span.duration", 60.0);
        assert!(!sample(&ok));

        let retry = Span::new(ACTION);
        retry.set("level", "info").set("message.attempt", 2);
        assert!(sample(&retry));

        let warn = Span::new(ACTION);
        warn.set("level", "warn").set("message.attempt", 1);
        assert!(sample(&warn));

        let failed = Span::new(ACTION);
        failed.set("level", "info").set_error(Failure::new("Error", "boom"));
        assert!(sample(&failed));

        let start = Span::new("process.start");
        start.set("level", "info");
        assert!(sample(&start));
    }

    #[tokio::test]
    async fn single_message_flush_sends_without_splitting_on_bad_request() {
        let config = config();
        let versions = RefCell::new(Versions::default());
        let chunk = |id: &str| {
            let rows = snapshot::rows(&execution(id, "waiting"), config.retention, &mut versions.borrow_mut()).unwrap();
            let mut body = Format::JSONEachRow.serialize(&rows, None).unwrap().into_bytes();
            body.push(b'\n');
            body
        };

        let (ch, inserts) = clickhouse(&[200]).await;
        let body = chunk("e1");
        let batch = Inserts {
            config: &config,
            clickhouse: &ch,
            versions: &versions,
            bytes: body.len(),
            held: vec![body],
            rows: 1,
            first: true,
            attempt: 1,
        };
        assert_eq!(batch.flush().await, Ok(Vec::new()));
        let seen = inserts.lock().unwrap().clone();
        assert_eq!(seen.len(), 1);
        assert_eq!(ids(&seen[0].1), [Value::from("e1")]);

        let (ch, inserts) = clickhouse(&[400]).await;
        let body = chunk("e2");
        let batch = Inserts {
            config: &config,
            clickhouse: &ch,
            versions: &versions,
            bytes: body.len(),
            held: vec![body],
            rows: 1,
            first: true,
            attempt: 1,
        };
        assert_eq!(batch.flush().await, Err(utopia_queue::Failure::Permanent));
        assert_eq!(inserts.lock().unwrap().len(), 1, "a single-message batch is not retried per-message");
    }

    #[tokio::test]
    async fn multi_message_flush_splits_pre_serialized_chunks_on_bad_request() {
        let config = config();
        let versions = RefCell::new(Versions::default());
        let chunk = |id: &str| {
            let rows =
                snapshot::rows(&execution(id, "processing"), config.retention, &mut versions.borrow_mut()).unwrap();
            let mut body = Format::JSONEachRow.serialize(&rows, None).unwrap().into_bytes();
            body.push(b'\n');
            body
        };

        let (ch, inserts) = clickhouse(&[400, 200, 400]).await;
        let first = chunk("e1");
        let second = chunk("e2");
        let batch = Inserts {
            config: &config,
            clickhouse: &ch,
            versions: &versions,
            bytes: first.len() + second.len(),
            held: vec![first, second],
            rows: 2,
            first: false,
            attempt: 1,
        };

        let failed = batch.flush().await.unwrap();
        assert_eq!(failed, vec![(1, utopia_queue::Failure::Permanent)]);
        let bodies: Vec<Vec<Value>> = inserts.lock().unwrap().iter().map(|(_, body)| ids(body)).collect();
        assert_eq!(bodies, [vec!["e1", "e2"], vec!["e1"], vec!["e2"]]);
    }

    #[test]
    fn sentry_exporter_converts_appwrite_dsn_and_tags_errors() {
        let dsn = "http://appwrite:secret@clickhouse:8123/appwrite";
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_CONNECTIONS_DB_EXECUTIONS", dsn),
            ("_APP_LOGGING_CONFIG", "sentry://42:pub_key@o0.ingest.sentry.io/"),
            ("_APP_ENV", "production"),
            ("_APP_VERSION", "1.53.219"),
            ("_APP_REGION", "fra"),
            ("HOSTNAME", "worker-executions-abc"),
        ])])
        .unwrap();

        let sentry = sentry(&config).expect("valid sentry:// DSN enables Sentry");
        let failed = span(&config, ACTION);
        failed.set("project.id", "p1");
        failed.finish_with(None, Some(Failure::new("ClickHouse", "HTTP 500: overloaded")));

        let request = sentry.request(&failed).expect("error span builds a Sentry envelope");
        assert_eq!(request.url, "https://o0.ingest.sentry.io/api/42/envelope/");
        assert!(request.headers.iter().any(|(k, v)| *k == "X-Sentry-Auth" && v.contains("sentry_key=pub_key")));
        let body = String::from_utf8(request.body).unwrap();
        let event: Value = serde_json::from_str(body.lines().nth(2).unwrap()).unwrap();
        assert_eq!(event["environment"], "production");
        assert_eq!(event["release"], "1.53.219");
        assert_eq!(event["server_name"], "worker-executions-abc");
        assert_eq!(event["transaction"], ACTION);
        assert_eq!(event["tags"]["region"], "fra");
        assert_eq!(event["tags"]["project.id"], "p1");
        assert_eq!(event["contexts"]["custom"]["queue.name"], "v1-executions");
    }

    #[test]
    fn invalid_logging_config_disables_sentry_instead_of_failing() {
        let dsn = "http://appwrite:secret@clickhouse:8123/appwrite";
        for bad in ["https://key@sentry.io/42", "sentry://onlyhost", "sentry://42@sentry.io/"] {
            let config = Config::load(&[&Environment::from_iter([
                ("_APP_CONNECTIONS_DB_EXECUTIONS", dsn),
                ("_APP_LOGGING_CONFIG", bad),
            ])])
            .unwrap();
            assert!(sentry(&config).is_none(), "{bad}");
        }
    }
}
