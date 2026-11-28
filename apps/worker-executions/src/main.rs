//! The executions queue's worker: writes function and site execution snapshots to ClickHouse.
//!
//! It takes the place of the PHP `executions` worker on a queue served by NATS JetStream, which is
//! the only broker utopia-queue's Rust worker reads. Both can consume the queue at once.
//!
//! Each message is an execution, a batch of them, or a cancelled execution's delete. Messages are
//! collected into batches, each written in one insert at most LINGER after its first message, so
//! a pod makes about two inserts a second, the bound ClickHouse's insert buffer gives the PHP
//! worker. A batch is written at once when it holds MOST_ROWS rows or MOST_BYTES of documents, or
//! an execution's first snapshot (`waiting` or `scheduled`): the API answers the create before it
//! is written. A message is acknowledged once ClickHouse has stored it, so a killed worker loses
//! nothing.
//!
//! An insert that fails is retried on the queue's backoff, unless ClickHouse refused the rows
//! themselves: then each message is written on its own, so only the one that holds the bad row
//! fails, and it is dead-lettered, since a retry cannot change its rows. A message that holds no
//! execution is dead-lettered at once for the same reason.
//!
//! Configuration, as the PHP worker reads it:
//! - `_APP_CONNECTIONS_QUEUE_EXECUTIONS`: the queue's `nats://` DSN.
//! - `_APP_EXECUTIONS_QUEUE_NAME`: the queue, `v1-executions` by default.
//! - `_APP_CONNECTIONS_DB_EXECUTIONS`, else `_APP_CONNECTIONS_DB_USAGE`: the ClickHouse DSN,
//!   `http://user:password@host:port/database[?secure=true]`.
//! - `_APP_MAINTENANCE_RETENTION_EXECUTION`: seconds a snapshot is kept, 14 days by default.
//! - `_APP_TELEMETRY_ENDPOINT_METRICS`: where the queue's metrics are exported, if anywhere.
//!
//! Spans go to stdout through utopia-span: one `worker.executions` span per insert, written only
//! when it failed, was a retry or was slow, as `app/init/span.php` samples the PHP workers'.

mod snapshot;

use std::cell::RefCell;
use std::error::Error;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use futures_util::FutureExt;
use opentelemetry::KeyValue;
use opentelemetry_otlp::{MetricExporter, WithExportConfig};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use php_std::encoding::rawurlencode;
use reqwest::StatusCode;
use tokio::signal::unix::{SignalKind, signal};
use utopia_dsn::Dsn;
use utopia_query::Value;
use utopia_query::builder::{ClickHouse as Builder, Format};
use utopia_queue::{Batch, Consume, Delivery, Flushed, Worker, batched};
use utopia_span::{Failure, Span, Stdout};

use crate::snapshot::{Row, Versions};

/// `Store::TABLE`.
const TABLE: &str = "executions";
/// How long a batch waits for more messages after its first: the window the PHP worker's
/// ClickHouse insert buffer (`_APP_EXECUTIONS_INSERT_BUFFER`) holds snapshots for.
const LINGER: Duration = Duration::from_millis(500);
/// Messages held at once, open and written batches together. The consumer's maxAckPending caps
/// them further.
const IN_FLIGHT: usize = 5_000;
/// A batch with this many rows is written without waiting out its linger: half of what is held,
/// so the next batch fills while one is written.
const MOST_ROWS: usize = IN_FLIGHT / 2;
/// Nor one with this many bytes of documents, which carry an execution's logs and errors.
const MOST_BYTES: usize = 16 << 20;
/// The PHP store's HTTP timeout is 3 s per connection; a batch gets longer.
const INSERT_TIMEOUT: Duration = Duration::from_secs(30);
/// How long an idle ClickHouse connection is kept for reuse. Under the server's keep-alive
/// timeout, so an insert is never sent on a connection ClickHouse has just closed.
const IDLE: Duration = Duration::from_secs(5);
/// The span of an insert, as `app/worker.php` names the PHP worker's.
const ACTION: &str = "worker.executions";

