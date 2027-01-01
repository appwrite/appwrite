#![forbid(unsafe_code)]

pub mod callback;
pub mod deployment;
pub mod effects;
pub mod redaction;
pub mod rules;
pub mod runner;
pub mod state;
pub mod storage;

pub mod config;

pub use appwrite_executor::multipart;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

pub use appwrite_core::config::Config as PlatformConfig;
pub use appwrite_core::platform::DefaultHooks;
use appwrite_core::platform::{Hooks, State};
use utopia_queue::{Consume, Delivery, Failure as QueueFailure, Publisher, Worker};
use utopia_span::{Failure, Span, Stdout, Task};

use config::Config;
use effects::{Appwrite, Extension};
use runner::{Completion, Runner};

pub fn main<E: Extension>(
    platform: PlatformConfig,
    hooks: Arc<dyn Hooks>,
    extension: impl AsyncFnOnce(Arc<State>) -> Result<E, Failure>,
) -> ExitCode {
    let config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(error) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            Span::new("process.start").finish_with(None, Some(Failure::new("configuration", error.to_string())));
            return ExitCode::FAILURE;
        }
    };
    run(config, platform, hooks, extension)
}

pub fn run<E: Extension>(
    config: Config,
    platform: PlatformConfig,
    hooks: Arc<dyn Hooks>,
    extension: impl AsyncFnOnce(Arc<State>) -> Result<E, Failure>,
) -> ExitCode {
    Span::set_storage(Some(Arc::new(Task::new())));
    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = span(&config, "process.start");
    let served = serve(&config, platform, hooks, extension, &start);
    let status = match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            start.finish_with(None, Some(failure));
            ExitCode::FAILURE
        }
    };
    Span::flush(Duration::from_secs(2));
    status
}

fn serve<E: Extension>(
    config: &Config,
    platform: PlatformConfig,
    hooks: Arc<dyn Hooks>,
    extension: impl AsyncFnOnce(Arc<State>) -> Result<E, Failure>,
    start: &Span,
) -> Result<(), Failure> {
    let meters = appwrite_worker::meters(&config.worker, "jobs")?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| Failure::from_error(&error))?;
    let served = runtime.block_on(async {
        let dsn = config.dsn(&platform).map_err(|error| Failure::new("configuration", error))?.into_owned();
        let state =
            Arc::new(State::new(platform, hooks).await.map_err(|error| Failure::new("platform", error.to_string()))?);
        if state.is_shadow() {
            return Err(Failure::new(
                "configuration",
                "The jobs worker cannot consume while Appwrite is in shadow mode",
            ));
        }
        let effects = Appwrite::new(state.clone(), extension(state.clone()).await?);
        let runner = Runner::new(state, effects);
        let publisher = Publisher::connect(&dsn).await.map_err(|error| Failure::new("queue", error.to_string()))?;
        let max_attempts = utopia_dsn::Dsn::parse(&dsn)
            .ok()
            .filter(|dsn| dsn.scheme() == "nats")
            .and_then(|dsn| utopia_queue::Provision::from_dsn(&dsn).ok())
            .map(|provision| provision.max_deliver);
        let worker =
            Worker::connect(&dsn, config.queue()).await.map_err(|error| Failure::new("queue", error.to_string()))?;
        let stop = utopia_queue::shutdown().map_err(|error| Failure::from_error(&error))?;
        let concurrency = config.concurrency.max(1);
        let prefetch = config.prefetch.unwrap_or(concurrency);
        let prefetch = prefetch.min(config.max_in_flight.unwrap_or(usize::MAX).saturating_sub(concurrency));
        let timeout = Duration::try_from_secs_f64(config.shutdown_timeout)
            .ok()
            .filter(|duration| !duration.is_zero())
            .ok_or_else(|| {
                Failure::new("configuration", "Jobs shutdown timeout must be a positive number of seconds")
            })?;
        start.finish();
        let stopping = tokio::sync::Notify::new();
        let stopping_signal = async {
            stop.await;
            stopping.notify_one();
        };
        let work = worker.run(
            Consume::fixed(concurrency, prefetch),
            stopping_signal,
            |error| span(config, "worker.jobs").finish_with(None, Some(Failure::from_error(&error))),
            async |delivery| Task::scope(handle(config, &runner, &publisher, delivery, max_attempts)).await,
        );
        tokio::select! {
            _ = work => {}
            _ = async { stopping.notified().await; tokio::time::sleep(timeout).await; } => {
                span(config, "process.stop").finish_with(None, Some(Failure::new("jobs", "Shutdown deadline elapsed")));
                return Ok(());
            }
        }
        span(config, "process.stop").finish();
        Ok(())
    });
    drop(runtime);
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    served
}

fn span(config: &Config, action: &str) -> Span {
    appwrite_worker::span(&config.worker, config.queue(), action)
}

async fn handle(
    config: &Config,
    runner: &Runner<Appwrite<impl Extension>>,
    publisher: &Publisher,
    delivery: &Delivery,
    max_attempts: Option<u64>,
) -> Result<(), QueueFailure> {
    let traceparent = delivery.envelope.payload.get("traceparent").and_then(serde_json::Value::as_str);
    let action =
        if config.worker.edition == "cloud" { "worker.jobs".to_owned() } else { format!("worker.{}", config.queue()) };
    let span = Span::init(action, traceparent);
    span.set("queue.name", config.queue());
    if let Some(region) = &config.worker.region {
        span.set("region", region.as_str());
    }
    span.set("message.id", delivery.envelope.pid.as_str());
    span.set("message.attempt", (delivery.attempts + 1) as f64);
    if let Some(max) = max_attempts {
        span.set("message.max_attempts", max as f64);
    }
    let result = runner.handle(&delivery.envelope.payload, &span).await;
    match result {
        Ok(Completion::Applied) => {
            span.set("outcome", "success");
            span.finish();
            Ok(())
        }
        Ok(Completion::Skipped) => {
            span.set("outcome", "skipped");
            span.finish();
            Ok(())
        }
        Ok(Completion::Requeue) => {
            match publisher.publish_connected(config.queue(), &delivery.envelope.payload).await {
                Ok(_) => {
                    span.set("outcome", "success");
                    span.finish();
                    Ok(())
                }
                Err(error) => delivery_failure(&span, delivery, error, QueueFailure::Retry),
            }
        }
        Ok(Completion::Permanent(error)) => delivery_failure(&span, delivery, error, QueueFailure::Permanent),
        Err(error) => delivery_failure(&span, delivery, error, QueueFailure::Retry),
    }
}

fn delivery_failure(
    span: &Span,
    delivery: &Delivery,
    error: impl std::fmt::Display,
    failure: QueueFailure,
) -> Result<(), QueueFailure> {
    let terminal = failure == QueueFailure::Permanent || delivery.is_last_attempt;
    span.set("outcome", if terminal { "failed" } else { "retry" });
    span.set("reason", "exception");
    span.finish_with(None, Some(Failure::new("worker.jobs", error.to_string())));
    Err(failure)
}
