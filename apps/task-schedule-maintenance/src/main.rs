//! The maintenance scheduler of the inactive cohort: every interval of the cohort's cycle it
//! publishes the slot that falls due to the maintenance queue, where the maintenance worker
//! sweeps that slot's projects.
//!
//! Replicas share one claim in Redis, the one the PHP `schedule-maintenance` task keeps for the
//! cohort, so one of them publishes and the others stand by, PHP ones included. A replica that
//! takes over resumes at the watermark its predecessor committed, and a slot missed while none
//! could publish is caught up for a whole cycle. The queue is NATS JetStream or Redis, wherever
//! the install publishes it.
//!
//! Configuration is [`config::Config`]: the environment, over the YAML file named as the first
//! argument, if there is one. A value that is not valid stops the scheduler at its start.
//!
//! Spans go to stdout through utopia-span: `process.start`, `process.stop`, one
//! `schedule.maintenance.publish` per slot, and `schedule.maintenance.error` for the failure that
//! ended the process.

mod config;
mod dispatch;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use utopia_queue::Publisher;
use utopia_schedule::{Options, RedisStore, Scheduler, SystemClock};
use utopia_span::{Failure, Span, Stdout};
use utopia_telemetry::{NoTelemetry, OpenTelemetry, Telemetry};

use crate::config::Config;
use crate::dispatch::{Cycle, Dispatcher, Slots};

/// What the process is called: its metrics' `service.name`.
const SERVICE: &str = "schedule-maintenance";
/// The claim's key before the region, as `ScheduleMaintenance::KEY` names the inactive cohort's.
const KEY: &str = "schedule-maintenance-";
/// How long a crashed leader holds the claim: a stopped one releases it. Well above a tick and a
/// catch-up burst.
const LEASE: Duration = Duration::from_secs(60);
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

type Loop = Scheduler<Slots, RedisStore, SystemClock>;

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
    // Metrics are not worth stopping maintenance for.
    let telemetry = telemetry(config).unwrap_or_else(|error| {
        span(config, "telemetry.error").finish_with(None, Some(Failure::from_error(&error)));
        None
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| Failure::from_error(&error))?;
    let served = runtime.block_on(async {
        let stop = utopia_queue::shutdown().map_err(|error| Failure::from_error(&error))?;
        let cycle = Cycle::new(config.period);
        let metrics: &dyn Telemetry = telemetry.as_ref().map_or(&NoTelemetry, |telemetry| telemetry);
        let (scheduler, publisher) = connect(config, cycle, metrics).await?;
        start.finish();
        Ok(run(config, scheduler, Dispatcher::new(cycle, config.region()), &publisher, stop).await)
    });
    drop(runtime);
    // Exports what was recorded since the last minute's export.
    if let Some(telemetry) = telemetry {
        telemetry.shutdown();
    }
    served
}

/// A span with what every span of this scheduler carries.
fn span(config: &Config, action: &str) -> Span {
    let span = appwrite_worker::span(&config.worker, config.queue.name.as_str(), action);
    span.set("cohort", "inactive");
    span
}

/// Where the scheduler's metrics go: the install's OTLP endpoint, as `service` in the namespace
/// of the edition. Without an endpoint they are not recorded.
fn telemetry(config: &Config) -> Result<Option<OpenTelemetry>, utopia_telemetry::Error> {
    let Some(endpoint) = config.worker.metrics.as_deref() else {
        return Ok(None);
    };
    let instance = config.worker.hostname.as_deref().unwrap_or_default();
    let telemetry = OpenTelemetry::new(endpoint, &config.worker.edition, SERVICE, instance)?;
    telemetry.install();
    Ok(Some(telemetry))
}

/// This replica's identity in the claim.
fn token(config: &Config) -> String {
    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);
    let random: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}:{}:{random}", config.worker.hostname.as_deref().unwrap_or("localhost"), std::process::id())
}

async fn connect(config: &Config, cycle: Cycle, telemetry: &dyn Telemetry) -> Result<(Loop, Publisher), Failure> {
    let failure = |error: &dyn std::error::Error| Failure::from_error(error);

    let lock = config.lock_redis().map_err(|message| Failure::new("process.start", message))?;
    let store = RedisStore::connect_config(&lock, format!("{KEY}{}", config.region()))
        .await
        .map_err(|error| failure(&error))?;
    let queue = config.queue_dsn().map_err(|message| Failure::new("process.start", message))?;
    let publisher = Publisher::connect(&queue).await.map_err(|error| failure(&error))?;

    // Moments missed while no replica could publish are caught up for a whole cycle: each one is
    // a slot that would otherwise wait for its next turn. The worker drops a moment a newer one
    // for its slot has superseded.
    let options =
        Options { recover: Some(cycle.length()), lease: Some(LEASE), token: Some(token(config)), ..Options::default() };
    let scheduler = Scheduler::new(Slots(cycle), store, SystemClock, options).map_err(|error| failure(&error))?;
    Ok((scheduler.with_telemetry(telemetry), publisher))
}

/// Publishes the due slots until `stop`. A run that fails (Redis or the queue is unreachable) ends
/// the process, as it does the other Rust schedulers: a connection that went silent never reopens by
/// itself, and the restarted process resumes at the watermark in Redis.
async fn run(
    config: &Config,
    mut scheduler: Loop,
    mut dispatcher: Dispatcher,
    publisher: &Publisher,
    stop: impl Future<Output = ()>,
) -> ExitCode {
    let queue = config.queue.name.as_str();
    let publish = async |message: Value| {
        publisher.publish(queue, &message).await?;
        let published = span(config, "schedule.maintenance.publish");
        published.set("due", message["due"].as_i64().unwrap_or_default());
        published.set("slot", message["slot"].as_i64().unwrap_or_default());
        published.finish();
        Ok(())
    };

    let handler = async |due| dispatcher.dispatch(due, &publish).await;
    match scheduler.run(handler, stop).await {
        Ok(()) => {
            span(config, "process.stop").finish();
            ExitCode::SUCCESS
        }
        Err(error) => {
            span(config, "schedule.maintenance.error").finish_with(None, Some(Failure::from_error(&error)));
            ExitCode::FAILURE
        }
    }
}
