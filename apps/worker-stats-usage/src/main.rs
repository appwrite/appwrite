//! The stats-usage queue's worker: writes queued usage events to ClickHouse.
//!
//! It is the only consumer of the `v1-stats-usage` queue. A message is one event, an
//! `Appwrite\Event\Message\Usage` array of a project and its metrics, or `{events: [...]}`, a
//! list of them.
//!
//! Each metric becomes a row of `projects_usage_events`, which is shared and keyed by tenant, as
//! `Appwrite\Platform\Workers\StatsUsage` wrote it: tagged with the request and the client's OS,
//! client and device, and, when a geo service is configured, with the client's location. Rows
//! of the same minute with the same tenant, metric and tags are folded into one, their values
//! summed, at the earliest time. A batch is written in one insert, and its messages are
//! acknowledged only once ClickHouse has stored it, so a stopped or killed worker loses nothing.
//! A batch ClickHouse refuses is retried whole on the queue's backoff.
//!
//! Configuration is [`config::Config`]: the environment, over the YAML file named as the first
//! argument, if there is one. A value that is missing or not valid stops the worker at its start.

mod config;

use std::collections::HashMap;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use opentelemetry::KeyValue;
use opentelemetry::metrics::{Counter, Histogram};
use php_std::datetime::{DateTime, TzInfo};
use serde_json::{Map, Value};
use utopia_clickhouse::{Client as ClickHouse, datetime64};
use utopia_geo::{Client as Geo, Record as GeoRecord};
use utopia_queue::{self as queue, Batch, Batches, Delivery, Flushed, Worker};
use utopia_span::{Failure, Level, Span, Stdout};
use utopia_user_agent::{Text, UserAgent};

use crate::config::Config;

/// The queue named on the span of a start that failed before the configuration was read.
const QUEUE: &str = "v1-stats-usage";
/// Most messages taken in one batch, each up to `EventBatch::MAX_EVENTS` (100) events. The worker
/// holds two batches' worth, well inside the consumer's maxAckPending of 5,120.
const BATCH: usize = 200;
/// In-process deduplicated retry waits before failing a batch back to the queue.
const RETRIES: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(3)];
/// Up to a day: a queue that backs up for hours has to stay readable.
const LAG_BOUNDARIES: [f64; 12] = [1.0, 2.0, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 900.0, 3600.0, 21600.0, 86400.0];
/// The span of an insert, as `app/worker.php` names the PHP worker's.
const ACTION: &str = "worker.stats-usage";
const TABLE: &str = "projects_usage_events";

/// Counted by `StatsResources` as gauges: an event for one would count it twice.
const GAUGES: [&str; 32] = [
    "databases",
    "buckets",
    "analytics.properties",
    "users",
    "functions",
    "teams",
    "messages",
    "users.mau",
    "users.dau",
    "users.wau",
    "teams.mau",
    "teams.wau",
    "teams.dau",
    "webhooks",
    "platforms",
    "providers",
    "topics",
    "keys",
    "domains",
    "sites",
    "targets",
    "files",
    "files.storage",
    "files.imagesTransformed",
    "deployments.storage",
    "builds.storage",
    "videos.storage",
    "deployments",
    "builds",
    "collections",
    "documents",
    "databases.storage",
];