fn main() -> ExitCode {
    Span::set_exporters(vec![Arc::new(Stdout::new().sampler(sample))]);
    let start = span("process.start");
    // reqwest is built without a provider of its own, for ClickHouse and the metrics exporter.
    let _ = rustls::crypto::ring::default_provider().install_default();
    // Outside the runtime: the exporter's blocking HTTP client runs its own.
    let meters = match meters() {
        Ok(meters) => meters,
        Err(error) => {
            start.finish_with(None, Some(Failure::new("process.start", error)));
            return ExitCode::FAILURE;
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            start.finish_with(None, Some(Failure::new("process.start", error.to_string())));
            return ExitCode::FAILURE;
        }
    };
    let code = runtime.block_on(async {
        match connect().await {
            Ok((clickhouse, worker, mut terminate)) => {
                start.finish();
                // Shared, so a stop that came during a run that failed still stops the next one.
                let stop = async move {
                    tokio::select! {
                        _ = terminate.recv() => {}
                        _ = tokio::signal::ctrl_c() => {}
                    }
                }
                .shared();
                // A receive that fails ends a run once its calls are settled. The client
                // reconnects by itself; the pause only keeps a dead server from spinning.
                while let Err(error) = run(&clickhouse, &worker, stop.clone()).await {
                    span(ACTION).finish_with(None, Some(Failure::new("utopia_queue::Error", cause(&error))));
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                span("process.stop").finish();
                ExitCode::SUCCESS
            }
            Err(error) => {
                start.finish_with(None, Some(Failure::new("process.start", error)));
                ExitCode::FAILURE
            }
        }
    });
    drop(runtime);
    // Exports what was recorded since the last minute's export.
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    code
}

/// The meter provider utopia-queue records into, exporting as the PHP workers' telemetry does
/// (`app/worker.php`): OTLP over HTTP once a minute, as service `executions` in namespace `cloud`.
/// Without `_APP_TELEMETRY_ENDPOINT_METRICS` nothing is installed and the metrics are no-ops.
fn meters() -> Result<Option<SdkMeterProvider>, String> {
    let Ok(endpoint) = env("_APP_TELEMETRY_ENDPOINT_METRICS") else {
        return Ok(None);
    };
    let exporter =
        MetricExporter::builder().with_http().with_endpoint(endpoint).build().map_err(|error| cause(&error))?;
    let mut resource = Resource::builder_empty()
        .with_service_name("executions")
        .with_attribute(KeyValue::new("service.namespace", "cloud"));
    if let Ok(host) = std::env::var("HOSTNAME") {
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
fn span(action: &str) -> Span {
    let span = Span::new(action);
    span.set("queue.name", queue());
    if let Ok(region) = std::env::var("_APP_REGION") {
        span.set("region", region);
    }
    span
}

/// `app/init/span.php`'s sampler: a `worker.*` span is written only when it failed, is not
/// `info`, is a retry or was slow. Every other span, such as `process.start`, is written.
fn sample(span: &Span) -> bool {
    if span.error().is_some() || !span.action().starts_with("worker.") {
        return true;
    }
    let slow =
        std::env::var("_APP_SLOW_REQUEST_THRESHOLD_SECONDS").ok().and_then(|value| value.parse().ok()).unwrap_or(15.0);
    span.get("level").as_str() != Some("info")
        || span.get("message.attempt").to_number() > 1.0
        || span.get("span.duration").to_number() > slow
}

/// An error and every error that caused it: reqwest's own message never says why a request failed.
fn cause(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        text = format!("{text}: {error}");
        source = error.source();
    }
    text
}

fn queue() -> String {
    env("_APP_EXECUTIONS_QUEUE_NAME").unwrap_or_else(|_| "v1-executions".to_string())
}

async fn connect() -> Result<(ClickHouse, Worker, tokio::signal::unix::Signal), String> {
    let dsn =
        env("_APP_CONNECTIONS_DB_EXECUTIONS").or_else(|_| env("_APP_CONNECTIONS_DB_USAGE")).unwrap_or_else(|_| {
            let password = env("_APP_USAGE_PASS").unwrap_or_else(|_| "appwrite".to_string());
            format!("http://appwrite:{}@clickhouse:8123/appwrite", rawurlencode(password.as_bytes()))
        });
    let clickhouse = ClickHouse::from_dsn(&dsn)?;
    let worker =
        Worker::connect(&env("_APP_CONNECTIONS_QUEUE_EXECUTIONS")?, &queue()).await.map_err(|error| cause(&error))?;
    let terminate = signal(SignalKind::terminate()).map_err(|error| error.to_string())?;
    Ok((clickhouse, worker, terminate))
}

/// Works the queue until `stop`.
async fn run(clickhouse: &ClickHouse, worker: &Worker, stop: impl Future) -> utopia_queue::Result<()> {
    let retention =
        env("_APP_MAINTENANCE_RETENTION_EXECUTION").ok().and_then(|value| value.parse().ok()).unwrap_or(1_209_600);
    let versions = RefCell::new(Versions::default());
    let batch = || Inserts {
        clickhouse,
        retention,
        versions: &versions,
        held: Vec::new(),
        rows: 0,
        bytes: 0,
        first: false,
        attempt: 1,
    };
    // No prefetch: a call only waits for its batch, so the calls themselves are the buffer.
    worker.consume(Consume { concurrency: IN_FLIGHT, prefetch: 0 }, stop, batched(LINGER, batch)).await
}

/// One insert's worth of executions: each message's rows, in the order they were added.
struct Inserts<'a> {
    clickhouse: &'a ClickHouse,
    retention: i64,
    versions: &'a RefCell<Versions>,
    held: Vec<Vec<Row>>,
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
        let rows = snapshot::rows(&delivery.envelope.payload, self.retention, &mut self.versions.borrow_mut())
            .map_err(|error| {
                let refused = span(ACTION);
                refused.set("message.id", delivery.envelope.pid.as_str()).set("message.attempt", attempt(delivery));
                if let Some(project) = delivery.envelope.payload["project"]["$id"].as_str() {
                    refused.set("project.id", project);
                }
                refused.finish_with(None, Some(Failure::new("Exception", error)));
                utopia_queue::Failure::Permanent
            })?;
        self.rows += rows.len();
        self.bytes += rows.iter().map(snapshot::size).sum::<usize>();
        self.first |= rows.iter().any(snapshot::is_first);
        self.attempt = self.attempt.max(attempt(delivery));
        self.held.push(rows);
        Ok(())
    }

    fn full(&self) -> bool {
        self.first || self.rows >= MOST_ROWS || self.bytes >= MOST_BYTES
    }

    /// Writes every row in one insert. When ClickHouse refused the rows themselves, writes each
    /// message on its own instead, so only the one holding the bad row fails.
    async fn flush(self) -> Flushed {
        let insert = span(ACTION);
        insert
            .set("message.count", self.held.len() as i64)
            .set("executions.count", self.rows as i64)
            .set("message.attempt", self.attempt);
        let result = self.clickhouse.insert(self.held.iter().flatten().cloned()).await;
        insert.finish_with(None, result.as_ref().err().map(InsertFailure::span));
        match result {
            Ok(()) => Ok(Vec::new()),
            // A batch of one already is its message on its own.
            Err(failure) if !failure.refused || self.held.len() == 1 => Err(failure.outcome()),
            Err(_) => {
                let mut failed = Vec::new();
                for (index, rows) in self.held.into_iter().enumerate() {
                    let alone = span(ACTION);
                    alone.set("message.count", 1).set("message.attempt", self.attempt);
                    let result = self.clickhouse.insert(rows).await;
                    alone.finish_with(None, result.as_ref().err().map(InsertFailure::span));
                    if let Err(failure) = result {
                        failed.push((index, failure.outcome()));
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

fn env(name: &str) -> Result<String, String> {
    std::env::var(name).ok().filter(|value| !value.is_empty()).ok_or_else(|| format!("Missing {name}"))
}

/// Why an insert failed, with its type for the span's `error.type`.
struct InsertFailure {
    kind: &'static str,
    message: String,
    /// ClickHouse refused the rows themselves (HTTP 400): the same rows fail however often
    /// they are sent.
    refused: bool,
}

impl InsertFailure {
    fn new(kind: &'static str, message: String) -> Self {
        Self { kind, message, refused: false }
    }

    fn span(&self) -> Failure {
        Failure::new(self.kind, self.message.clone())
    }

    /// Refused rows are dead-lettered, since no retry changes them. Anything else is retried.
    fn outcome(&self) -> utopia_queue::Failure {
        if self.refused { utopia_queue::Failure::Permanent } else { utopia_queue::Failure::Retry }
    }
}

struct ClickHouse {
    http: reqwest::Client,
    url: String,
    user: String,
    password: String,
    database: String,
}

impl ClickHouse {
    /// What `Store::connect()` reads from the same DSN: the scheme is ignored, and `secure=true`
    /// means https.
    fn from_dsn(dsn: &str) -> Result<Self, String> {
        let dsn = Dsn::parse(dsn).map_err(|error| format!("Invalid execution ClickHouse DSN: {error}"))?;
        let text = |value: Option<&[u8]>| String::from_utf8_lossy(value.unwrap_or_default()).into_owned();
        let secure = dsn.param("secure").ok().flatten().is_some_and(|value| value.eq_ignore_ascii_case(b"true"));
        let database = match text(Some(dsn.path())).trim_start_matches('/') {
            "" => "default".to_string(),
            database => database.to_string(),
        };
        // `Store::identifier()`: /^[A-Za-z_][A-Za-z0-9_]*$/.
        if database.starts_with(|first: char| first.is_ascii_digit())
            || !database.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err(format!("Invalid ClickHouse identifier: {database}"));
        }
        // ClickHouse over https: reqwest is built without a provider of its own.
        let _ = rustls::crypto::ring::default_provider().install_default();

        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(INSERT_TIMEOUT)
                .pool_idle_timeout(IDLE)
                .build()
                .map_err(|error| cause(&error))?,
            url: format!("{}://{}:{}/", if secure { "https" } else { "http" }, dsn.host(), dsn.port().unwrap_or(8123)),
            user: match text(dsn.user()) {
                user if user.is_empty() => "default".to_string(),
                user => user,
            },
            password: text(dsn.password()),
            database,
        })
    }

    /// One `INSERT … FORMAT JSONEachRow` of every row, its columns the rows' keys, written at
    /// once rather than through ClickHouse's insert buffer: the batch already is the buffer.
    /// PHP: `Store::insertRows()`.
    async fn insert(&self, rows: impl IntoIterator<Item = Row>) -> Result<(), InsertFailure> {
        let insert = Builder::new()
            .from(format!("{}.{TABLE}", self.database), "")
            .bulk_insert(Format::JSONEachRow, rows.into_iter().map(Value::Array), Vec::new())
            .map_err(|error| InsertFailure {
                refused: true,
                ..InsertFailure::new("utopia_query::Error", error.to_string())
            })?;
        let response = self
            .http
            .post(&self.url)
            .query(&[("query", insert.query.as_str()), ("async_insert", "0")])
            .header("Content-Type", "application/x-ndjson")
            .header("X-ClickHouse-Database", &self.database)
            .header("X-ClickHouse-User", &self.user)
            .header("X-ClickHouse-Key", &self.password)
            .body(insert.body.unwrap_or_default())
            .send()
            .await
            .map_err(|error| InsertFailure::new("reqwest::Error", cause(&error)))?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        Err(InsertFailure {
            refused: status == StatusCode::BAD_REQUEST,
            ..InsertFailure::new("ClickHouse", format!("HTTP {status}: {}", response.text().await.unwrap_or_default()))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Instant;

    use async_nats::jetstream::{self, Context, consumer, stream};
    use serde_json::Value;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    /// An insert ClickHouse refuses leaves the execution on the queue, the retry it stores
    /// acknowledges it, and a message without an execution is dead-lettered without an insert.
    /// Against a JetStream server: `NATS_URL=nats://localhost:4222 cargo test -- --include-ignored`.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn a_refused_insert_is_retried_not_acknowledged() {
        let (js, queue, stream) = queue("refused", Duration::from_secs(1)).await;
        publish(&js, &queue, execution("e1", "completed")).await;
        publish(&js, &queue, serde_json::json!({"project": {"$id": "p1"}})).await;
        let (clickhouse, inserts) = clickhouse(&[500, 200]).await;
        let worker = Worker::join(js.clone(), &queue).await.unwrap();

        // The retry comes back after the consumer's 1 s backoff.
        run(&clickhouse, &worker, until(|| inserts.lock().unwrap().len() == 2)).await.unwrap();

        assert_eq!(left(&stream, &queue).await, (0, 1), "the stored execution is acknowledged, the other dead");
        let inserts = inserts.lock().unwrap().clone();
        assert_eq!(inserts.len(), 2, "the refused insert and its retry");
        for (_, body) in &inserts {
            let row: Value = serde_json::from_str(body.trim_end()).unwrap();
            assert_eq!((&row["projectId"], &row["id"]), (&"p1".into(), &"e1".into()));
        }
        js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
    }

    /// When ClickHouse refuses a batch's rows, each message is written on its own: the one that
    /// holds the bad row is dead-lettered, and the others are stored and acknowledged.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn a_refused_row_fails_only_its_message() {
        let (js, queue, stream) = queue("split", Duration::from_secs(30)).await;
        publish(&js, &queue, execution("e1", "processing")).await;
        publish(&js, &queue, execution("e2", "processing")).await;
        // The batch, then e1 on its own, then e2 on its own.
        let (clickhouse, inserts) = clickhouse(&[400, 200, 400]).await;
        let worker = Worker::join(js.clone(), &queue).await.unwrap();

        run(&clickhouse, &worker, until(|| inserts.lock().unwrap().len() == 3)).await.unwrap();

        let inserts: Vec<Vec<Value>> = inserts.lock().unwrap().iter().map(|(_, body)| ids(body)).collect();
        assert_eq!(inserts, [vec!["e1", "e2"], vec!["e1"], vec!["e2"]]);
        assert_eq!(left(&stream, &queue).await, (0, 1), "only e2 is dead-lettered");
        js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
    }

    /// Messages that arrive apart, in separate receives, are written in one insert when they fall
    /// in one linger: a pod's inserts a second do not depend on how messages arrive.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn messages_received_apart_are_written_together() {
        let (js, queue, stream) = queue("linger", Duration::from_secs(30)).await;
        let (clickhouse, inserts) = clickhouse(&[200]).await;
        let worker = Worker::join(js.clone(), &queue).await.unwrap();

        tokio::join!(run(&clickhouse, &worker, until(|| !inserts.lock().unwrap().is_empty())), async {
            publish(&js, &queue, execution("e1", "processing")).await;
            tokio::time::sleep(LINGER / 2).await;
            publish(&js, &queue, execution("e2", "processing")).await;
        })
        .0
        .unwrap();

        let inserts = inserts.lock().unwrap().clone();
        assert_eq!(inserts.iter().map(|(_, body)| ids(body)).collect::<Vec<_>>(), [vec!["e1", "e2"]]);
        assert_eq!(left(&stream, &queue).await, (0, 0));
        js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
    }

    /// An execution's first snapshot is written without waiting out the linger: the API has
    /// answered the create already, and the execution is not readable until it is stored.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn a_first_snapshot_is_written_at_once() {
        let (js, queue, stream) = queue("first", Duration::from_secs(30)).await;
        let (clickhouse, inserts) = clickhouse(&[200]).await;
        let worker = Worker::join(js.clone(), &queue).await.unwrap();
        let mut written = None;

        tokio::join!(run(&clickhouse, &worker, until(|| !inserts.lock().unwrap().is_empty())), async {
            let published = Instant::now();
            publish(&js, &queue, execution("e1", "waiting")).await;
            until(|| !inserts.lock().unwrap().is_empty()).await;
            written = Some(published.elapsed());
        })
        .0
        .unwrap();

        assert!(written.unwrap() < LINGER / 2, "written after {written:?}, not at once");
        assert_eq!(left(&stream, &queue).await, (0, 0));
        js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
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
    async fn left(stream: &stream::Stream, queue: &str) -> (u64, u64) {
        let mut worker: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
        let info = worker.info().await.unwrap();
        let mut dead: consumer::PullConsumer = stream
            .create_consumer(consumer::pull::Config {
                filter_subject: format!("q.{queue}.dead.>"),
                ..Default::default()
            })
            .await
            .unwrap();
        (info.num_pending + info.num_ack_pending as u64, dead.info().await.unwrap().num_pending)
    }

    /// A queue as `Broker\Nats` provisions it, whose retries come back after `ack_wait`.
    async fn queue(name: &str, ack_wait: Duration) -> (Context, String, stream::Stream) {
        let js = jetstream::new(async_nats::connect(std::env::var("NATS_URL").unwrap()).await.unwrap());
        let queue = format!("test-executions-{name}-{}", std::process::id());
        let subject = format!("q.{queue}");
        let stream = js
            .create_stream(stream::Config {
                name: format!("Q_{}", queue.to_uppercase()),
                subjects: vec![subject.clone(), format!("q.{queue}.dead.>")],
                ..Default::default()
            })
            .await
            .unwrap();
        stream
            .create_consumer(consumer::pull::Config {
                durable_name: Some("worker".to_string()),
                filter_subject: subject,
                ack_policy: consumer::AckPolicy::Explicit,
                max_deliver: 3,
                // Also the first delivery's ack wait.
                backoff: vec![ack_wait],
                ..Default::default()
            })
            .await
            .unwrap();
        (js, queue, stream)
    }

    /// Publishes `payload` in the envelope `Broker\Nats` writes.
    async fn publish(js: &Context, queue: &str, payload: Value) {
        let message = serde_json::json!({"pid": "1", "queue": queue, "timestamp": 0, "payload": payload});
        js.publish(format!("q.{queue}"), message.to_string().into()).await.unwrap().await.unwrap();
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
}
