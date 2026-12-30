//! Schedules active projects for resource usage counting (`v1-stats-resources`) and samples
//! realtime connection concurrency into ClickHouse (`projects_usage_gauges`), matching
//! `Appwrite\Platform\Tasks\StatsResources`.
//!
//! Configuration is [`config::Config`]: the environment, over an optional YAML file named as the
//! first positional argument, with an optional `--interval` flag. A missing or invalid setting
//! stops the task at startup.
//!
//! Downstream editions can extend the scheduler without forking CE code by calling [`run_with`]
//! with custom [`Defaults`] and a `utopia_schedule::Source` decorator (mirroring PHP's
//! `StatsResources::source()` extension method), or by configuring the generic environment knobs
//! (`_APP_DATABASE_PLATFORM_NAMESPACE`, `_APP_STATS_RESOURCES_EXTRA_PROJECTS`,
//! `_APP_USAGE_READINESS_CHECK`).

pub mod concurrency;
pub mod config;
pub mod dispatch;
pub mod projects;
pub mod queue;
pub mod source;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use time::OffsetDateTime;
use utopia_schedule::{MemoryStore, Options, Scheduler, Source, SystemClock};
use utopia_span::{Failure, Span, Stdout};
use utopia_telemetry::{NoTelemetry, OpenTelemetry};

use crate::concurrency::ClickHouseUsageStore;
use crate::config::{Config, DEFAULT_PLATFORM_NAMESPACE, DEFAULT_QUEUE_NAME};
use crate::projects::PlatformProjectLister;
use crate::queue::UtopiaStatsQueue;
use crate::source::{ScheduleItem, StatsSource};

/// Service name reported to OpenTelemetry (`app/cli.php` passes `$taskName = "stats-resources"`).
const SERVICE: &str = "stats-resources";
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

/// Edition-overridable defaults applied when the corresponding environment variables are unset.
#[derive(Debug, Clone, Copy)]
pub struct Defaults {
    /// Default platform projects table prefix when `_APP_DATABASE_PLATFORM_NAMESPACE` is unset.
    pub platform_namespace: &'static str,
    /// Default ClickHouse schema readiness check setting when `_APP_USAGE_READINESS_CHECK` is unset.
    pub readiness_check: bool,
}

impl Default for Defaults {
    fn default() -> Self {
        Self { platform_namespace: DEFAULT_PLATFORM_NAMESPACE, readiness_check: true }
    }
}

/// Runs `task-stats-resources` with standard Appwrite defaults and no source decorator.
pub fn run() -> ExitCode {
    run_with(Defaults::default(), |source, _| source)
}

/// Runs `task-stats-resources` with custom [`Defaults`] and a [`Source`] decorator extension point.
pub fn run_with<S, F>(defaults: Defaults, extend_source: F) -> ExitCode
where
    S: Source<Payload = ScheduleItem> + 'static,
    F: FnOnce(StatsSource<PlatformProjectLister>, &Config) -> S,
{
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
                Ok(otlp) => {
                    otlp.install();
                    Some(otlp)
                }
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

        let (lister, usage_store, queue) = match connect(&config, defaults, &queue_name).await {
            Ok(clients) => clients,
            Err(error) => {
                start.finish_with(None, Some(error));
                return ExitCode::FAILURE;
            }
        };

        let interval = Duration::from_secs(config.interval);
        let base_source = StatsSource::new(Arc::new(lister), config.region(), config.interval, config.extra_projects());
        let source = extend_source(base_source, &config);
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
    defaults: Defaults,
    queue_name: &str,
) -> Result<(PlatformProjectLister, ClickHouseUsageStore, UtopiaStatsQueue), Failure> {
    let console_dsn = config.console_db_dsn();
    let namespace = config.platform_namespace_or(defaults.platform_namespace);
    let lister = PlatformProjectLister::connect(&console_dsn, &namespace)
        .await
        .map_err(|err| Failure::new("process.start", err))?;

    let usage_dsn =
        config.usage_db_dsn().ok_or_else(|| Failure::new("process.start", "missing _APP_CONNECTIONS_DB_USAGE"))?;
    let check_readiness = config.readiness_check_enabled(defaults.readiness_check);
    let usage_store = ClickHouseUsageStore::from_dsn(&usage_dsn, check_readiness)
        .map_err(|err| Failure::new("process.start", err))?;

    let queue_dsn = config.queue_dsn().map_err(|err| Failure::new("process.start", err))?;
    let queue =
        UtopiaStatsQueue::connect(&queue_dsn, queue_name).await.map_err(|err| Failure::new("process.start", err))?;

    Ok((lister, usage_store, queue))
}
