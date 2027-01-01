//! Evaluate usage monitors and deliver escalation steps from `v1-alerts`.

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use appwrite_alerts::meter::Meter;
use appwrite_alerts::worker::{Handler, Job};
use appwrite_core::platform::{DefaultHooks, State};
use serde_json::Value;
use utopia_config::Secret;
use utopia_queue::{Consume, Delivery, Worker};
use utopia_span::{Failure, Span, Stdout, Task};
use utopia_validators::{Range, Text};

const SERVICE: &str = "alerts";
const QUEUE: &str = "v1-alerts";
const FLUSH: Duration = Duration::from_secs(2);

#[derive(utopia_config::Config, Debug)]
struct Config {
    #[config]
    worker: appwrite_worker::Config,
    #[key(env = "_APP_ALERTS_QUEUE_NAME", path = "queue.name", Text::new(256), default = "v1-alerts")]
    queue_name: String,
    #[key(env = "_APP_QUEUE_NAME", path = "queue.override")]
    queue_override: Option<String>,
    #[key(env = "_APP_CONNECTIONS_QUEUE_ALERTS", path = "queue.connection")]
    connection: Option<Secret<String>>,
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "connections.queue")]
    connections: Option<Secret<String>>,
    #[key(env = "_APP_WORKERS_NUM", path = "queue.concurrency", Range::new(1, i64::MAX), default = 8)]
    concurrency: u64,
    #[key(env = "_APP_WORKER_PREFETCH", path = "queue.prefetch", Range::new(0, i64::MAX))]
    prefetch: Option<u64>,
    #[key(env = "_APP_WORKER_MAX_IN_FLIGHT", path = "queue.max_in_flight", Range::new(1, i64::MAX))]
    max_in_flight: Option<u64>,
}

impl Config {
    fn queue_name(&self) -> &str {
        self.queue_override.as_deref().filter(|name| !name.is_empty()).unwrap_or(&self.queue_name)
    }

    fn dsn(&self, fallback: String) -> Result<String, Failure> {
        let own = self.connection.as_ref().map_or("", |dsn| utopia_dsn::list::unnamed(dsn.expose()));
        if own.contains("://") {
            return Ok(own.to_owned());
        }
        let connections = self.connections.as_ref().map_or("", |list| list.expose());
        if !own.is_empty() {
            return utopia_dsn::list::find(connections, own).map(str::to_owned).ok_or_else(|| {
                Failure::new("process.start", "Alerts queue connection is missing from _APP_CONNECTIONS_QUEUE")
            });
        }
        Ok(match utopia_dsn::list::named(connections, "queue") {
            "" => fallback,
            dsn => dsn.to_owned(),
        })
    }

    fn consume(&self) -> Consume {
        let concurrency = usize::try_from(self.concurrency).unwrap_or(usize::MAX);
        let prefetch = self.prefetch.and_then(|value| usize::try_from(value).ok()).unwrap_or(concurrency);
        let max_in_flight = self
            .max_in_flight
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or_else(|| concurrency.saturating_add(prefetch));
        let concurrency = concurrency.min(max_in_flight);
        Consume::fixed(concurrency, prefetch.min(max_in_flight - concurrency))
    }
}

fn main() -> ExitCode {
    let config: Config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(error) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            let span = Span::new("process.start");
            span.set("queue.name", QUEUE);
            span.finish_with(None, Some(Failure::from_error(&error)));
            return ExitCode::FAILURE;
        }
    };
    Span::set_storage(Some(Arc::new(Task::new())));
    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = appwrite_worker::span(&config.worker, config.queue_name(), "process.start");
    let meters = match appwrite_worker::meters(&config.worker, SERVICE) {
        Ok(meters) => meters,
        Err(error) => {
            start.finish_with(None, Some(error));
            Span::flush(FLUSH);
            return ExitCode::FAILURE;
        }
    };
    let telemetry = appwrite_worker::telemetry(meters.as_ref());
    let code = match serve(&config, &start, telemetry) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            start.finish_with(None, Some(error));
            ExitCode::FAILURE
        }
    };
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    Span::flush(FLUSH);
    code
}

fn serve(config: &Config, start: &Span, telemetry: Arc<dyn appwrite_worker::Telemetry>) -> Result<(), Failure> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| Failure::from_error(&error))?;
    let result = runtime.block_on(async {
        let stop = utopia_queue::shutdown().map_err(|error| Failure::from_error(&error))?;
        let mut core = appwrite_core::config::Config::from_env();
        core.telemetry_service = SERVICE.to_owned();
        let dsn = config.dsn(core.redis.queue.url())?;
        let config_directory = core.asset("app/config");
        let registry = read_json(&config_directory.join("alerts.json"))?;
        let regions = read_json(&config_directory.join("regions.json"))?;
        let lag = std::env::var("_APP_ALERTS_USAGE_LAG")
            .ok()
            .and_then(|value| value.trim().parse::<f64>().ok())
            .filter(|value| value.is_finite())
            .map_or(120, |value| value as i64);
        let meter = if core.usage_stats {
            utopia_clickhouse::Client::from_dsn(&appwrite_core::config::usage_dsn())
                .ok()
                .map(|client| Meter::new(client, registry.clone(), lag))
        } else {
            None
        };
        let state = State::new_with_telemetry(core, Arc::new(DefaultHooks), Some(telemetry))
            .await
            .map_err(|error| Failure::from_error(error.as_ref()))?;
        let handler = Handler::new(Arc::new(state), registry, regions, config_directory, meter);
        let worker = Worker::connect(&dsn, config.queue_name()).await.map_err(|error| Failure::from_error(&error))?;

        start.finish();
        let action = format!("worker.{}", config.queue_name());
        worker
            .run(
                config.consume(),
                stop,
                |error| {
                    appwrite_worker::span(&config.worker, config.queue_name(), &action)
                        .finish_with(None, Some(Failure::from_error(&error)))
                },
                async |delivery| Task::scope(handle(config, &handler, &action, delivery)).await,
            )
            .await;
        appwrite_worker::span(&config.worker, config.queue_name(), "process.stop").finish();
        Ok(())
    });
    drop(runtime);
    result
}

fn read_json(path: &Path) -> Result<Value, Failure> {
    let bytes = std::fs::read(path).map_err(|error| Failure::from_error(&error))?;
    serde_json::from_slice(&bytes).map_err(|error| Failure::from_error(&error))
}

async fn handle(
    config: &Config,
    handler: &Handler,
    action: &str,
    delivery: &Delivery,
) -> Result<(), utopia_queue::Failure> {
    let span = Span::init(action, None);
    span.set("queue.name", config.queue_name());
    if let Some(region) = &config.worker.region {
        span.set("region", region.as_str());
    }
    span.set("message.id", delivery.envelope.pid.as_str());
    span.set("message.attempt", i64::try_from(delivery.attempts.saturating_add(1)).unwrap_or(i64::MAX));
    let job = match serde_json::from_value::<Job>(delivery.envelope.payload.clone()) {
        Ok(job) => job,
        Err(error) => {
            span.finish_with(None, Some(Failure::from_error(&error)));
            return Err(utopia_queue::Failure::Retry);
        }
    };
    match handler.process(&job).await {
        Ok(()) => {
            span.finish();
            Ok(())
        }
        Err(error) => {
            span.finish_with(None, Some(Failure::from_error(&error)));
            Err(utopia_queue::Failure::Retry)
        }
    }
}
