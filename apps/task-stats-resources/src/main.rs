//! Schedules active projects for resource usage counting (`v1-stats-resources`) and samples
//! realtime connection concurrency into ClickHouse (`projects_usage_gauges`), matching
//! `Appwrite\Platform\Tasks\StatsResources` (CE) and `Appwrite\Cloud\Platform\Tasks\StatsResources`
//! (Cloud).
//!
//! Configuration is [`config::Config`]: the environment, over an optional YAML file named as the
//! first positional argument, with an optional `--interval` flag. A missing or invalid setting
//! stops the task at startup.
//!
//! Spans flow through `utopia-span` (stdout + optional Sentry), and scheduler golden-signal
//! metrics (`schedule.dispatch.delay`, `schedule.tick.duration`, `schedule.reconcile.duration`,
//! `schedule.dispatch.total`, `schedule.error.total`, `schedule.entries`, `schedule.lag`) are
//! exported via `utopia-telemetry::OpenTelemetry` when `_APP_TELEMETRY_ENDPOINT_METRICS` is set.

mod concurrency;
mod config;
mod dispatch;
mod projects;
mod queue;
mod source;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use time::OffsetDateTime;
use utopia_schedule::{MemoryStore, Options, Scheduler, SystemClock};
use utopia_span::{Failure, Span, Stdout};
use utopia_telemetry::{NoTelemetry, OpenTelemetry};

use crate::concurrency::ClickHouseUsageStore;
use crate::config::{Config, DEFAULT_QUEUE_NAME};
use crate::projects::PlatformProjectLister;
use crate::queue::UtopiaStatsQueue;
use crate::source::{REGION_MANAGER, StatsSource};

/// Service name reported to OpenTelemetry (`app/cli.php` passes `$taskName = "stats-resources"`).
const SERVICE: &str = "stats-resources";
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    let config = match Config::load_from_args(std::env::args_os()) {
        Ok(config) => config,
        Err(error) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            let start = Span::new("process.start");
            start.set("queue.name", DEFAULT_QUEUE_NAME);
            start.finish_with(None, Some(Failure::new("process.start", error)));
            return ExitCode::FAILURE;
        }
    };

    let queue_name = config.queue_name().to_owned();
    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = appwrite_worker::span(&config.worker, &queue_name, "process.start");

    if !config.usage_enabled() {
        start.set("usage.stats", "disabled");
        start.finish();
        Span::flush(SENTRY_FLUSH);
        return ExitCode::SUCCESS;
    }

    // Outside the Tokio runtime: the OTLP exporter's blocking HTTP client runs its own.
    let telemetry = match config.worker.metrics.as_deref() {
        Some(endpoint) => {
            let instance = config.worker.hostname.as_deref().unwrap_or("");
            match OpenTelemetry::new(endpoint, &config.worker.edition, SERVICE, instance) {
                Ok(otlp) => Some(otlp),
                Err(error) => {
                    start.finish_with(None, Some(Failure::from_error(&error)));
                    Span::flush(SENTRY_FLUSH);
                    return ExitCode::FAILURE;
                }
            }
        }
        None => None,
    };

    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            start.finish_with(None, Some(Failure::from_error(&error)));
            if let Some(otlp) = telemetry {
                let _ = otlp.shutdown();
            }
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

        let (lister, usage_store, queue) = match connect(&config, &queue_name).await {
            Ok(clients) => clients,
            Err(error) => {
                start.finish_with(None, Some(error));
                return ExitCode::FAILURE;
            }
        };

        let interval = Duration::from_secs(config.interval);
        let include_console = config.is_cloud() && config.region() == REGION_MANAGER;
        let source = StatsSource::new(Arc::new(lister), config.region(), config.interval, include_console);
        let options = Options {
            tick: Duration::from_secs(1),
            sync: Duration::from_secs(config.interval.min(60)),
            snapshot: Some(interval),
            ..Options::default()
        };

        let scheduler = match Scheduler::new(source, MemoryStore::new(), SystemClock, options) {
            Ok(scheduler) => scheduler,
            Err(error) => {
                start.finish_with(None, Some(Failure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };

        let scheduler = match &telemetry {
            Some(otlp) => scheduler.with_telemetry(otlp),
            None => scheduler.with_telemetry(&NoTelemetry),
        };

        let reconcile_worker = config.worker.clone();
        let reconcile_queue = queue_name.clone();
        let mut scheduler = scheduler.on_error(move |error, row| {
            let span = appwrite_worker::span(&reconcile_worker, &reconcile_queue, "schedule.stats.reconcile");
            if let Some(row) = row {
                span.set("schedule.id", row.id.as_str());
            }
            span.finish_with(None, Some(Failure::from_error(error)));
        });

        start.finish();

        let worker_cfg = &config.worker;
        let result = scheduler
            .run(
                async |occurrences| {
                    dispatch::dispatch(
                        occurrences,
                        &queue,
                        &usage_store,
                        worker_cfg,
                        &queue_name,
                        config.interval,
                        OffsetDateTime::now_utc,
                    )
                    .await;
                    Ok(())
                },
                stop,
            )
            .await;

        match result {
            Ok(()) => {
                appwrite_worker::span(&config.worker, &queue_name, "process.stop").finish();
                ExitCode::SUCCESS
            }
            Err(error) => {
                appwrite_worker::span(&config.worker, &queue_name, "schedule.stats.stopped")
                    .finish_with(None, Some(Failure::from_error(&error)));
                ExitCode::FAILURE
            }
        }
    });

    drop(runtime);
    if let Some(otlp) = telemetry {
        let _ = otlp.shutdown();
    }
    Span::flush(SENTRY_FLUSH);
    code
}

async fn connect(
    config: &Config,
    queue_name: &str,
) -> Result<(PlatformProjectLister, ClickHouseUsageStore, UtopiaStatsQueue), Failure> {
    let console_dsn = config.console_db_dsn();
    let namespace = config.platform_namespace();
    let lister = PlatformProjectLister::connect(&console_dsn, &namespace)
        .await
        .map_err(|err| Failure::new("process.start", err))?;

    let usage_dsn =
        config.usage_db_dsn().ok_or_else(|| Failure::new("process.start", "missing _APP_CONNECTIONS_DB_USAGE"))?;
    let usage_store = ClickHouseUsageStore::from_dsn(&usage_dsn, !config.is_cloud())
        .map_err(|err| Failure::new("process.start", err))?;

    let queue_dsn = config.queue_dsn().map_err(|err| Failure::new("process.start", err))?;
    let queue =
        UtopiaStatsQueue::connect(&queue_dsn, queue_name).await.map_err(|err| Failure::new("process.start", err))?;

    Ok((lister, usage_store, queue))
}
