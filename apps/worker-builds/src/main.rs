//! The builds queue's worker binary (`worker-builds`).
//!
//! Consumes `v1-builds` from NATS JetStream or Redis with bounded Tokio concurrency, graceful
//! `SIGTERM`/`SIGINT` drain, OTLP queue metrics, and stdout spans (`utopia-span`).

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use appwrite_core::platform::{DefaultHooks, State};
use appwrite_runtimes::RuntimeRegistry;
use opentelemetry::KeyValue;
use opentelemetry_otlp::{MetricExporter, WithExportConfig};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use utopia_config::{Config as _, Environment, Errors, File, Yaml};
use utopia_queue::{Delivery, Publisher, Worker};
use utopia_span::{Failure, Span, Stdout};

use worker_builds::config::Config;
use worker_builds::jobs::JobsClient;
use worker_builds::payload::BuildPayload;
use worker_builds::realtime::RealtimePublisher;
use worker_builds::smart_http;
use worker_builds::worker::BuildsContext;

const ACTION: &str = "worker.builds";

fn main() -> ExitCode {
    let config = match load() {
        Ok(config) => config,
        Err(errors) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            Span::new("process.start").finish_with(None, Some(Failure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };

    Span::set_exporters(vec![Arc::new(Stdout::new())]);
    let start = make_span(&config, "process.start");
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let meters = match init_meters(&config) {
        Ok(m) => m,
        Err(error) => {
            start.finish_with(None, Some(error));
            return ExitCode::FAILURE;
        }
    };

    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(error) => {
            start.finish_with(None, Some(Failure::from_error(&error)));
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

        let core_config = config.core();
        let runtimes = RuntimeRegistry::for_host(&core_config.functions_runtimes);
        let signing_key = core_config.signing_key.clone();
        let state = match State::new(core_config, Arc::new(DefaultHooks)).await {
            Ok(s) => s,
            Err(error) => {
                start.finish_with(None, Some(Failure::new("process.start", error.to_string())));
                return ExitCode::FAILURE;
            }
        };

        let worker = match Worker::connect(&config.builds_queue_dsn(), &config.queue.name).await {
            Ok(w) => Arc::new(w),
            Err(error) => {
                start.finish_with(None, Some(Failure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };

        let usage_publisher = match Publisher::connect(&config.usage_queue_dsn()).await {
            Ok(p) => p,
            Err(error) => {
                start.finish_with(None, Some(Failure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };

        let ctx = Arc::new(BuildsContext {
            config: config.clone(),
            databases: state.databases,
            cache: state.cache,
            jobs: JobsClient::new(config.jobs.host.clone(), config.jobs.secret.expose().to_owned()),
            realtime: RealtimePublisher::new(state.pubsub),
            usage_publisher,
            http_client: smart_http::http_client(),
            signing_key,
            runtimes,
            stages: state.runtime_stages,
        });

        start.finish();
        run_loop(worker, ctx, stop).await;
        ExitCode::SUCCESS
    });

    if let Some(provider) = meters {
        let _ = provider.shutdown();
    }
    code
}

async fn run_loop<S: std::future::Future<Output = ()>>(worker: Arc<Worker>, ctx: Arc<BuildsContext>, stop: S) {
    let max_concurrency = ctx.config.max_concurrency.max(1) as usize;
    let semaphore = Arc::new(Semaphore::new(max_concurrency));
    let mut in_flight = JoinSet::new();
    let mut stop = std::pin::pin!(stop);

    loop {
        // Reap any completed tasks without blocking.
        while in_flight.try_join_next().is_some() {}

        let permit = tokio::select! {
            _ = &mut stop => break,
            p = semaphore.clone().acquire_owned() => match p {
                Ok(p) => p,
                Err(_) => break,
            }
        };

        let deliveries = tokio::select! {
            _ = &mut stop => {
                drop(permit);
                break;
            }
            res = worker.receive(1, Duration::from_secs(5)) => match res {
                Ok(d) => d,
                Err(error) => {
                    let s = make_span(&ctx.config, ACTION);
                    s.finish_with(None, Some(Failure::from_error(&error)));
                    drop(permit);
                    tokio::select! {
                        _ = &mut stop => break,
                        _ = tokio::time::sleep(Duration::from_secs(1)) => continue,
                    }
                }
            }
        };

        if deliveries.is_empty() {
            drop(permit);
            continue;
        }

        let mut iter = deliveries.into_iter();
        if let Some(first) = iter.next() {
            spawn_delivery(&mut in_flight, worker.clone(), ctx.clone(), first, permit);
        }
        for delivery in iter {
            let Ok(extra) = semaphore.clone().acquire_owned().await else { break };
            spawn_delivery(&mut in_flight, worker.clone(), ctx.clone(), delivery, extra);
        }
    }

    // Graceful SIGTERM drain: wait for all in-flight builds to finish before exiting.
    while in_flight.join_next().await.is_some() {}
}

fn spawn_delivery(
    in_flight: &mut JoinSet<()>,
    worker: Arc<Worker>,
    ctx: Arc<BuildsContext>,
    delivery: Delivery,
    permit: tokio::sync::OwnedSemaphorePermit,
) {
    in_flight.spawn(async move {
        let _permit = permit;
        let span = make_span(&ctx.config, ACTION);
        span.set("queue.pid", delivery.envelope.pid.as_str());
        span.set("queue.attempts", delivery.attempts as i64);

        let payload: BuildPayload = match BuildPayload::parse(delivery.envelope.payload.clone()) {
            Ok(p) => p,
            Err(error) => {
                let failure = Failure::new("worker.builds.payload", error);
                let _ = worker.reject(delivery, true).await;
                span.finish_with(None, Some(failure));
                return;
            }
        };

        match ctx.process(payload, &span).await {
            Ok(()) => {
                let _ = worker.commit(delivery).await;
                span.finish();
            }
            Err(message) => {
                let _ = worker.reject(delivery, false).await;
                span.finish_with(None, Some(Failure::new("worker.builds", message)));
            }
        }
    });
}

fn load() -> Result<Config, Errors> {
    let env = Environment::new();
    match std::env::args().nth(1) {
        Some(path) => {
            let file = File::new(&path, Yaml);
            Config::load(&[&file, &env])
        }
        None => Config::load(&[&env]),
    }
}

fn make_span(config: &Config, action: &str) -> Span {
    let span = Span::new(action);
    span.set("service", "worker-builds");
    if let Some(region) = config.region.as_deref().filter(|r| !r.is_empty()) {
        span.set("region", region);
    }
    span
}

fn init_meters(config: &Config) -> Result<Option<SdkMeterProvider>, Failure> {
    let Some(endpoint) = config.metrics.as_deref().filter(|e| !e.is_empty()) else {
        return Ok(None);
    };
    let exporter = MetricExporter::builder()
        .with_http()
        .with_endpoint(endpoint)
        .build()
        .map_err(|error| Failure::new("telemetry.metrics", error.to_string()))?;
    let mut attrs = vec![
        KeyValue::new("service.name", "worker-builds"),
        KeyValue::new("service.namespace", config.edition.clone()),
    ];
    if let Some(host) = config.hostname.as_deref().filter(|h| !h.is_empty()) {
        attrs.push(KeyValue::new("service.instance.id", host.to_owned()));
    }
    let provider = SdkMeterProvider::builder()
        .with_resource(Resource::builder().with_attributes(attrs).build())
        .with_reader(PeriodicReader::builder(exporter).build())
        .build();
    opentelemetry::global::set_meter_provider(provider.clone());
    Ok(Some(provider))
}
