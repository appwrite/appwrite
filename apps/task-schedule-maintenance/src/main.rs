//! The maintenance schedulers. The inactive cohort's publishes, every interval of its cycle, the slot
//! that falls due to the maintenance queue, where the maintenance worker sweeps that slot's projects.
//! The active cohort's publishes each project to the deletes queue at its own second of the period.
//!
//! Replicas share a claim per cohort in Redis, so one of them publishes and the others stand by. A
//! replica that takes over resumes at the watermark its predecessor committed: a slot missed while
//! none could publish is caught up for a whole cycle, an active project for up to five minutes. The
//! queues are NATS JetStream or Redis, wherever the install publishes them.
//!
//! Configuration is [`config::Config`]: the environment, over the YAML file named as the first
//! argument, if there is one. A value that is not valid stops the schedulers at their start.
//!
//! Spans go to stdout through utopia-span: `process.start`, `process.stop`, one
//! `schedule.maintenance.publish` per slot, `schedule.maintenance.backpressure` when active projects
//! are skipped, `schedule.maintenance.reconcile` when they cannot be read, and
//! `schedule.maintenance.error` for the failure that ended the process.

mod active;
mod config;
mod dispatch;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use utopia_queue::Publisher;
use utopia_schedule::{Error, Options, RedisStore, Scheduler, Source, SystemClock};
use utopia_span::{Failure, Level, Span, Stdout};
use utopia_telemetry::{NoTelemetry, OpenTelemetry, Telemetry};

use crate::active::{Projects, Refused};
use crate::config::Config;
use crate::dispatch::{Cycle, Dispatcher, Slots};

/// What the process is called: its metrics' `service.name`, and the prefix of its claims' keys.
const SERVICE: &str = "schedule-maintenance";
/// The active cohort's scheduler, which would otherwise overwrite the other's gauges.
const ACTIVE: &str = "schedule-maintenance-active";
/// How long a crashed leader holds the claim: a stopped one releases it. Well above a tick and a
/// catch-up burst.
const LEASE: Duration = Duration::from_secs(60);
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

type Loop<S> = Scheduler<S, RedisStore, SystemClock>;

/// What one cohort's scheduler runs on.
struct Cohort<S: Source> {
    name: &'static str,
    scheduler: Loop<S>,
    publisher: Publisher,
}

fn main() -> ExitCode {
    let config: Config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(errors) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            Span::new("process.start").finish_with(None, Some(Failure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };
    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = span(&config, "process.start");
    let code = match serve(&config, &start) {
        Ok(code) => code,
        Err(failure) => {
            start.finish_with(None, Some(failure));
            ExitCode::FAILURE
        }
    };
    Span::flush(SENTRY_FLUSH);
    code
}

/// Connects, finishes `start`, and publishes until the process is told to stop. An error is what
/// kept the scheduler from starting.
fn serve(config: &Config, start: &Span) -> Result<ExitCode, Failure> {
    let inactive_telemetry = telemetry(config, SERVICE);
    let active_telemetry = telemetry(config, ACTIVE);
    // What the libraries record themselves, such as a failed publish.
    if let Some(telemetry) = &inactive_telemetry {
        telemetry.install();
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| Failure::from_error(&error))?;
    let served = runtime.block_on(async {
        let stop = utopia_queue::shutdown().map_err(|error| Failure::from_error(&error))?;
        let cycle = Cycle::new(config.period);
        let inactive = inactive(config, cycle, metrics(&inactive_telemetry)).await?;
        let active = active(config, metrics(&active_telemetry)).await?;
        start.finish();
        Ok(run(config, inactive, Dispatcher::new(cycle, config.region()), active, stop).await)
    });
    drop(runtime);
    // Exports what was recorded since the last minute's export.
    for telemetry in [inactive_telemetry, active_telemetry].into_iter().flatten() {
        telemetry.shutdown();
    }
    served
}

/// A span with what every span of the process carries.
fn span(config: &Config, action: &str) -> Span {
    appwrite_worker::span(&config.worker, config.queue.name.as_str(), action)
}

/// A span with what every span of a cohort carries.
fn cohort_span(config: &Config, cohort: &'static str, action: &str) -> Span {
    let queue = if cohort == active::COHORT { &config.deletes.name } else { &config.queue.name };
    let span = appwrite_worker::span(&config.worker, queue.as_str(), action);
    span.set("cohort", cohort);
    span
}

/// Where a scheduler's metrics go: the install's OTLP endpoint, as `service` in the namespace of the
/// edition. Without an endpoint they are not recorded, nor when it cannot be used: metrics are not
/// worth stopping maintenance for.
fn telemetry(config: &Config, service: &'static str) -> Option<OpenTelemetry> {
    let endpoint = config.worker.metrics.as_deref()?;
    let instance = config.worker.hostname.as_deref().unwrap_or_default();
    OpenTelemetry::new(endpoint, &config.worker.edition, service, instance)
        .inspect_err(|error| span(config, "telemetry.error").finish_with(None, Some(Failure::from_error(error))))
        .ok()
}

fn metrics(telemetry: &Option<OpenTelemetry>) -> &dyn Telemetry {
    telemetry.as_ref().map_or(&NoTelemetry, |telemetry| telemetry)
}

/// This replica's identity in the claim.
fn token(config: &Config) -> String {
    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);
    let random: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}:{}:{random}", config.worker.hostname.as_deref().unwrap_or("localhost"), std::process::id())
}

