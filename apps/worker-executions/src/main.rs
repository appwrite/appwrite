//! The executions queue's worker: writes function and site execution snapshots to ClickHouse.
//!
//! It takes the place of the PHP `executions` worker on a queue served by NATS JetStream, which is
//! the only broker utopia-queue's Rust worker reads. Both can consume the queue at once.
//!
//! Each message is an execution, a batch of them, or a cancelled execution's delete. The worker
//! keeps receiving for WINDOW after the first message of a batch, then writes everything it holds
//! in one insert and acknowledges it once ClickHouse has stored it. A pod so makes at most two
//! inserts a second, the bound ClickHouse's insert buffer (`_APP_EXECUTIONS_INSERT_BUFFER`) gave
//! the PHP worker, unless a batch fills first. The exception is an execution's first snapshot
//! (`waiting` or `scheduled`): the API answers the create before it is written, so its batch is
//! written at once, as the PHP store writes it past the buffer.
//!
//! Nothing is acknowledged before it is stored, so a killed worker loses nothing. An insert that
//! fails is retried on the queue's backoff, unless ClickHouse refused the rows themselves: then
//! each message is written on its own, so only the one that holds the bad row fails, and it is
//! dead-lettered, since a retry cannot change its rows. A message that holds no execution is
//! dead-lettered at once for the same reason.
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

use std::error::Error;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use opentelemetry::KeyValue;
use opentelemetry_otlp::{MetricExporter, WithExportConfig};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use php_std::encoding::rawurlencode;
use reqwest::StatusCode;
use tokio::signal::unix::{Signal, SignalKind, signal};
use utopia_dsn::Dsn;
use utopia_query::Value;
use utopia_query::builder::{ClickHouse as Builder, Format};
use utopia_queue::{Delivery, Worker};
use utopia_span::{Failure, Level, Span, Stdout};

use crate::snapshot::{Row, Versions};

/// `Store::TABLE`.
const TABLE: &str = "executions";
/// How long a batch keeps receiving after its first message: the window the PHP worker's
/// ClickHouse insert buffer held snapshots for. Messages wait unextended through it, so the
/// worker refuses to start on a queue whose ack wait is under ten of them.
const WINDOW: Duration = Duration::from_millis(500);
/// Most rows in one insert: a batch this full is written before its window ends. The consumer's
/// maxAckPending caps a batch's messages further.
const MOST: usize = 5_000;
/// Most bytes of documents in one insert: a document carries an execution's logs and errors.
const MOST_BYTES: usize = 16 << 20;
/// How long a receive waits for the first message of a batch.
const WAIT: Duration = Duration::from_secs(5);
/// The shortest a receive waits, so one at the end of a window still asks the server.
const LEAST_WAIT: Duration = Duration::from_millis(10);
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
                // A stop is noticed between receives, at most WAIT later, and the batch in hand is
                // written and settled first. Racing it against a receive would drop messages the
                // receive had already pulled, which the queue then redelivers after its ack wait.
                let stopping = Arc::new(AtomicBool::new(false));
                let stop = stopping.clone();
                tokio::spawn(async move {
                    tokio::select! {
                        _ = terminate.recv() => {}
                        _ = tokio::signal::ctrl_c() => {}
                    }
                    stop.store(true, Ordering::Relaxed);
                });
                run(&clickhouse, &worker, &stopping, WINDOW).await;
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

async fn connect() -> Result<(ClickHouse, Worker, Signal), String> {
    let dsn =
        env("_APP_CONNECTIONS_DB_EXECUTIONS").or_else(|_| env("_APP_CONNECTIONS_DB_USAGE")).unwrap_or_else(|_| {
            let password = env("_APP_USAGE_PASS").unwrap_or_else(|_| "appwrite".to_string());
            format!("http://appwrite:{}@clickhouse:8123/appwrite", rawurlencode(password.as_bytes()))
        });
    let clickhouse = ClickHouse::from_dsn(&dsn)?;
    let worker =
        Worker::connect(&env("_APP_CONNECTIONS_QUEUE_EXECUTIONS")?, &queue()).await.map_err(|error| cause(&error))?;
    if worker.ack_wait() < WINDOW * 10 {
        return Err(format!(
            "The queue's ack wait ({:?}) is too short for a {WINDOW:?} batch window: its messages would come back \
             while they wait",
            worker.ack_wait()
        ));
    }
    let terminate = signal(SignalKind::terminate()).map_err(|error| error.to_string())?;
    Ok((clickhouse, worker, terminate))
}

