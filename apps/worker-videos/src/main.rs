//! `worker-videos`: consumes `v1-videos` and works on a project's videos with ffmpeg. It makes
//! thumbnail timelines, turns captions into WebVTT, and encodes HLS, DASH and CMAF renditions.

mod captions;
mod config;
mod db;
mod document;
mod encode;
mod encryption;
mod failure;
mod job;
mod message;
mod package;
mod protection;
mod realtime;
mod source;
mod storage;
mod telemetry;
mod timeline;
mod uploader;
mod usage;
mod webvtt;
mod workspace;

#[cfg(test)]
mod tests;

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use opentelemetry::KeyValue;
use utopia_cache::telemetry::OpenTelemetry;
use utopia_cache::{AnyCodec, Cache, Codec, Error as CacheError, None as NoCache, Redis as RedisCache};
use utopia_queue::{self as queue, Delivery, Publisher, Worker};
use utopia_span::{Failure as SpanFailure, Level, Span, Stdout};
use utopia_video::{FFmpeg, FFprobe, Shaka};

use crate::config::{Config, SigningKeys};
use crate::db::Databases;
use crate::document::Attributes as _;
use crate::job::{Job, Service};
use crate::message::Message;
use crate::storage::{UPLOADS, VIDEOS, build_device};
use crate::telemetry::Telemetry;

const ACTION: &str = "worker.videos";
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

/// Takes messages off the queue and does what they ask.
struct Consumer {
    databases: Databases,
    storage: config::Storage,
    service: Service,
}

impl Consumer {
    async fn handle(&self, delivery: &Delivery, span: Span) -> Result<(), queue::Failure> {
        let result = self.work(delivery, &span).await;
        match result {
            Ok(()) => {
                span.finish();
                Ok(())
            }
            Err((reason, verdict)) => {
                span.finish_with(Some(Level::Error), Some(SpanFailure::new("videos", reason)));
                Err(verdict)
            }
        }
    }

    async fn work(&self, delivery: &Delivery, span: &Span) -> Result<(), (String, queue::Failure)> {
        let retry = |reason: String| (reason, queue::Failure::Retry);
        let envelope = &delivery.envelope;
        appwrite_worker::continue_trace(
            span,
            envelope.payload["traceparent"].as_str(),
            envelope.payload["requestId"].as_str(),
        );
        span.set("queue.pid", envelope.pid.as_str());
        span.set("message.timestamp", envelope.timestamp.to_string());
        span.set("message.attempts", document::whole(delivery.attempts));
        // It would be no different the next time.
        let message = Message::from_json(&envelope.payload).map_err(|reason| (reason, queue::Failure::Permanent))?;
        describe(&message, span);

        let action = [KeyValue::new("action", message.action.as_str())];
        let telemetry = &self.service.telemetry;
        let wait = php_std::datetime::time().saturating_sub(envelope.timestamp).max(0);
        span.set("queue.wait", wait);
        #[expect(clippy::cast_precision_loss, reason = "seconds in a queue")]
        telemetry.wait.record(wait as f64, &action);

        let Some(project) = self.databases.find_project(&message.project).await.map_err(retry)? else {
            // Deleted since the job was queued, and its videos with it.
            span.set("project.found", false);
            return Ok(());
        };
        let db = self.databases.project(&project).map_err(retry)?;
        let platform = self.databases.platform().map_err(retry)?;
        let device = |root: &str| build_device(&self.storage, &format!("{root}/app-{}", project.id));
        let job = Job {
            service: &self.service,
            action: message.action,
            project: &project,
            platform: &platform,
            db: &db,
            files: device(UPLOADS).map_err(retry)?,
            videos: device(VIDEOS).map_err(retry)?,
            span: span.clone(),
        };
        telemetry.inflight.add(1, &action);
        let result = job.run(&message).await;
        telemetry.inflight.add(-1, &action);
        result.map_err(|error| retry(failure::without_signatures(&error.to_string())))
    }
}

/// Says on the span what the message is about.
fn describe(message: &Message, span: &Span) {
    span.set("project.id", message.project.id.as_str());
    span.set("video.id", message.video.id());
    span.set("video.action", message.action.as_str());
    span.set("video.bucket.id", message.video.text("bucketId"));
    span.set("video.file.id", message.video.text("fileId"));
    for (key, document) in
        [("rendition.id", &message.rendition), ("profile.id", &message.profile), ("caption.id", &message.caption)]
    {
        if !document.is_empty() {
            span.set(key, document.id());
        }
    }
}

fn span(config: &Config, action: &str) -> Span {
    appwrite_worker::span(&config.worker, config.queue_name(), action)
}