/// A failure to start.
fn unready(error: impl std::fmt::Display) -> Failure {
    Failure::new("process.start", error.to_string())
}

/// `source`'s scheduler on the claim `<service>-<region>`, publishing to the queue connection `queue`.
async fn cohort<S: Source>(
    config: &Config,
    name: &'static str,
    service: &'static str,
    source: S,
    options: Options,
    queue: Result<String, String>,
    telemetry: &dyn Telemetry,
) -> Result<Cohort<S>, Failure> {
    let lock = config.lock_redis().map_err(unready)?;
    let store = RedisStore::connect_config(&lock, format!("{service}-{}", config.region()))
        .await
        .map_err(|error| Failure::from_error(&error))?;
    let publisher = Publisher::connect(&queue.map_err(unready)?).await.map_err(|error| Failure::from_error(&error))?;
    let options = Options { lease: Some(LEASE), token: Some(token(config)), ..options };
    let scheduler = Scheduler::new(source, store, SystemClock, options).map_err(|error| Failure::from_error(&error))?;
    Ok(Cohort { name, scheduler: scheduler.with_telemetry(telemetry), publisher })
}

async fn inactive(config: &Config, cycle: Cycle, telemetry: &dyn Telemetry) -> Result<Cohort<Slots>, Failure> {
    // Moments missed while no replica could publish are caught up for a whole cycle: each one is
    // a slot that would otherwise wait for its next turn. The worker drops a moment a newer one
    // for its slot has superseded.
    let options = Options { recover: Some(cycle.length()), ..Options::default() };
    cohort(config, "inactive", SERVICE, Slots(cycle), options, config.queue_dsn(), telemetry).await
}

async fn active(config: &Config, telemetry: &dyn Telemetry) -> Result<Cohort<Projects>, Failure> {
    let database = active::connect(&config.database_dsn(), config.namespace()).map_err(unready)?;
    let source = Projects::new(database, config.active_period, config.region());
    let options = active::options(config.active_period);
    let mut cohort = cohort(config, active::COHORT, ACTIVE, source, options, config.deletes_dsn(), telemetry).await?;
    // Projects that cannot be read leave the known ones on schedule: the next sync reads them again.
    let worker = config.worker.clone();
    let queue = config.deletes.name.clone();
    cohort.scheduler = cohort.scheduler.on_error(move |error, _| {
        let span = appwrite_worker::span(&worker, &queue, "schedule.maintenance.reconcile");
        span.set("cohort", active::COHORT);
        span.finish_with(None, Some(Failure::from_error(error)));
    });
    Ok(cohort)
}

