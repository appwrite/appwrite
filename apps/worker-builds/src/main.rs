//! The builds queue's worker binary (`worker-builds`).
//!
//! Consumes `v1-builds` with bounded concurrency, and finishes the builds it holds before it exits.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use appwrite_core::device::Settings;
use appwrite_core::platform::{DefaultHooks, State};
use appwrite_runtimes::RuntimeRegistry;
use utopia_queue::{self as queue, Consume, Delivery, Publisher, Worker};
use utopia_span::{Failure, Span, Stdout};

use worker_builds::config::Config;
use worker_builds::jobs::JobsClient;
use worker_builds::payload::BuildPayload;
use worker_builds::realtime::RealtimePublisher;
use worker_builds::smart_http;
use worker_builds::storage::Storage;
use worker_builds::worker::{Attempt, BuildsContext};

/// The span of a message, as `app/worker.php` names the PHP worker's.
const ACTION: &str = "worker.builds";
/// How long exit waits for in-flight Sentry envelopes to finish sending.
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    let config: Config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(errors) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            let start = Span::new("process.start");
            start.set("queue.name", "v1-builds");
            start.finish_with(None, Some(Failure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };
    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = span(&config, "process.start");
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    // Outside the runtime: the exporter runs its own.
    let meters = match appwrite_worker::meters(&config.worker, "builds") {
        Ok(meters) => meters,
        Err(error) => {
            start.finish_with(None, Some(error));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };

    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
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
            Ok((context, worker)) => {
                start.finish();
                let consume = Consume::fixed(context.config.max_concurrency as usize, 0);
                worker
                    .run(
                        consume,
                        stop,
                        |error| span(&context.config, ACTION).finish_with(None, Some(Failure::from_error(&error))),
                        async |delivery: &Delivery| handle(&context, delivery).await,
                    )
                    .await;
                span(&context.config, "process.stop").finish();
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
    appwrite_worker::span(&config.worker, &config.queue.name, action)
}

async fn connect(config: Config) -> Result<(Arc<BuildsContext>, Worker), Failure> {
    let core = config.core();
    let signing_key = core.signing_key.clone();
    let storage = Storage::new(&Settings::from_env()).map_err(|error| Failure::new("process.start", error))?;
    let state = State::connect(core, Arc::new(DefaultHooks), None)
        .await
        .map_err(|error| Failure::new("process.start", error.to_string()))?;
    let worker = Worker::connect(&config.builds_queue_dsn(), &config.queue.name)
        .await
        .map_err(|error| Failure::from_error(&error))?;
    let usage_publisher =
        Publisher::connect(&config.usage_queue_dsn()).await.map_err(|error| Failure::from_error(&error))?;

    let context = BuildsContext {
        storage,
        jobs: JobsClient::new(config.jobs.host.clone(), config.jobs.secret.expose().to_owned()),
        config,
        databases: state.databases,
        cache: state.cache,
        lock: state.lock,
        realtime: RealtimePublisher::new(state.pubsub),
        usage_publisher,
        http_client: smart_http::http_client(),
        signing_key,
        // Of the state: it reads the list from `_APP_COMPUTE_RUNTIMES_FILE` when that is set.
        runtimes: RuntimeRegistry::for_host(&state.config.functions_runtimes),
        stages: state.runtime_stages,
    };
    Ok((Arc::new(context), worker))
}

async fn handle(context: &Arc<BuildsContext>, delivery: &Delivery) -> Result<(), queue::Failure> {
    let message = span(&context.config, ACTION);
    message
        .set("message.id", delivery.envelope.pid.as_str())
        .set("message.attempt", i64::try_from(delivery.attempts).unwrap_or(i64::MAX).saturating_add(1));

    let payload = match BuildPayload::parse(delivery.envelope.payload.clone()) {
        Ok(payload) => payload,
        Err(error) => {
            message.finish_with(None, Some(Failure::new("worker.builds.payload", error)));
            return Err(queue::Failure::Permanent);
        }
    };

    let attempt =
        Attempt { earlier: delivery.attempts, is_final: delivery.max_attempts.is_none() || delivery.is_last_attempt };

    // A task of its own: packing a source is CPU work that would hold up the other builds.
    let config = &context.config;
    let context = context.clone();
    let build = tokio::spawn(async move {
        let result = context.process(payload, attempt, &message).await;
        let failed = result.is_err();
        message.finish_with(None, result.err().map(|error| Failure::new("worker.builds", error)));
        failed
    });
    match build.await {
        Ok(false) => Ok(()),
        Ok(true) => Err(queue::Failure::Retry),
        Err(panic) => {
            span(config, ACTION).finish_with(None, Some(Failure::from_error(&panic)));
            Err(queue::Failure::Retry)
        }
    }
}