/// The one metric whose closes carry a negative value.
const CONNECTIONS: &str = "realtime.connections";
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    let config: Config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(errors) => {
            // No config, so no region: the span still names the worker's queue.
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            let start = Span::new("process.start");
            start.set("queue.name", QUEUE);
            start.finish_with(None, Some(Failure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };
    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = span(&config, "process.start");
    let meters = match appwrite_worker::meters(&config.worker, "stats-usage") {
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
        let stop = match queue::shutdown() {
            Ok(stop) => stop,
            Err(error) => {
                start.finish_with(None, Some(Failure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };
        match connect(&config).await {
            Ok((usage, worker)) => {
                start.finish();
                let batches = Batches { linger: Duration::from_secs(config.wait), size: BATCH };
                worker
                    .run_batch(
                        batches,
                        stop,
                        |error| {
                            usage.span(ACTION).finish_with(None, Some(Failure::from_error(&error)));
                        },
                        || Events::new(&usage),
                    )
                    .await;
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

fn span(config: &Config, action: &str) -> Span {
    appwrite_worker::span(&config.worker, config.queue.name.as_str(), action)
}

async fn connect(config: &Config) -> Result<(Usage, Worker), Failure> {
    let start = |message: String| Failure::new("process.start", message);
    // Disabled, the worker only takes the queue's messages, so it needs no ClickHouse.
    let clickhouse = match (config.enabled(), config.database_dsn()) {
        (false, _) => None,
        (true, None) => {
            return Err(start("Usage database connection not configured (_APP_CONNECTIONS_DB_USAGE)".to_string()));
        }
        (true, Some(dsn)) => Some(
            ClickHouse::from_dsn(&dsn)
                .map_err(|error| start(format!("Invalid _APP_CONNECTIONS_DB_USAGE DSN: {error}")))?
                .with_deduplicate()
                .with_retries(RETRIES),
        ),
    };
    let geo = match config.geo.endpoint.as_deref().filter(|endpoint| !endpoint.is_empty()) {
        Some(endpoint) => Some(
            Geo::new(endpoint)
                .map_err(|error| Failure::from_error(&error))?
                .with_token(config.geo.secret.expose().clone()),
        ),
        None => None,
    };
    // The region a metric that names none is written for.
    let region = config.worker.region.clone().filter(|region| !region.is_empty());
    // Provisions the queue from the DSN's query, as a PHP worker does on its first receive.
    let worker =
        Worker::connect(&config.queue_dsn(), &config.queue.name).await.map_err(|error| Failure::from_error(&error))?;
    let usage = Usage {
        config: config.worker.clone(),
        queue: config.queue.name.clone(),
        clickhouse,
        geo,
        region,
        metrics: Metrics::new(),
    };
    Ok((usage, worker))
}

struct Usage {
    config: appwrite_worker::Config,
    queue: String,
    /// `None` when usage is disabled: messages are taken and dropped.
    clickhouse: Option<ClickHouse>,
    /// `None` without a geo service: events keep only the country their producer sent.
    geo: Option<Geo>,
    region: Option<String>,
    metrics: Metrics,
}

impl Usage {
    fn span(&self, action: &str) -> Span {
        appwrite_worker::span(&self.config, &self.queue, action)
    }
}

/// The worker's own OpenTelemetry instruments, built once after the meter provider is installed.
struct Metrics {
    lag: Histogram<f64>,
    received: Counter<u64>,
    skipped: Counter<u64>,
    flushed: Counter<u64>,
}

impl Metrics {
    fn new() -> Self {
        let meter = opentelemetry::global::meter("stats-usage");
        Self {
            lag: meter
                .f64_histogram("usage.worker.ingest.lag")
                .with_unit("s")
                .with_description("Time from a usage event to its stored row, by where the event came from")
                .with_boundaries(LAG_BOUNDARIES.to_vec())
                .build(),
            received: meter.u64_counter("usage.worker.events.received").with_unit("{event}").build(),
            skipped: meter.u64_counter("usage.worker.events.skipped").with_unit("{event}").build(),
            flushed: meter.u64_counter("usage.worker.events.flushed").with_unit("{event}").build(),
        }
    }
}

/// A metric to write, before its client is located.
#[derive(Debug)]
struct Metric {
    tenant: String,
    metric: String,
    value: i64,
    /// Unix milliseconds; the message's when the event has none, else the time of writing.
    time: Option<i64>,
    tags: Vec<(&'static str, String)>,
}

/// One batch's metrics, and what its events counted.
struct Events<'a> {
    usage: &'a Usage,
    metrics: Vec<Metric>,
    /// When each event with a metric to write happened, in Unix milliseconds, and where it came
    /// from. Events with no time, as relayed edge lines, are left out: they are stamped when
    /// they are written.
    times: Vec<(i64, &'static str)>,
    received: u64,
    /// Events written, even when every metric in them was filtered out.
    collected: u64,
    skipped: HashMap<&'static str, u64>,
    /// The batch is a retry if any of it is: the sampler writes retries.
    attempt: i64,
}

impl<'a> Events<'a> {
    fn new(usage: &'a Usage) -> Self {
        Self {
            usage,
            metrics: Vec::new(),
            times: Vec::new(),
            received: 0,
            collected: 0,
            skipped: HashMap::new(),
            attempt: 1,
        }
    }

    /// Collects a message's events. `sent` is when the message was published, in Unix seconds.
    fn read(&mut self, payload: &Value, sent: i64) {
        let events = match payload.get("events") {
            Some(Value::Array(events)) => events.as_slice(),
            Some(_) => &[],
            None => std::slice::from_ref(payload),
        };
        // The edge worker marks the units it reads from the access log. Those lines are minutes
        // old when the CDN delivers them, so their lag is kept apart from the origin's events. A
        // batch of origin events has the same shape as a unit, so the shape says nothing.
        let source = match payload.get("source").and_then(Value::as_str) {
            Some("access_log") => "access_log",
            _ => "origin",
        };
        self.received += events.len() as u64;
        for event in events {
            match collect(event, self.usage.region.as_deref()) {
                Ok(mut metrics) => {
                    let time = metrics.first().and_then(|metric| metric.time);
                    self.times.extend(time.map(|time| (time, source)));
                    // An event with no time of its own happened about when it was published.
                    if sent > 0 {
                        metrics.iter_mut().for_each(|metric| metric.time = metric.time.or(Some(sent * 1_000)));
                    }
                    self.metrics.extend(metrics);
                    self.collected += 1;
                }
                Err(reason) => *self.skipped.entry(reason).or_default() += 1,
            }
        }
    }
}

impl Batch for Events<'_> {
    fn add(&mut self, delivery: &Delivery) -> Result<(), queue::Failure> {
        if self.usage.clickhouse.is_none() {
            return Ok(());
        }
        let attempt = delivery.attempts as i64 + 1;
        let payload = &delivery.envelope.payload;
        if payload.as_object().is_none_or(Map::is_empty) {
            // Retrying cannot repair a message, so it is acknowledged with the rest.
            self.usage
                .span(ACTION)
                .set("message.id", delivery.envelope.pid.as_str())
                .set("message.attempt", attempt)
                .set("message.skipped", "no_payload")
                .finish_with(Some(Level::Warn), None);
            return Ok(());
        }
        let before = self.metrics.len();
        self.read(payload, delivery.envelope.timestamp);
        if self.metrics.len() > before {
            self.attempt = self.attempt.max(attempt);
        }
        Ok(())
    }

    /// A batch ClickHouse refuses is retried whole on the queue's backoff.
    async fn flush(self) -> Flushed {
        let Some(clickhouse) = &self.usage.clickhouse else {
            return Ok(Vec::new());
        };
        let located = match &self.usage.geo {
            Some(geo) => geo.locate(self.metrics.iter().map(|metric| tag(&metric.tags, "ip"))).await,
            None => HashMap::new(),
        };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
        let (rows, body) = fold(self.metrics, &located, now);

        if rows > 0 {
            let insert = self.usage.span(ACTION);
            insert.set("table", TABLE).set("row.count", rows as i64).set("message.attempt", self.attempt);
            if let Err(error) = clickhouse.insert_json_each_row(TABLE, body).await {
                insert.finish_with(None, Some(Failure::new(error.kind(), error.to_string())));
                return Err(queue::Failure::Retry);
            }
            insert.finish();
        }

        // Counted once written, so a retried batch is not counted twice.
        let stored = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
        for (time, source) in &self.times {
            self.usage.metrics.lag.record((stored - time).max(0) as f64 / 1000.0, &[KeyValue::new("source", *source)]);
        }
        self.usage.metrics.received.add(self.received, &[]);
        for (reason, count) in self.skipped {
            self.usage.metrics.skipped.add(count, &[KeyValue::new("reason", reason)]);
        }
        self.usage.metrics.flushed.add(self.collected, &[KeyValue::new("outcome", "written")]);
        Ok(Vec::new())
    }
}

/// An event's metrics, as `StatsUsage::action()` collected them, or why it was skipped. `region`
/// is written for a metric that names none.
fn collect(event: &Value, region: Option<&str>) -> Result<Vec<Metric>, &'static str> {
    let empty = Map::new();
    let Some(event) = event.as_object() else {
        return Err("unreadable");
    };
    let project = match event.get("project") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(project)) => project,
        Some(_) => return Err("unreadable"),
    };
    let metrics = match event.get("metrics") {
        Some(Value::Array(metrics)) if !metrics.is_empty() => metrics,
        _ => return Err("empty"),
    };
    let sequence = text(project.get("$sequence"));
    if empty_php(&sequence) {
        return Err("no_sequence");
    }
    // An environment's events are billed to its parent project, except its dedicated databases,
    // which billing reads per database under the environment's own sequence.
    let parent = text(project.get("parentInternalId"));
    let time = event
        .get("timestamp")
        .map(|time| text(Some(time)))
        .filter(|time| !time.is_empty())
        .and_then(|time| millis(&time));

    let mut collected = Vec::new();
    for metric in metrics {
        let Some(metric) = metric.as_object() else {
            continue;
        };
        let field = |name: &str| text(metric.get(name));
        let key = metric.get("key").and_then(Value::as_str).unwrap_or("");
        let Some(value) = number(metric.get("value")) else {
            continue;
        };
        if value == 0 || empty_php(key) || GAUGES.contains(&key) || key.len() > 255 {
            continue;
        }
        if value < 0 && key != CONNECTIONS {
            continue;
        }

        // Producers send an unset type as `""`: the metric is then the project's own.
        let mut kind = Some(field("resourceType")).filter(|kind| !kind.is_empty());
        let mut id = field("resourceId");
        let mut internal = field("resourceInternalId");
        let path = field("resourcePath");
        if !path.is_empty() && (kind.as_deref().unwrap_or("").is_empty() || id.is_empty()) {
            // `Reference\Parser::forUsage()`: the path's first resource.
            let mut parts = path.trim_matches('/').split('/');
            if let (Some(head), Some(head_id)) = (parts.next(), parts.next())
                && !head.is_empty()
                && !head_id.is_empty()
            {
                kind = Some(head.to_string());
                id = head_id.to_string();
            }
        }
        // A site's network is written as the project's, under the site.
        let mirror = match key {
            "sites.inbound" => Some("network.inbound"),
            "sites.outbound" => Some("network.outbound"),
            "sites.requests" => Some("network.requests"),
            _ => None,
        };
        if mirror.is_some() && matches!(kind.as_deref(), None | Some("") | Some("project")) {
            kind = Some("site".to_string());
            id.clear();
            internal.clear();
        }
        let scoped = kind.is_none();
        let mut service = field("service");
        if service.is_empty() {
            service = infer(key).to_string();
        }
        let status = field("status");

        let user_agent = field("userAgent");
        let mut tags = if user_agent.is_empty() {
            Vec::new()
        } else {
            let parsed = UserAgent::parse(&user_agent);
            if parsed.is_bot() { Vec::new() } else { agent(&user_agent, &parsed) }
        };
        tags.extend([
            (
                "region",
                match metric.get("region") {
                    None | Some(Value::Null) => region.unwrap_or("").to_string(),
                    region => text(region),
                },
            ),
            ("path", field("path")),
            ("method", field("method")),
            ("status", if empty_php(&status) { String::new() } else { status }),
            ("service", service),
            ("resourceType", kind.clone().unwrap_or_else(|| "project".to_string())),
            (
                "resourceId",
                match (empty_php(&id), scoped) {
                    (false, _) => id,
                    (true, true) => text(project.get("$id")),
                    (true, false) => String::new(),
                },
            ),
            (
                "resourceInternalId",
                match (empty_php(&internal), scoped) {
                    (false, _) => internal,
                    (true, true) => sequence.clone(),
                    (true, false) => String::new(),
                },
            ),
            // The metric's own team, else the project's, for producers that send it there.
            (
                "teamId",
                Some(field("teamId")).filter(|id| !id.is_empty()).unwrap_or_else(|| text(project.get("teamId"))),
            ),
            (
                "teamInternalId",
                Some(field("teamInternalId"))
                    .filter(|id| !id.is_empty())
                    .unwrap_or_else(|| text(project.get("teamInternalId"))),
            ),
            ("country", field("country")),
            ("hostname", field("hostname")),
            ("ip", field("ip")),
            ("sdk", field("sdk")),
            ("sdkVersion", field("sdkVersion")),
            ("protocol", field("protocol")),
            ("accept", field("accept")),
            ("acceptLanguage", field("acceptLanguage")),
            ("queryKeys", field("queryKeys")),
        ]);
        let tenant = if !parent.is_empty() && kind.as_deref() != Some("dedicatedDatabases") {
            parent.clone()
        } else {
            sequence.clone()
        };
        collected.push(Metric { tenant, metric: mirror.unwrap_or(key).to_string(), value, time, tags });
    }
    Ok(collected)
}

/// The rows of `projects_usage_events` the metrics make once located: `Utopia\Usage\Accumulator`
/// folds those with the same tenant, metric and tags, and the ClickHouse adapter writes them. A
/// folded row keeps the earliest time it absorbed, so only metrics of the same minute fold, or
/// usage would slide into an earlier minute, hour or day.
/// Returns how many rows there are and their `JSONEachRow` body, each row written as it is made
/// so the batch is never held as rows as well.
fn fold(metrics: Vec<Metric>, located: &HashMap<String, GeoRecord>, now: i64) -> (usize, Vec<u8>) {
    let mut folded = HashMap::new();
    for mut metric in metrics {
        if let Some(record) = located.get(tag(&metric.tags, "ip")) {
            metric.tags.extend(geo_tags(record));
        }
        metric.tags.retain(|(_, value)| !value.is_empty());
        metric.tags.sort_unstable();
        let minute = metric.time.map(|time| time.div_euclid(60_000));
        let key = (metric.tenant, metric.metric, metric.tags, minute);
        let entry = folded.entry(key).or_insert((0, None));
        entry.0 += metric.value;
        entry.1 = entry.1.into_iter().chain(metric.time).min();
    }

    let rows = folded.len();
    let mut body = Vec::new();
    for ((tenant, metric, tags, _), (value, at)) in folded {
        let mut row = Map::new();
        row.insert("id".to_string(), Value::String(id()));
        row.insert("metric".to_string(), Value::String(metric));
        row.insert("value".to_string(), Value::from(value));
        row.insert("time".to_string(), Value::String(datetime64(at.unwrap_or(now))));
        for (key, value) in tags {
            let value = match key {
                "country" | "region" => value.to_lowercase(),
                _ => value,
            };
            row.insert(key.to_string(), Value::String(value));
        }
        row.insert("tenant".to_string(), Value::String(tenant));
        serde_json::to_writer(&mut body, &row).expect("serializing usage row to Vec<u8>");
        body.push(b'\n');
    }
    (rows, body)
}

fn tag<'a>(tags: &'a [(&'static str, String)], key: &str) -> &'a str {
    tags.iter().find(|(name, _)| *name == key).map_or("", |(_, value)| value)
}

/// A scalar as PHP's `(string)` casts it; anything else is empty.
fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => match number.as_i64() {
            Some(int) => int.to_string(),
            None => php_std::number::to_string(number.as_f64().unwrap_or(0.0)),
        },
        Some(Value::Bool(true)) => "1".to_string(),
        _ => String::new(),
    }
}

/// A metric's value as `Accumulator::collect()`'s `int` takes it.
fn number(value: Option<&Value>) -> Option<i64> {
    match value {
        Some(Value::Number(number)) => number.as_i64().or_else(|| number.as_f64().map(|value| value as i64)),
        Some(Value::String(text)) => text.trim().parse::<f64>().ok().map(|value| value as i64),
        _ => None,
    }
}

/// PHP's `empty()` of a string: `"0"` is empty too.
fn empty_php(text: &str) -> bool {
    text.is_empty() || text == "0"
}

/// `StatsUsage::inferServiceFromMetric()`: the service a metric's first segment belongs to.
fn infer(metric: &str) -> &'static str {
    match metric.split('.').next().unwrap_or("") {
        "files" | "buckets" => "storage",
        "databases" | "collections" | "documents" | "documentsdb" | "vectorsdb" | "dedicatedDatabases" => "databases",
        "functions" | "deployments" | "builds" | "executions" => "functions",
        "sites" => "sites",
        "renditions" => "videos",
        "apps" => "apps",
        "users" | "sessions" | "auth" | "mau" | "dau" | "wau" | "teams" => "users",
        "messages" | "targets" | "topics" | "providers" => "messaging",
        "webhooks" => "webhooks",
        "network" => "network",
        "embeddings" => "embeddings",
        "ai" => "ai",
        "domains" | "platforms" | "keys" => "project",
        _ => "",
    }
}

/// `new \DateTime($timestamp)` as Unix milliseconds, in UTC unless the time names a zone; anything
/// PHP refuses is written at the time of writing, as PHP did.
fn millis(time: &str) -> Option<i64> {
    let time = DateTime::new(time.as_bytes(), None, &TzInfo::utc()).ok()?;
    Some(time.timestamp() * 1_000 + time.microsecond() / 1_000)
}

/// `Appwrite\Detector\Detector`'s OS, client and device, without the empty ones.
fn agent(user_agent: &str, parsed: &UserAgent) -> Vec<(&'static str, String)> {
    let text = |value: &Option<Text>| {
        value.as_deref().map(|value| String::from_utf8_lossy(value).into_owned()).unwrap_or_default()
    };
    let os = parsed.operating_system();
    let device = parsed.device();
    let mut tags = vec![
        ("osCode", text(&os.code)),
        ("osName", text(&os.name)),
        ("osVersion", text(&os.version)),
        ("deviceName", text(&device.kind)),
        ("deviceBrand", text(&device.brand)),
        ("deviceModel", text(&device.model)),
    ];
    // The CLI is not a user agent the parser knows.
    if user_agent.contains("AppwriteCLI") {
        let version = user_agent.split(' ').next().and_then(|product| product.split('/').nth(1)).unwrap_or("");
        tags.extend([
            ("clientType", "desktop".to_string()),
            ("clientCode", "cli".to_string()),
            ("clientName", "Appwrite CLI".to_string()),
            ("clientVersion", version.to_string()),
        ]);
    } else {
        let client = parsed.client();
        tags.extend([
            ("clientType", text(&client.kind)),
            ("clientCode", text(&client.code)),
            ("clientName", text(&client.name)),
            ("clientVersion", text(&client.version)),
            ("clientEngine", text(&client.engine)),
            ("clientEngineVersion", text(&client.engine_version)),
        ]);
    }
    tags.retain(|(_, value)| !value.is_empty());
    tags
}

/// The location columns a geo service's record fills.
fn geo_tags(record: &GeoRecord) -> [(&'static str, String); 14] {
    let opt = |value: Option<&String>| value.cloned().unwrap_or_default();
    let deg = |value: Option<f64>| value.map(|n| n.to_string()).unwrap_or_default();
    [
        ("city", opt(record.city.as_ref())),
        ("continentCode", opt(record.continent_code.as_ref())),
        ("subdivisions", record.subdivisions.join(", ")),
        ("postalCode", opt(record.postal_code.as_ref())),
        ("latitude", deg(record.latitude)),
        ("longitude", deg(record.longitude)),
        ("timeZone", opt(record.time_zone.as_ref())),
        ("weatherCode", opt(record.weather_code.as_ref())),
        ("isp", opt(record.isp.as_ref())),
        ("autonomousSystemNumber", opt(record.autonomous_system_number.as_ref())),
        ("autonomousSystemOrganization", opt(record.autonomous_system_organization.as_ref())),
        ("connectionType", opt(record.connection_type.as_ref())),
        ("connectionUsageType", opt(record.connection_usage_type.as_ref())),
        ("connectionOrganization", opt(record.connection_organization.as_ref())),
    ]
}

/// `bin2hex(random_bytes(16))`, the adapter's row id.
fn id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("OS randomness");
    format!("{:032x}", u128::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use opentelemetry_sdk::metrics::data::{AggregatedMetrics, MetricData};
    use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader, SdkMeterProvider};
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    /// A ClickHouse that answers its one insert with `status`.
    async fn clickhouse(status: u16) -> ClickHouse {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 65536];
            loop {
                let read = socket.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&request).to_lowercase();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length:"))
                        .map_or(0, |length| length.trim().parse().unwrap());
                    if body.len() >= length {
                        break;
                    }
                }
                assert!(read > 0, "the insert ended early");
            }
            let answer = format!("HTTP/1.1 {status} Answer\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            socket.write_all(answer.as_bytes()).await.unwrap();
        });
        ClickHouse::from_dsn(&format!("clickhouse://127.0.0.1:{port}/usage")).unwrap()
    }

    /// How many lags were recorded for each source, and their sum in seconds.
    fn lags(meters: &SdkMeterProvider, exporter: &InMemoryMetricExporter) -> HashMap<String, (u64, f64)> {
        exporter.reset();
        meters.force_flush().unwrap();
        let exported = exporter.get_finished_metrics().unwrap();
        exported
            .iter()
            .flat_map(|resource| resource.scope_metrics())
            .flat_map(|scope| scope.metrics())
            .filter(|metric| metric.name() == "usage.worker.ingest.lag")
            .filter_map(|metric| match metric.data() {
                AggregatedMetrics::F64(MetricData::Histogram(histogram)) => Some(histogram),
                _ => None,
            })
            .flat_map(|histogram| histogram.data_points())
            .map(|point| {
                let source = point
                    .attributes()
                    .find(|attribute| attribute.key.as_str() == "source")
                    .map(|attribute| attribute.value.to_string())
                    .unwrap_or_default();
                (source, (point.count(), point.sum()))
            })
            .collect()
    }

    /// One test, as the meter provider is the process's.
    #[tokio::test]
    async fn the_lag_is_recorded_once_stored_for_each_event_with_a_time() {
        use utopia_config::Config as _;

        let exporter = InMemoryMetricExporter::default();
        let meters = SdkMeterProvider::builder().with_reader(PeriodicReader::builder(exporter.clone()).build()).build();
        opentelemetry::global::set_meter_provider(meters.clone());

        let nothing = utopia_config::Environment::from_iter([("", ""); 0]);
        let metric = |value: i64| json!({"key": "network.requests", "value": value});
        // A unit the edge worker marked as the access log's.
        let unit = json!({"id": "unit", "source": "access_log", "events": [
            // Two metrics, one event: one lag, of an hour or more.
            {"project": project(), "timestamp": atom(3600), "metrics": [metric(1), metric(2)]},
            // Ahead of the clock: no time at all.
            {"project": project(), "timestamp": atom(-3600), "metrics": [metric(1)]},
            // Stamped when it is written.
            {"project": project(), "metrics": [metric(1)]},
            // Nothing to write.
            {"project": project(), "timestamp": atom(3600), "metrics": [metric(0)]},
        ]});
        // An event on its own is the origin's, and so is a batch of them, whatever its shape.
        let event = json!({"project": project(), "timestamp": atom(60), "metrics": [metric(1)]});
        let batch = json!({"events": [
            {"project": project(), "timestamp": atom(60), "metrics": [metric(1)]},
        ]});

        for (status, recorded) in [(400, 0), (200, 2)] {
            let usage = Usage {
                config: appwrite_worker::Config::load(&[&nothing]).unwrap(),
                queue: QUEUE.to_string(),
                clickhouse: Some(clickhouse(status).await),
                geo: None,
                region: Some("fra".to_string()),
                metrics: Metrics::new(),
            };
            let mut events = Events::new(&usage);
            events.read(&unit, 0);
            events.read(&event, 0);
            events.read(&batch, 0);

            assert_eq!(status == 200, events.flush().await.is_ok());

            let lags = lags(&meters, &exporter);
            let (count, sum) = lags.get("access_log").copied().unwrap_or_default();
            assert_eq!(recorded, count, "ClickHouse answered {status}");
            let (origin, short) = lags.get("origin").copied().unwrap_or_default();
            assert_eq!(recorded, origin, "ClickHouse answered {status}");
            if recorded > 0 {
                assert!((3600.0..3660.0).contains(&sum), "{sum} seconds");
                assert!((120.0..240.0).contains(&short), "{short} seconds");
            }
        }
    }

    /// The time `ago` seconds ago, as producers send it.
    fn atom(ago: i64) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        let time = format!("@{}", now - ago);
        let time = DateTime::new(time.as_bytes(), None, &TzInfo::utc()).unwrap();
        String::from_utf8(time.format(b"Y-m-d\\TH:i:sP").to_vec()).unwrap()
    }

    const FIREFOX: &str = "Mozilla/5.0 (Windows NT 6.1; Win64; x64; rv:47.0) Gecko/20100101 Firefox/47.0";

    fn project() -> Value {
        json!({"$id": "p1", "$sequence": "7", "teamId": "t1", "teamInternalId": "3"})
    }

    fn rows(events: Value, located: &HashMap<&str, GeoRecord>) -> Vec<Map<String, Value>> {
        let metrics = events
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|event| collect(event, Some("fra")).unwrap())
            .collect::<Vec<Metric>>();
        let located = located.iter().map(|(ip, record)| (ip.to_string(), record.clone())).collect();
        let (count, body) = fold(metrics, &located, 0);
        let mut rows: Vec<Map<String, Value>> = body
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice(line).unwrap())
            .collect();
        assert_eq!(rows.len(), count);
        rows.sort_by_key(|row| (row["metric"].to_string(), row["value"].to_string()));
        rows
    }

    fn column<'a>(row: &'a Map<String, Value>, key: &str) -> &'a Value {
        row.get(key).unwrap_or(&Value::Null)
    }

    #[test]
    fn a_project_metric_is_tagged_with_the_project_and_its_client() {
        let event = json!({
            "project": project(),
            "timestamp": "2025-11-29T20:00:00+01:00",
            "metrics": [{
                "key": "executions",
                "value": 2,
                "path": "/v1/functions/:functionId/executions",
                "method": "POST",
                "status": 201,
                "country": "DE",
                "ip": "1.2.3.4",
                "userAgent": FIREFOX,
            }],
        });
        let geo = GeoRecord::from_json(&json!({
            "city": {"en": "Berlin"},
            "latitude": 52.0,
            "connection": "Cable/DSL",
        }))
        .unwrap();
        let located = HashMap::from([("1.2.3.4", geo)]);
        let rows = rows(json!([event]), &located);

        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(column(row, "tenant"), "7");
        assert_eq!(column(row, "metric"), "executions");
        assert_eq!(column(row, "value"), 2);
        assert_eq!(column(row, "time"), "2025-11-29 19:00:00.000", "written in UTC");
        assert_eq!(column(row, "region"), "fra");
        assert_eq!(column(row, "status"), "201");
        assert_eq!(column(row, "service"), "functions", "inferred from the metric");
        assert_eq!(column(row, "resourceType"), "project");
        assert_eq!(column(row, "resourceId"), "p1");
        assert_eq!(column(row, "resourceInternalId"), "7");
        assert_eq!(column(row, "teamInternalId"), "3");
        assert_eq!(column(row, "country"), "de");
        assert_eq!(column(row, "city"), "Berlin");
        assert_eq!(column(row, "latitude"), "52");
        assert_eq!(column(row, "connectionType"), "Cable/DSL");
        assert_eq!(column(row, "clientName"), "Firefox");
        assert_eq!(column(row, "osName"), "Windows");
        assert!(!row.contains_key("sdk"), "an empty tag is NULL");
        assert!(!row.contains_key("isp"), "a location the record lacks is NULL");
        assert_eq!(column(row, "id").as_str().unwrap().len(), 32);
    }

    #[test]
    fn equal_metrics_fold_into_one_row_at_the_earliest_time() {
        let event = |timestamp: &str, value: i64, method: &str| {
            json!({
                "project": project(),
                "timestamp": timestamp,
                "metrics": [{"key": "network.requests", "value": value, "method": method}],
            })
        };
        let rows = rows(
            json!([
                event("2025-11-29T19:00:05+00:00", 1, "GET"),
                event("2025-11-29T19:00:01+00:00", 2, "GET"),
                event("2025-11-29T19:00:00+00:00", 4, "POST"),
            ]),
            &HashMap::new(),
        );

        let folded: Vec<_> = rows
            .iter()
            .map(|row| (column(row, "method").clone(), column(row, "value").clone(), column(row, "time").clone()))
            .collect::<Vec<_>>();
        assert_eq!(folded.len(), 2, "different tags are different rows");
        assert!(folded.contains(&(json!("GET"), json!(3), json!("2025-11-29 19:00:01.000"))));
        assert!(folded.contains(&(json!("POST"), json!(4), json!("2025-11-29 19:00:00.000"))));
    }

    #[test]
    fn filtered_metrics_are_not_written() {
        let event = json!({
            "project": project(),
            "metrics": [
                {"key": "users", "value": 1},
                {"key": "executions", "value": 0},
                {"key": "executions", "value": -1},
                {"key": "", "value": 1},
                {"key": "realtime.connections", "value": -1},
            ],
        });
        let rows = rows(json!([event]), &HashMap::new());

        assert_eq!(rows.len(), 1, "a gauge, a zero, a negative and no key are dropped");
        assert_eq!(column(&rows[0], "metric"), "realtime.connections");
        assert_eq!(column(&rows[0], "value"), -1, "connection closes are negative");
        assert_eq!(column(&rows[0], "time"), "1970-01-01 00:00:00.000", "untimed is written now");
    }

    #[test]
    fn a_site_metric_is_the_site_network() {
        let event = json!({
            "project": project(),
            "metrics": [{"key": "sites.inbound", "value": 10, "resourceType": "project"}],
        });
        let rows = rows(json!([event]), &HashMap::new());

        assert_eq!(column(&rows[0], "metric"), "network.inbound");
        assert_eq!(column(&rows[0], "resourceType"), "site");
        assert_eq!(column(&rows[0], "service"), "sites", "inferred from the source metric");
        assert!(!rows[0].contains_key("resourceId"), "the project's ids are dropped");
        assert!(!rows[0].contains_key("resourceInternalId"));
    }

    #[test]
    fn an_ai_metric_keeps_its_model_as_the_resource() {
        let event = json!({
            "project": project(),
            "metrics": [{"key": "ai.requests", "value": 1, "status": 429, "resourceType": "aiModel", "resourceId": "appwrite/ergo-1.0"}],
        });
        let rows = rows(json!([event]), &HashMap::new());

        assert_eq!(column(&rows[0], "service"), "ai", "inferred from the metric");
        assert_eq!(column(&rows[0], "status"), "429");
        assert_eq!(column(&rows[0], "resourceType"), "aiModel");
        assert_eq!(column(&rows[0], "resourceId"), "appwrite/ergo-1.0");
    }

    #[test]
    fn a_resource_path_names_the_first_resource() {
        let event = json!({
            "project": project(),
            "metrics": [{"key": "databases.reads", "value": 1, "resourcePath": "/databases/db1/collections/c1"}],
        });
        let rows = rows(json!([event]), &HashMap::new());

        assert_eq!(column(&rows[0], "resourceType"), "databases");
        assert_eq!(column(&rows[0], "resourceId"), "db1");
        assert!(!rows[0].contains_key("resourceInternalId"), "not the project's");
    }

    #[test]
    fn an_environment_is_billed_to_its_parent_but_its_dedicated_databases_are_not() {
        let project = json!({"$id": "env", "$sequence": "9", "parentInternalId": "7"});
        let event = json!({
            "project": project,
            "metrics": [
                {"key": "executions", "value": 1},
                {"key": "dedicatedDatabases.reads", "value": 1, "resourceType": "dedicatedDatabases", "resourceId": "d1"},
            ],
        });
        let rows = rows(json!([event]), &HashMap::new());

        assert_eq!(column(&rows[0], "metric"), "dedicatedDatabases.reads");
        assert_eq!(column(&rows[0], "tenant"), "9");
        assert_eq!(column(&rows[1], "tenant"), "7");
        assert_eq!(column(&rows[1], "resourceId"), "env", "the environment's own id");
    }

    #[test]
    fn metrics_of_different_minutes_stay_apart() {
        let event = |timestamp: &str| {
            json!({
                "project": project(),
                "timestamp": timestamp,
                "metrics": [{"key": "network.requests", "value": 1}],
            })
        };
        let rows = rows(
            json!([
                event("2025-11-29T19:00:59+00:00"),
                event("2025-11-29T19:01:00+00:00"),
                event("2025-11-29T19:01:30+00:00")
            ]),
            &HashMap::new(),
        );

        let mut folded: Vec<_> =
            rows.iter().map(|row| (column(row, "time").clone(), column(row, "value").clone())).collect();
        folded.sort_by_key(|(time, _)| time.to_string());
        assert_eq!(
            folded,
            [(json!("2025-11-29 19:00:59.000"), json!(1)), (json!("2025-11-29 19:01:00.000"), json!(2))],
            "a later minute's usage does not slide into an earlier one"
        );
    }

    #[test]
    fn a_metric_names_its_own_team_and_no_region_is_written_without_one() {
        let event = json!({
            "project": {"$id": "p1", "$sequence": "7"},
            "metrics": [{"key": "executions", "value": 1, "teamId": "t9", "teamInternalId": "12"}],
        });
        let metrics = collect(&event, None).unwrap();
        let (_, body) = fold(metrics, &HashMap::new(), 0);
        let row: Map<String, Value> = serde_json::from_slice(body.strip_suffix(b"\n").unwrap()).unwrap();

        assert_eq!(column(&row, "teamId"), "t9");
        assert_eq!(column(&row, "teamInternalId"), "12");
        assert!(!row.contains_key("region"), "a self-hosted install names no region");
    }

    #[test]
    fn a_metric_with_an_empty_resource_type_is_the_project_s() {
        let event = json!({
            "project": project(),
            "metrics": [{"key": "executions", "value": 1, "resourceType": "", "resourceId": "", "resourceInternalId": "", "resourcePath": "", "region": ""}],
        });
        let rows = rows(json!([event]), &HashMap::new());

        assert_eq!(column(&rows[0], "resourceType"), "project");
        assert_eq!(column(&rows[0], "resourceId"), "p1");
        assert_eq!(column(&rows[0], "resourceInternalId"), "7");
        assert!(!rows[0].contains_key("region"), "an empty region is no region, as PHP wrote it");
    }

    #[test]
    fn a_video_rendition_is_the_videos_service() {
        let event = json!({"project": project(), "metrics": [{"key": "renditions.seconds", "value": 3}]});
        let rows = rows(json!([event]), &HashMap::new());

        assert_eq!(column(&rows[0], "service"), "videos");
    }

    /// A `Usage` that writes to `clickhouse`, if any.
    fn usage(clickhouse: Option<ClickHouse>) -> Usage {
        use utopia_config::Config as _;

        let nothing = utopia_config::Environment::from_iter([("", ""); 0]);
        Usage {
            config: appwrite_worker::Config::load(&[&nothing]).unwrap(),
            queue: QUEUE.to_string(),
            clickhouse,
            geo: None,
            region: None,
            metrics: Metrics::new(),
        }
    }

    #[test]
    fn an_event_with_no_time_happened_when_its_message_was_published() {
        let usage = usage(None);
        let mut events = Events::new(&usage);
        events.read(&json!({"project": project(), "metrics": [{"key": "executions", "value": 1}]}), 1_764_442_800);
        events.read(
            &json!({"project": project(), "timestamp": "2025-11-29T18:00:00Z", "metrics": [{"key": "executions", "value": 1}]}),
            1_764_442_800,
        );

        let times: Vec<_> = events.metrics.iter().map(|metric| metric.time).collect();
        assert_eq!(times, [Some(1_764_442_800_000), Some(1_764_439_200_000)], "its own time wins");
        assert_eq!(events.times.len(), 1, "only an event's own time measures the lag");
    }

    #[test]
    fn unusable_events_are_skipped_with_a_reason() {
        assert_eq!(collect(&json!("x"), None).unwrap_err(), "unreadable");
        assert_eq!(collect(&json!({"project": "x"}), None).unwrap_err(), "unreadable");
        assert_eq!(collect(&json!({"project": project()}), None).unwrap_err(), "empty");
        let unsequenced = json!({"project": {"$sequence": ""}, "metrics": [{"key": "a", "value": 1}]});
        assert_eq!(collect(&unsequenced, None).unwrap_err(), "no_sequence");
    }

    #[test]
    fn a_float_is_written_as_php_casts_it() {
        assert_eq!(text(Some(&json!(52.0))), "52");
        assert_eq!(text(Some(&json!(0.25))), "0.25");
    }

    #[test]
    fn atom_times_are_read_in_utc() {
        assert_eq!(millis("1970-01-01T00:00:00+00:00"), Some(0));
        assert_eq!(millis("2025-11-29T19:00:00Z"), Some(1_764_442_800_000));
        assert_eq!(millis("2025-11-29T14:00:00.25-05:00"), Some(1_764_442_800_250));
        assert_eq!(millis("2024-02-29T00:00:00+00:00"), Some(1_709_164_800_000));
        assert_eq!(millis("not a time"), None);
    }

    #[test]
    fn cli_and_bot_user_agents_are_tagged_as_expected() {
        let cli = json!({
            "project": project(),
            "metrics": [{"key": "executions", "value": 1, "userAgent": "AppwriteCLI/6.2.1 (darwin)"}],
        });
        let cli_rows = rows(json!([cli]), &HashMap::new());
        assert_eq!(column(&cli_rows[0], "clientName"), "Appwrite CLI");
        assert_eq!(column(&cli_rows[0], "clientVersion"), "6.2.1");

        let bot = json!({
            "project": project(),
            "metrics": [{"key": "executions", "value": 1, "userAgent": "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)"}],
        });
        let bot_rows = rows(json!([bot]), &HashMap::new());
        assert!(!bot_rows[0].contains_key("clientName"));
        assert!(!bot_rows[0].contains_key("osName"));
    }
}