/// Publishes both cohorts until `stop`. A run that fails (Redis or a queue is unreachable) ends the
/// process, as it does the other Rust schedulers: a connection that went silent never reopens by
/// itself, and the restarted process resumes at the watermarks in Redis. The other cohort stops as
/// on a signal, so it releases its claim.
async fn run(
    config: &Config,
    inactive: Cohort<Slots>,
    slots: Dispatcher,
    active: Cohort<Projects>,
    stop: impl Future<Output = ()>,
) -> ExitCode {
    let halt = tokio::sync::watch::Sender::new(false);
    let halted = || {
        let mut halted = halt.subscribe();
        async move {
            // An error is a sender gone, which outlives both runs.
            let _ = halted.wait_for(|halted| *halted).await;
        }
    };
    let end = |cohort: &'static str, result: Result<(), Error>| {
        halt.send_replace(true);
        result
            .inspect_err(|error| {
                cohort_span(config, cohort, "schedule.maintenance.error")
                    .finish_with(None, Some(Failure::from_error(error)));
            })
            .is_ok()
    };
    let runs = async {
        tokio::join!(async { end(inactive.name, publish_slots(config, inactive, slots, halted()).await) }, async {
            end(active::COHORT, publish_projects(config, active, halted()).await)
        },)
    };
    let signal = async {
        stop.await;
        halt.send_replace(true);
        std::future::pending::<()>().await;
    };
    let ended = tokio::select! {
        ended = runs => ended,
        () = signal => unreachable!("a signal only stops the runs"),
    };
    if ended != (true, true) {
        return ExitCode::FAILURE;
    }
    span(config, "process.stop").finish();
    ExitCode::SUCCESS
}

async fn publish_slots(
    config: &Config,
    mut cohort: Cohort<Slots>,
    mut dispatcher: Dispatcher,
    stop: impl Future<Output = ()>,
) -> Result<(), Error> {
    let publish = async |message: Value| {
        cohort.publisher.publish(&config.queue.name, &message).await?;
        let published = cohort_span(config, cohort.name, "schedule.maintenance.publish");
        published.set("due", message["due"].as_i64().unwrap_or_default());
        published.set("slot", message["slot"].as_i64().unwrap_or_default());
        published.finish();
        Ok(())
    };
    cohort.scheduler.run(async |due| dispatcher.dispatch(due, &publish).await, stop).await
}

async fn publish_projects(
    config: &Config,
    mut cohort: Cohort<Projects>,
    stop: impl Future<Output = ()>,
) -> Result<(), Error> {
    let queue = config.deletes.name.as_str();
    let mut dispatcher = active::Dispatcher::default();
    let age = async || Ok(cohort.publisher.age(queue).await?);
    let publish = async |message: Value| {
        cohort.publisher.publish(queue, &message).await?;
        Ok(())
    };
    let handler = async |due| {
        // What waits is worth a line, not a stop: every project comes round again next period.
        match dispatcher.dispatch(due, &age, &publish).await? {
            None => {}
            Some(Refused::Behind { age, skipped }) => {
                let span = cohort_span(config, active::COHORT, "schedule.maintenance.backpressure");
                span.set("maintenance.deletes_age", i64::try_from(age).unwrap_or(i64::MAX));
                span.set("occurrence.batch", i64::try_from(skipped).unwrap_or(i64::MAX));
                span.finish();
            }
            Some(Refused::Unread(error)) => {
                let span = cohort_span(config, active::COHORT, "schedule.maintenance.backpressure");
                span.set("warning.message", format!("could not read the deletes queue's age: {error}"));
                span.finish_with(Some(Level::Warn), None);
            }
        }
        Ok(())
    };
    cohort.scheduler.run(handler, stop).await
}