/// The messages a batch holds, each with the rows it writes.
#[derive(Default)]
struct Batch {
    held: Vec<(Delivery, Vec<Row>)>,
    rows: usize,
    bytes: usize,
    /// When the batch is written: a window after its first message, or at once for a first
    /// snapshot.
    due: Option<Instant>,
}

/// Works the queue until `stopping`, writing a batch each `window`.
async fn run(clickhouse: &ClickHouse, worker: &Worker, stopping: &AtomicBool, window: Duration) {
    let retention =
        env("_APP_MAINTENANCE_RETENTION_EXECUTION").ok().and_then(|value| value.parse().ok()).unwrap_or(1_209_600);
    let mut versions = Versions::default();
    let mut batch = Batch::default();
    loop {
        let stop = stopping.load(Ordering::Relaxed);
        let left = batch.due.map(|due| due.saturating_duration_since(Instant::now()));
        let full = batch.rows >= MOST || batch.bytes >= MOST_BYTES;
        if !batch.held.is_empty() && (stop || full || left == Some(Duration::ZERO)) {
            write(worker, clickhouse, std::mem::take(&mut batch)).await;
            continue;
        }
        if stop {
            return;
        }
        let wait = left.map_or(WAIT, |left| left.max(LEAST_WAIT));
        match worker.receive(MOST.saturating_sub(batch.rows).max(1), wait).await {
            Ok(deliveries) => take(worker, &mut batch, deliveries, retention, &mut versions, window).await,
            // The client reconnects by itself; this only keeps a dead server from spinning.
            Err(error) => {
                span(ACTION).finish_with(None, Some(Failure::new("utopia_queue::Error", cause(&error))));
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}

/// Adds the rows of `deliveries` to the batch, and dead-letters a message that has none.
async fn take(
    worker: &Worker,
    batch: &mut Batch,
    deliveries: Vec<Delivery>,
    retention: i64,
    versions: &mut Versions,
    window: Duration,
) {
    for delivery in deliveries {
        match snapshot::rows(&delivery.envelope.payload, retention, versions) {
            Ok(rows) => {
                let now = Instant::now();
                let due = if rows.iter().any(snapshot::is_first) { now } else { now + window };
                batch.due = Some(batch.due.map_or(due, |at| at.min(due)));
                batch.rows += rows.len();
                batch.bytes += rows.iter().map(snapshot::size).sum::<usize>();
                batch.held.push((delivery, rows));
            }
            Err(error) => {
                let refused = span(ACTION);
                refused.set("message.id", delivery.envelope.pid.as_str()).set("message.attempt", attempt(&delivery));
                if let Some(project) = delivery.envelope.payload["project"]["$id"].as_str() {
                    refused.set("project.id", project);
                }
                settle(worker.reject(delivery, true).await);
                refused.finish_with(None, Some(Failure::new("Exception", error)));
            }
        }
    }
}

/// Writes the batch in one insert, then acknowledges its messages, or rejects them for a retry.
/// When ClickHouse refused the rows themselves, each message is written on its own instead.
async fn write(worker: &Worker, clickhouse: &ClickHouse, batch: Batch) {
    let insert = span(ACTION);
    insert
        .set("message.count", batch.held.len() as i64)
        .set("executions.count", batch.rows as i64)
        // The batch is a retry if any of it is: the sampler writes retries.
        .set("message.attempt", batch.held.iter().map(|(delivery, _)| attempt(delivery)).max().unwrap_or(1));
    let held: Vec<&Delivery> = batch.held.iter().map(|(delivery, _)| delivery).collect();
    let rows = batch.held.iter().flat_map(|(_, rows)| rows.iter().cloned());
    let failure = worker.hold(&held, clickhouse.insert(rows)).await.err();
    insert.finish_with(None, failure.as_ref().map(|failure| Failure::new(failure.kind, failure.message.clone())));
    match failure {
        None => settle_all(batch.held.into_iter().map(|(delivery, _)| worker.commit(delivery))).await,
        Some(failure) if !failure.refused => {
            settle_all(batch.held.into_iter().map(|(delivery, _)| worker.reject(delivery, false))).await;
        }
        // A batch of one already is its message on its own.
        Some(_) if batch.held.len() == 1 => {
            settle_all(batch.held.into_iter().map(|(delivery, _)| worker.reject(delivery, true))).await;
        }
        Some(_) => {
            for (delivery, rows) in batch.held {
                settle(write_alone(worker, clickhouse, delivery, rows).await);
            }
        }
    }
}

/// Settles a batch's messages at once rather than one round trip after another.
async fn settle_all(settles: impl Iterator<Item = impl Future<Output = utopia_queue::Result<()>>>) {
    for result in join_all(settles).await {
        settle(result);
    }
}

/// Writes one message's rows, after the batch that held it was refused.
async fn write_alone(
    worker: &Worker,
    clickhouse: &ClickHouse,
    delivery: Delivery,
    rows: Vec<Row>,
) -> utopia_queue::Result<()> {
    let insert = span(ACTION);
    insert.set("message.id", delivery.envelope.pid.as_str()).set("message.attempt", attempt(&delivery));
    match worker.hold(&[&delivery], clickhouse.insert(rows)).await {
        Ok(()) => {
            insert.finish();
            worker.commit(delivery).await
        }
        Err(failure) => {
            insert.finish_with(None, Some(Failure::new(failure.kind, failure.message)));
            worker.reject(delivery, failure.refused).await
        }
    }
}

/// Which delivery of the message this is, from 1.
fn attempt(delivery: &Delivery) -> i64 {
    delivery.attempts as i64 + 1
}

/// A settlement that fails leaves the message to come back after the ack wait.
fn settle(result: utopia_queue::Result<()>) {
    if let Err(error) = result {
        span(ACTION).finish_with(Some(Level::Warn), Some(Failure::new("utopia_queue::Error", cause(&error))));
    }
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
        publish(
            &js,
            &queue,
            serde_json::json!({"project": {"$id": "p1"}, "execution": {"$id": "e1", "status": "completed"}}),
        )
        .await;
        publish(&js, &queue, serde_json::json!({"project": {"$id": "p1"}})).await;
        let (clickhouse, inserts) = clickhouse(&[500, 200]).await;
        let worker = Worker::join(js.clone(), &queue).await.unwrap();
        let stopping = AtomicBool::new(false);

        tokio::join!(run(&clickhouse, &worker, &stopping, Duration::from_millis(100)), async {
            // The retry comes back after the consumer's 1 s backoff.
            let deadline = Instant::now() + Duration::from_secs(10);
            while inserts.lock().unwrap().len() < 2 && Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            stopping.store(true, Ordering::Relaxed);
        });

        let mut consumer: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
        let info = consumer.info().await.unwrap();
        assert_eq!((info.num_pending, info.num_ack_pending), (0, 0), "the stored execution is acknowledged");
        let inserts = inserts.lock().unwrap().clone();
        assert_eq!(inserts.len(), 2, "the refused insert and its retry");
        for body in &inserts {
            let row: Value = serde_json::from_str(body.trim_end()).unwrap();
            assert_eq!((&row["projectId"], &row["id"]), (&"p1".into(), &"e1".into()));
        }
        let mut dead: consumer::PullConsumer = stream
            .create_consumer(consumer::pull::Config {
                filter_subject: format!("q.{queue}.dead.>"),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(dead.info().await.unwrap().num_pending, 1, "the message without an execution is dead-lettered");
        js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
    }

    /// Messages that arrive apart, in separate receives, are written in one insert when they fall
    /// in one window: the bound on inserts a second does not depend on how messages arrive.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn messages_received_apart_are_written_together() {
        // An ack wait longer than the window, as in production.
        let (js, queue, stream) = queue("window", Duration::from_secs(30)).await;
        let (clickhouse, inserts) = clickhouse(&[200, 200]).await;
        let worker = Worker::join(js.clone(), &queue).await.unwrap();
        let stopping = AtomicBool::new(false);
        let execution =
            |id: &str| serde_json::json!({"project": {"$id": "p1"}, "execution": {"$id": id, "status": "processing"}});

        tokio::join!(run(&clickhouse, &worker, &stopping, Duration::from_secs(2)), async {
            publish(&js, &queue, execution("e1")).await;
            // Past the first receive's 250 ms top-up, so this one is a receive of its own.
            tokio::time::sleep(Duration::from_millis(600)).await;
            publish(&js, &queue, execution("e2")).await;
            tokio::time::sleep(Duration::from_secs(3)).await;
            stopping.store(true, Ordering::Relaxed);
        });

        let inserts = inserts.lock().unwrap().clone();
        assert_eq!(inserts.len(), 1, "one insert for the window: {inserts:?}");
        let ids: Vec<Value> =
            inserts[0].lines().map(|line| serde_json::from_str::<Value>(line).unwrap()["id"].clone()).collect();
        assert_eq!(ids, ["e1", "e2"]);
        js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
    }

    /// When ClickHouse refuses a batch's rows, each message is written on its own: the one that
    /// holds the bad row is dead-lettered, and the others are stored and acknowledged.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn a_refused_row_fails_only_its_message() {
        let (js, queue, stream) = queue("split", Duration::from_secs(30)).await;
        let execution =
            |id: &str| serde_json::json!({"project": {"$id": "p1"}, "execution": {"$id": id, "status": "processing"}});
        publish(&js, &queue, execution("e1")).await;
        publish(&js, &queue, execution("e2")).await;
        // The batch, then e1 on its own, then e2 on its own.
        let (clickhouse, inserts) = clickhouse(&[400, 200, 400]).await;
        let worker = Worker::join(js.clone(), &queue).await.unwrap();
        let stopping = AtomicBool::new(false);

        tokio::join!(run(&clickhouse, &worker, &stopping, Duration::from_millis(100)), async {
            let deadline = Instant::now() + Duration::from_secs(10);
            while inserts.lock().unwrap().len() < 3 && Instant::now() < deadline {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            stopping.store(true, Ordering::Relaxed);
        });

        let ids = |body: &String| -> Vec<Value> {
            body.lines().map(|line| serde_json::from_str::<Value>(line).unwrap()["id"].clone()).collect()
        };
        let inserts: Vec<Vec<Value>> = inserts.lock().unwrap().iter().map(ids).collect();
        assert_eq!(inserts, [vec!["e1", "e2"], vec!["e1"], vec!["e2"]]);
        let mut consumer: consumer::PullConsumer = stream.get_consumer("worker").await.unwrap();
        let info = consumer.info().await.unwrap();
        assert_eq!((info.num_pending, info.num_ack_pending), (0, 0), "nothing is left to retry");
        let mut dead: consumer::PullConsumer = stream
            .create_consumer(consumer::pull::Config {
                filter_subject: format!("q.{queue}.dead.>"),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(dead.info().await.unwrap().num_pending, 1, "only e2 is dead-lettered");
        js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
    }

    /// An execution's first snapshot is written without waiting out the window: the API has
    /// already answered the create, and the execution is not readable until it is stored.
    #[tokio::test]
    #[ignore = "needs a JetStream server at NATS_URL"]
    async fn a_first_snapshot_is_written_at_once() {
        let (js, queue, stream) = queue("first", Duration::from_secs(30)).await;
        let (clickhouse, inserts) = clickhouse(&[200]).await;
        let worker = Worker::join(js.clone(), &queue).await.unwrap();
        let stopping = AtomicBool::new(false);
        let mut written = None;

        tokio::join!(run(&clickhouse, &worker, &stopping, Duration::from_secs(10)), async {
            let published = Instant::now();
            let execution =
                serde_json::json!({"project": {"$id": "p1"}, "execution": {"$id": "e1", "status": "waiting"}});
            publish(&js, &queue, execution).await;
            while inserts.lock().unwrap().is_empty() && published.elapsed() < Duration::from_secs(5) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            written = Some(published.elapsed());
            stopping.store(true, Ordering::Relaxed);
        });

        assert_eq!(inserts.lock().unwrap().len(), 1);
        assert!(written.unwrap() < Duration::from_secs(1), "written after {written:?}, not the 10 s window");
        js.delete_stream(stream.cached_info().config.name.as_str()).await.unwrap();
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

    /// A ClickHouse that answers each insert with the next of `statuses`, and the bodies it was sent.
    async fn clickhouse(statuses: &[u16]) -> (ClickHouse, Arc<Mutex<Vec<String>>>) {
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
                        break text[end + 4..end + 4 + length].to_string();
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