fn main() -> ExitCode {
    let config: Config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(errors) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            let start = Span::new("process.start");
            start.set("queue.name", "v1-videos");
            start.finish_with(None, Some(SpanFailure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };

    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = span(&config, "process.start");

    let meters = match appwrite_worker::meters(&config.worker, "videos") {
        Ok(meters) => meters,
        Err(error) => {
            start.finish_with(None, Some(error));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };

    let telemetry = meters
        .as_ref()
        .filter(|_| config.is_cloud())
        .map(|provider| Arc::new(OpenTelemetry::from_provider(provider.clone())));
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            start.finish_with(None, Some(SpanFailure::from_error(&error)));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };

    let code = runtime.block_on(async {
        let stop = match queue::shutdown() {
            Ok(stop) => stop,
            Err(error) => {
                start.finish_with(None, Some(SpanFailure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };
        match connect(config, telemetry).await {
            Ok((config, consumer, worker)) => {
                start.finish();
                worker
                    .run(
                        config.consume(),
                        stop,
                        |error| span(&config, ACTION).finish_with(None, Some(SpanFailure::from_error(&error))),
                        async |delivery: &Delivery| consumer.handle(delivery, span(&config, ACTION)).await,
                    )
                    .await;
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
    if let Some(meters) = meters {
        let _ = meters.shutdown();
    }
    Span::flush(SENTRY_FLUSH);
    code
}

/// The shared cache's codec without `utopia-cache`'s process-wide decoded LRU: writes the
/// format `_APP_CACHE_CODEC` names (igbinary when unset) and reads entries by their leading
/// bytes, as `utopia_cache::Compat` does (igbinary, MessagePack, JSON).
///
/// `utopia_cache::Igbinary` keeps up to 3 MiB of raw igbinary payloads (~45–65 MiB once expanded
/// to `php_std::Value`) permanently in static caches tuned for the API server. This worker reads the
/// few rows of a job, so keeping them decoded in process RAM only takes memory from ffmpeg.
#[derive(Debug, Clone, Copy)]
struct DirectCompat {
    writer: AnyCodec,
}

impl Codec for DirectCompat {
    fn encode(&self, value: &php_std::Value) -> utopia_cache::Result<Vec<u8>> {
        match self.writer {
            AnyCodec::Igbinary => Ok(php_std::igbinary::serialize(value)),
            other => other.encode(value),
        }
    }

    fn decode(&self, bytes: &[u8]) -> utopia_cache::Result<php_std::Value> {
        match utopia_cache::Compat::format(bytes) {
            "igbinary" => {
                let owned = bytes::Bytes::copy_from_slice(bytes);
                php_std::igbinary::unserialize(&owned).map_err(|e| CacheError::Runtime(e.to_string()))
            }
            "msgpack" => utopia_cache::MessagePack.decode_uncached(bytes),
            "json" => utopia_cache::Json.decode(bytes),
            _ => Err(CacheError::Runtime("Value carries an unsupported igbinary format version.".into())),
        }
    }
}

pub(crate) fn configure_cache(raw: Cache, config: &Config) -> Arc<Cache> {
    let cache_ns = config.cache_namespace();
    let cache = if cache_ns.is_empty() { raw } else { raw.with_namespace(&cache_ns) };
    Arc::new(cache)
}

async fn connect(
    config: Config,
    telemetry: Option<Arc<OpenTelemetry>>,
) -> Result<(Config, Consumer, Worker), SpanFailure> {
    let start_err = |message: String| SpanFailure::new("process.start", message);

    let cache = match config.cache_dsn() {
        Some(dsn) => {
            let conn = redis::Client::open(dsn.as_str())
                .map_err(|e| start_err(format!("cache open: {e}")))?
                .get_connection_manager()
                .await
                .map_err(|e| start_err(format!("cache connect: {e}")))?;
            let writer = AnyCodec::named(config.redis.cache_codec.as_deref().unwrap_or_default()).map_err(start_err)?;
            let cache = configure_cache(
                Cache::from_dyn(Arc::new(RedisCache::with_codec(conn, DirectCompat { writer }))),
                &config,
            );
            if let Some(telemetry) = telemetry {
                cache.set_telemetry(telemetry);
            }
            cache
        }
        None => Arc::new(Cache::from_dyn(Arc::new(NoCache))),
    };
    let databases = Databases::connect(&config, cache).await.map_err(start_err)?;
    // Said now rather than by the first job.
    build_device(&config.storage, VIDEOS).map_err(start_err)?;
    let realtime = realtime::Redis::connect(config.pubsub_dsn().as_deref()).await.map_err(start_err)?;

    let (ffmpeg, ffprobe) = (FFmpeg::new(), FFprobe::new());
    if !ffmpeg.available().await || !ffprobe.available().await {
        return Err(start_err("ffmpeg and ffprobe have to be on the path".to_owned()));
    }
    // An image without the packager still encodes everything that is not encrypted.
    let shaka = Shaka::new();
    if !shaka.available().await {
        eprintln!("Videos worker: packager is not on the path, so a rendition that has to be encrypted will fail");
    }
    let platform = databases.platform().map_err(start_err)?;
    protection::Encrypt::new(encryption::masters, &config.videos.encryption_key_current).platform(platform).register();

    let publisher = if config.videos.usage_stats == "disabled" {
        None
    } else {
        let dsn = config.queue_dsn(config.queue.usage_dsn.as_ref());
        Some(Arc::new(Publisher::connect(&dsn).await.map_err(|error| SpanFailure::from_error(&error))?))
    };
    let usage = usage::Queue { publisher, name: config.queue.usage.clone() };
    let signing_keys = SigningKeys::from_env(&config.videos.signing_key_current);
    let service = Service {
        settings: config.videos.clone(),
        signing_key: signing_keys.signing_key().map_err(start_err)?.to_owned(),
        masters: encryption::masters,
        ffmpeg,
        ffprobe,
        shaka,
        telemetry: Telemetry::new(&opentelemetry::global::meter("videos")),
        realtime: Arc::new(realtime),
        usage: Arc::new(usage),
        scratch: workspace::SCRATCH.into(),
    };
    let consumer = Consumer { databases, storage: config.storage.clone(), service };

    let queue_dsn = config.queue_dsn(config.queue.videos_dsn.as_ref());
    let worker = Worker::connect(&queue_dsn, config.queue_name()).await.map_err(|e| SpanFailure::from_error(&e))?;
    Ok((config, consumer, worker))
}
