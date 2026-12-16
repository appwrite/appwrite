//! Consume the Messaging queue and drain outstanding jobs on shutdown.
#![forbid(unsafe_code)]
use appwrite_core::{
    database::Databases,
    platform::{DefaultHooks, State},
};
use serde_json::Value;
use std::{process::ExitCode, sync::Arc, time::Duration};
use utopia_queue::{self as queue, Consume, Delivery, Publisher, Worker};
use utopia_smtp::PublicHostname;
use utopia_span::{Failure, Span, Stdout};
use worker_messaging::{Effects, Job, config::Config, providers};

const ACTION: &str = "worker.messaging";
const SENTRY_FLUSH: Duration = Duration::from_secs(2);
fn main() -> ExitCode {
    let config: Config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(_) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            let start = Span::new("process.start");
            start.set("queue.name", "v1-messaging");
            start.finish_with(None, Some(Failure::new("process.start", "Invalid worker configuration")));
            return ExitCode::FAILURE;
        }
    };
    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = span(&config, "process.start");

    // Outside the runtime: the exporter runs its own.
    let meters = match appwrite_worker::meters(&config.worker, "messaging") {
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
        match connect(config).await {
            Ok((runner, worker)) => {
                start.finish();
                let consume = Consume::fixed((runner.config.workers * runner.config.concurrency) as usize, 0);
                worker
                    .run(
                        consume,
                        stop,
                        |_| {
                            span(&runner.config, ACTION)
                                .finish_with(None, Some(Failure::new(ACTION, "Queue unavailable")))
                        },
                        async |delivery: &Delivery| runner.handle(delivery).await,
                    )
                    .await;
                span(&runner.config, "process.stop").finish();
                ExitCode::SUCCESS
            }
            Err(error) => {
                start.finish_with(None, Some(error));
                ExitCode::FAILURE
            }
        }
    });

    drop(runtime);
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    Span::flush(SENTRY_FLUSH);
    code
}

/// A span with what every span of this worker carries.
fn span(config: &Config, action: &str) -> Span {
    appwrite_worker::span(&config.worker, config.queue.name.as_str(), action)
}

struct Runner {
    config: Config,
    state: State,
    dns: PublicHostname,
    usage: Option<Publisher>,
    sms: Option<providers::SmsRoute>,
}

async fn connect(config: Config) -> Result<(Runner, Worker), Failure> {
    let fail = || Failure::new("process.start", "Unable to initialize Messaging");
    let dns = PublicHostname::new(config.destinations().map_err(|_| fail())?, config.dns_lookup().map_err(|_| fail())?);
    let state =
        State::new(appwrite_core::config::Config::from_env(), Arc::new(DefaultHooks)).await.map_err(|_| fail())?;
    let worker = Worker::connect(&config.queue_dsn(), &config.queue.name).await.map_err(|_| fail())?;
    let usage = if state.config.usage_stats {
        Some(Publisher::connect(&config.usage_dsn()).await.map_err(|_| fail())?)
    } else {
        None
    };
    let sms = providers::internal(config.sms.expose(), config.from.expose()).ok();
    Ok((Runner { config, state, dns, usage, sms }, worker))
}

struct Events<'a> {
    runner: &'a Runner,
    span: &'a Span,
    project: Value,
}

impl Effects for Events<'_> {
    fn report(&self, totals: &worker_messaging::accounting::Totals) {
        self.span
            .set("message.delivered_total", totals.sent as i64)
            .set("message.errors_total", totals.failed as i64)
            .set("message.unconfirmed_total", totals.unconfirmed as i64)
            .set("message.expired_total", totals.expired as i64)
            .set("message.wake_signals", totals.wakes as i64);
    }

    fn project(&self) -> &Value {
        &self.project
    }
    async fn usage(&self, usage: Value) -> Result<(), &'static str> {
        if let Some(publisher) = &self.runner.usage {
            publisher.publish(&self.runner.config.usage, &usage).await.map_err(|_| "Usage publish failed")?;
        }
        Ok(())
    }
    async fn mqtt(&self, envelope: Value) -> Result<(), &'static str> {
        self.runner.state.publish("mqtt", envelope.to_string().as_bytes()).await.map_err(|_| "Broker publish failed")
    }
}

impl Runner {
    async fn handle(&self, d: &Delivery) -> Result<(), queue::Failure> {
        let span = span(&self.config, ACTION);
        span.set("message.attempt", d.attempts as i64 + 1);
        let result = match serde_json::from_value(d.envelope.payload.clone()) {
            Ok(job) => self.process(job, &span, &d.envelope).await,
            Err(_) => Err(queue::Failure::Permanent),
        };
        if result.is_err() {
            span.finish_with(None, Some(Failure::new(ACTION, "Message processing failed")));
        } else {
            span.finish();
        }
        result
    }

    async fn process(&self, job: Job, span: &Span, envelope: &queue::Envelope) -> Result<(), queue::Failure> {
        use queue::Failure::{Permanent, Retry};
        let reference = match &job {
            Job::External { project, .. } | Job::Internal { project, .. } => project,
        };
        if reference.id.is_empty() {
            return Err(Permanent);
        }
        let platform = self.state.databases.platform(Databases::unchecked()).map_err(|_| Retry)?;
        let Some(project) = self.state.projects.get(&platform, &reference.id).await.map_err(|_| Retry)? else {
            return Ok(());
        };
        if reference.sequence.as_ref().is_some_and(|s| !s.is_empty() && *s != project.sequence) {
            return Ok(());
        }
        let events = Events { runner: self, span, project: project.trimmed_payload() };
        match job {
            Job::Internal { message, recipients, .. } => {
                span.set("message.type", "internal");
                if self.config.denied.expose().split(',').any(|s| s == project.id) {
                    return Ok(());
                }
                let adapter = self.sms.as_ref().ok_or(Permanent)?;
                let db = self.state.databases.project(&project, Databases::unchecked()).map_err(|_| Retry)?;
                worker_messaging::internal(
                    &db,
                    worker_messaging::claim::SmsJob {
                        pid: &envelope.pid,
                        timestamp: envelope.timestamp,
                        retention: self.config.receipt_retention,
                    },
                    adapter,
                    &project.id,
                    self.config.from.expose(),
                    &message,
                    &recipients,
                )
                .await
            }
            Job::External { message_id, .. } => {
                span.set("message.type", "external");
                let db = self.state.databases.project(&project, Databases::unchecked()).map_err(|_| Retry)?;
                worker_messaging::external(&db, &message_id, &events, &self.dns, &self.state.config.openssl_key_v1)
                    .await
            }
        }
    }
}
