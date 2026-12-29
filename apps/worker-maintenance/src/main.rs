//! The maintenance queue's worker (`v1-maintenance`): for each slot of the inactive cohort the
//! maintenance scheduler publishes, it publishes the maintenance of the slot's projects to the
//! deletes queue, whose worker cleans them up. The queues are NATS JetStream or Redis, wherever the
//! install publishes them.
//!
//! Configuration is [`config::Config`]: the environment, over the YAML file named as the first
//! argument, if there is one. A value that is not valid stops the worker at its start.
//!
//! Spans go to stdout through utopia-span: `process.start`, `process.stop`, and one
//! `worker.maintenance` per message.

mod config;
mod sweep;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use utopia_cache::Cache;
use utopia_database::adapter::pool::{Pool, PoolOptions};
use utopia_database::{Authorization, Database};
use utopia_queue::{self as queue, Consume, Delivery, Publisher, Worker};
use utopia_schedule::{BoxError, SystemClock};
use utopia_span::{Failure, Span, Stdout};

use crate::config::Config;
use crate::sweep::{Message, Outcome, Queues, Sweep};

const ACTION: &str = "worker.maintenance";
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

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
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            start.finish_with(None, Some(failure));
            ExitCode::FAILURE
        }
    };
    Span::flush(SENTRY_FLUSH);
    code
}

/// Connects, finishes `start`, and works until the process is told to stop. An error is what kept
/// the worker from starting.
fn serve(config: &Config, start: &Span) -> Result<(), Failure> {
    // Outside the runtime: the exporter runs its own.
    let meters = appwrite_worker::meters(&config.worker, "maintenance")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| Failure::from_error(&error))?;
    let served = runtime.block_on(async {
        let stop = queue::shutdown().map_err(|error| Failure::from_error(&error))?;
        let (worker, sweep) = connect(config).await?;
        start.finish();
        // One slot at a time: a second would publish while the first waits for the deletes queue.
        worker
            .run(
                Consume::fixed(1, 0),
                stop,
                |error| span(config, ACTION).finish_with(None, Some(Failure::from_error(&error))),
                async |delivery: &Delivery| handle(config, &sweep, delivery).await,
            )
            .await;
        span(config, "process.stop").finish();
        Ok(())
    });
    drop(runtime);
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    served
}

/// A span with what every span of this worker carries.
fn span(config: &Config, action: &str) -> Span {
    appwrite_worker::span(&config.worker, config.queue.name.as_str(), action)
}

async fn connect(config: &Config) -> Result<(Worker, Sweep<Brokers<'_>, SystemClock>), Failure> {
    let unready = |message: String| Failure::new("process.start", message);
    let failure = |error: queue::Error| Failure::from_error(&error);

    let database = database(&config.database_dsn(), config.namespace())
        .await
        .map_err(|error| unready(format!("platform database: {error}")))?;
    let dsn = config.queue_dsn().map_err(unready)?;
    let brokers = Brokers {
        maintenance: (&config.queue.name, Publisher::connect(&dsn).await.map_err(failure)?),
        deletes: (
            &config.deletes.name,
            Publisher::connect(&config.deletes_dsn().map_err(unready)?).await.map_err(failure)?,
        ),
    };
    let worker = Worker::connect(&dsn, &config.queue.name).await.map_err(failure)?;
    Ok((worker, Sweep::new(database, brokers, SystemClock)))
}

/// The platform database at `dsn`, its tables prefixed with `namespace`.
async fn database(dsn: &str, namespace: &str) -> utopia_database::Result<Database> {
    let pool = Pool::connect(dsn, PoolOptions::new("console").size(2)).await?;
    let database = Database::new(Arc::new(pool), Arc::new(Cache::from_dyn(Arc::new(utopia_cache::None))));
    if database.database().is_empty() {
        database.set_database("appwrite");
    }
    database.set_namespace(namespace);
    configure(&database);
    Ok(database)
}

/// Projects are read whoever owns them, and without the filters that load what belongs to them.
fn configure(database: &Database) {
    database.set_authorization(Arc::new(Authorization::new(false)));
    database.set_filtering(false);
}

/// The install's queues, each by name with its publisher.
struct Brokers<'a> {
    maintenance: (&'a str, Publisher),
    deletes: (&'a str, Publisher),
}

impl Queues for Brokers<'_> {
    async fn age(&self) -> Result<u64, BoxError> {
        let (name, publisher) = &self.deletes;
        Ok(publisher.age(name).await?)
    }

    async fn delete(&self, message: &Value) -> Result<(), BoxError> {
        let (name, publisher) = &self.deletes;
        publisher.publish(name, message).await?;
        Ok(())
    }

    async fn defer(&self, message: &Message) -> Result<(), BoxError> {
        let (name, publisher) = &self.maintenance;
        publisher.publish(name, &serde_json::to_value(message)?).await?;
        Ok(())
    }
}

async fn handle(
    config: &Config,
    sweep: &Sweep<Brokers<'_>, SystemClock>,
    delivery: &Delivery,
) -> Result<(), queue::Failure> {
    let span = span(config, ACTION);
    let payload = &delivery.envelope.payload;
    appwrite_worker::continue_trace(&span, payload["traceparent"].as_str(), payload["requestId"].as_str());
    span.set("message.id", delivery.envelope.pid.as_str());
    span.set("message.attempt", i64::try_from(delivery.attempts + 1).unwrap_or(i64::MAX));
    let message = match Message::parse(&delivery.envelope.payload) {
        Ok(message) => message,
        Err(error) => {
            span.finish_with(None, Some(Failure::new("Message", error)));
            return Err(queue::Failure::Permanent);
        }
    };
    span.set("maintenance.slot", message.slot);
    span.set("maintenance.due", message.due);
    match sweep.run(&message).await {
        Ok(Outcome::Swept { projects }) => {
            span.set("maintenance.projects", projects.cast_signed());
        }
        Ok(Outcome::Deferred { projects, age }) => {
            span.set("maintenance.projects", projects.cast_signed());
            span.set("maintenance.deferred", age.cast_signed());
        }
        Ok(Outcome::Superseded) => {
            span.set("maintenance.skipped", "superseded");
        }
        Err(error) => {
            span.finish_with(None, Some(Failure::from_error(error.as_ref())));
            return Err(queue::Failure::Retry);
        }
    }
    span.finish();
    Ok(())
}
