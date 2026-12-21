//! Schedules one-shot delayed function executions onto `v1-functions`, matching
//! `Appwrite\Platform\Tasks\ScheduleExecutions`.
//!
//! Configuration is [`config::Config`]: the environment over an optional YAML file named as the
//! first positional argument. A missing or invalid setting stops the task at startup.
//!
//! Downstream editions can plug in custom blocking and pre-publish policies without adding
//! edition-specific code to CE by calling [`run_with`] with custom [`Defaults`] and a custom
//! [`source::ExecutionPolicy`] builder.

pub mod config;
pub mod datetime;
pub mod db;
pub mod dispatch;
pub mod queue;
pub mod source;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use time::OffsetDateTime;
use utopia_schedule::{Options, RedisStore, Scheduler, SystemClock};
use utopia_span::{Failure, Span, Stdout};
use utopia_telemetry::{NoTelemetry, OpenTelemetry};

use crate::config::{Config, DEFAULT_PLATFORM_NAMESPACE, DEFAULT_QUEUE_NAME, LockRedisConfig};
use crate::db::PlatformExecutionStore;
use crate::queue::UtopiaExecutionQueue;
use crate::source::{DefaultExecutionPolicy, ExecutionPolicy, ExecutionsSource};

/// Service name reported to OpenTelemetry (`ScheduleExecutions::getName()`).
const SERVICE: &str = "schedule-executions";
/// Seconds between incremental reconciliations (`ScheduleExecutions::UPDATE_TIMER`).
const SYNC_INTERVAL: Duration = Duration::from_secs(3);
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

/// Edition-overridable defaults applied when the corresponding environment variables are unset.
#[derive(Debug, Clone, Copy)]
pub struct Defaults {
    /// Default platform tables prefix when `_APP_DATABASE_PLATFORM_NAMESPACE` is unset.
    pub platform_namespace: &'static str,
}

impl Default for Defaults {
    fn default() -> Self {
        Self { platform_namespace: DEFAULT_PLATFORM_NAMESPACE }
    }
}

/// Read-only context handed to a custom [`ExecutionPolicy`] builder in [`run_with`].
pub struct PolicyContext<'a> {
    /// Loaded runtime configuration.
    pub config: &'a Config,
    /// Resolved platform table namespace (e.g. `_console`).
    pub platform_namespace: &'a str,
    /// Resolved console database DSN.
    pub console_dsn: &'a str,
    #[cfg(feature = "mysql")]
    store: &'a PlatformExecutionStore,
}

impl<'a> PolicyContext<'a> {
    /// Returns the shared MySQL connection pool when the console DB is MySQL/MariaDB.
    #[cfg(feature = "mysql")]
    pub fn mysql_pool(&self) -> Option<&'a mysql_async::Pool> {
        self.store.mysql_pool()
    }

    /// Returns the MySQL database name when the console DB is MySQL/MariaDB.
    #[cfg(feature = "mysql")]
    pub fn mysql_database(&self) -> Option<&'a str> {
        self.store.mysql_database()
    }
}

/// Runs `task-schedule-executions` with standard Appwrite defaults and [`DefaultExecutionPolicy`].
pub fn run() -> ExitCode {
    run_with(Defaults::default(), async |_ctx| Ok(DefaultExecutionPolicy))
}

/// Runs `task-schedule-executions` with custom [`Defaults`] and a pluggable [`ExecutionPolicy`].
pub fn run_with<P, F>(defaults: Defaults, build_policy: F) -> ExitCode
where
    P: ExecutionPolicy + 'static,
    F: AsyncFnOnce(&PolicyContext<'_>) -> Result<P, String>,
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

        let console_dsn = config.console_db_dsn();
        let namespace = config.platform_namespace_or(defaults.platform_namespace);

        let (store, claim_store, queue) = match connect(&config, &console_dsn, &namespace, &queue_name).await {
            Ok(clients) => clients,
            Err(error) => {
                start.finish_with(None, Some(error));
                return ExitCode::FAILURE;
            }
        };

        let policy_ctx = PolicyContext {
            config: &config,
            platform_namespace: &namespace,
            console_dsn: &console_dsn,
            #[cfg(feature = "mysql")]
            store: &store,
        };
        let policy = match build_policy(&policy_ctx).await {
            Ok(policy) => Arc::new(policy),
            Err(error) => {
                start.finish_with(None, Some(Failure::new("process.start", error)));
                return ExitCode::FAILURE;
            }
        };

        let store = Arc::new(store);
        let region = config.region().to_owned();
        let platform = config.platform_payload();
        let source = ExecutionsSource::new(Arc::clone(&store), Arc::clone(&policy), region);

        let options = Options { sync: SYNC_INTERVAL, ..Options::default() };
        let scheduler = match Scheduler::new(source, claim_store, SystemClock, options) {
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
            let span = appwrite_worker::span(&reconcile_worker, &reconcile_queue, "schedule.executions.reconcile");
            if let Some(row) = row {
                span.set("project.id", row.data.project_id.as_str());
                span.set("resource.id", row.data.resource_id.as_str());
                span.set("schedule.id", row.data.id.as_str());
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
                        policy.as_ref(),
                        &platform,
                        worker_cfg,
                        &queue_name,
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
                appwrite_worker::span(&config.worker, &queue_name, "schedule.executions.stopped")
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
    console_dsn: &str,
    namespace: &str,
    queue_name: &str,
) -> Result<(PlatformExecutionStore, RedisStore<ConnectionManager>, UtopiaExecutionQueue), Failure> {
    let store = PlatformExecutionStore::connect(console_dsn, namespace)
        .await
        .map_err(|err| Failure::new("process.start", err))?;

    let lock_cfg = config.lock_redis().map_err(|err| Failure::new("process.start", err))?;
    let claim_conn = connect_lock_redis(&lock_cfg).await.map_err(|err| Failure::new("process.start", err))?;
    let claim_key = format!("{SERVICE}:{}", config.region());
    let claim_store = RedisStore::new(claim_conn, claim_key);

    let queue_dsn = config.queue_dsn().map_err(|err| Failure::new("process.start", err))?;
    let queue = UtopiaExecutionQueue::connect(&queue_dsn, queue_name)
        .await
        .map_err(|err| Failure::new("process.start", err))?;

    Ok((store, claim_store, queue))
}

async fn connect_lock_redis(cfg: &LockRedisConfig) -> Result<ConnectionManager, String> {
    let client = redis::Client::open(cfg.url.as_str()).map_err(|err| format!("Invalid lock Redis URL: {err}"))?;
    let mut manager_cfg = ConnectionManagerConfig::new();
    if let Some(timeout) = cfg.connect_timeout {
        manager_cfg = manager_cfg.set_connection_timeout(Some(timeout));
    }
    if let Some(timeout) = cfg.response_timeout {
        manager_cfg = manager_cfg.set_response_timeout(Some(timeout));
    }
    ConnectionManager::new_with_config(client, manager_cfg)
        .await
        .map_err(|err| format!("Failed to connect lock Redis: {err}"))
}
