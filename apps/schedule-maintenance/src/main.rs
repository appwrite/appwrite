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
//! Spans go to stdout through utopia-span: `process.start`, `process.stop`, and
//! `schedule.maintenance.error` for a run that ended on a failure.

mod config;
mod cycle;
mod dispatch;

use std::pin::pin;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use redis::aio::ConnectionManagerConfig;
use utopia_queue::Publisher;
use utopia_schedule::{Options, RedisStore, Scheduler, SystemClock};
use utopia_span::{Failure, Span, Stdout};
use utopia_telemetry::{NoTelemetry, OpenTelemetry, Telemetry};

use crate::config::Config;
use crate::cycle::Cycle;
use crate::dispatch::{Dispatcher, Slots};

/// What the process is called: its metrics' `service.name`.
const SERVICE: &str = "schedule-maintenance";
/// The claim's key before the region, as `ScheduleMaintenance::KEY` names the inactive cohort's.
const KEY: &str = "schedule-maintenance-";
/// How long a crashed leader holds the claim: a stopped one releases it. Well above a tick and a
/// catch-up burst.
const LEASE: Duration = Duration::from_secs(60);
/// How long a run that failed waits before the next.
const BACKOFF: Duration = Duration::from_secs(60);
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
    let telemetry = match telemetry(&config) {
        Ok(telemetry) => telemetry,
        Err(error) => {
            start.finish_with(None, Some(Failure::from_error(&error)));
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
        let stop = match utopia_queue::shutdown() {
            Ok(stop) => stop,
            Err(error) => {
                start.finish_with(None, Some(Failure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };
        let metrics: &dyn Telemetry = telemetry.as_ref().map_or(&NoTelemetry, |telemetry| telemetry);
        match connect(&config, metrics).await {
            Ok((scheduler, publisher)) => {
                start.finish();
                run(&config, scheduler, &publisher, stop).await;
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
    if let Some(telemetry) = telemetry {
        telemetry.shutdown();
    }
    Span::flush(SENTRY_FLUSH);
    code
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
    OpenTelemetry::new(endpoint, &config.worker.edition, SERVICE, instance).map(Some)
}

/// This replica's identity in the claim.
fn token(config: &Config) -> String {
    let mut bytes = [0u8; 4];
    let _ = getrandom::fill(&mut bytes);
    let random: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}:{}:{random}", config.worker.hostname.as_deref().unwrap_or("localhost"), std::process::id())
}

async fn connect(config: &Config, telemetry: &dyn Telemetry) -> Result<(Loop, Publisher), Failure> {
    let failure = |error: &dyn std::error::Error| Failure::from_error(error);

    let redis = redis::Client::open(config.lock_dsn()).map_err(|error| failure(&error))?;
    let (connect, reply) = config.lock_timeouts();
    let timeouts =
        ConnectionManagerConfig::new().set_connection_timeout(Some(connect)).set_response_timeout(Some(reply));
    let redis = redis.get_connection_manager_with_config(timeouts).await.map_err(|error| failure(&error))?;
    let store = RedisStore::new(redis, format!("{KEY}{}", config.region()));
    let publisher = Publisher::connect(&config.queue_dsn()).await.map_err(|error| failure(&error))?;

    // Moments missed while no replica could publish are caught up for a whole cycle: each one is
    // a slot that would otherwise wait for its next turn. The worker drops a moment a newer one
    // for its slot has superseded.
    let cycle = Cycle::new(config.period);
    let options =
        Options { recover: Some(cycle.length()), lease: Some(LEASE), token: Some(token(config)), ..Options::default() };
    let scheduler = Scheduler::new(Slots(cycle), store, SystemClock, options).map_err(|error| failure(&error))?;
    Ok((scheduler.with_telemetry(telemetry), publisher))
}

/// Publishes the due slots until `stop`. A run that fails (Redis or the queue is unreachable) is
/// tried again after [`BACKOFF`]; the scheduler keeps its token, so it does not sit out its own
/// stale claim.
async fn run(config: &Config, mut scheduler: Loop, publisher: &Publisher, stop: impl Future<Output = ()>) {
    let mut dispatcher = Dispatcher::new(Cycle::new(config.period), config.region());
    let queue = config.queue.name.as_str();
    let publish = async |message| {
        publisher.publish(queue, &message).await?;
        Ok(())
    };

    let mut stop = pin!(stop);
    loop {
        let handler = async |due| dispatcher.dispatch(due, &publish).await;
        let Err(error) = scheduler.run(handler, &mut stop).await else {
            return;
        };
        span(config, "schedule.maintenance.error").finish_with(None, Some(Failure::from_error(&error)));

        tokio::select! {
            biased;
            () = &mut stop => return,
            () = tokio::time::sleep(BACKOFF) => {}
        }
    }
}
