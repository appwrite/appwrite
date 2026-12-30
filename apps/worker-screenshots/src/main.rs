//! `worker-screenshots`: consumes `v1-screenshots`, captures light and dark site deployment
//! previews concurrently via the browser service, saves PNGs to storage and the platform
//! `screenshots` bucket, updates `deployments` and `sites`, and emits Realtime console events.

mod browser;
mod config;
mod db;
mod realtime;
mod storage;

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use opentelemetry::KeyValue;
use opentelemetry::metrics::{Counter, Histogram};
use serde_json::Value;
use utopia_cache::telemetry::OpenTelemetry;
use utopia_cache::{AnyCodec, Cache, Codec, Error as CacheError, None as NoCache, Redis as RedisCache};
use utopia_database::datetime::Timestamp;
use utopia_queue::{self as queue, Consume, Delivery, Worker};
use utopia_span::{Failure as SpanFailure, Level, Span, Stdout};

use crate::browser::{
    BrowserClient, BrowserError, HttpBrowserClient, build_capture_headers, framework_screenshot_sleep,
};
use crate::config::{Config, SigningKeys};
use crate::db::{BucketRow, Databases, NewFileRow, ProjectContext, ScreenshotStore};
use crate::realtime::{RealtimePublisher, RedisRealtimePublisher};
use crate::storage::{ScreenshotStorage, UtopiaScreenshotStorage};

const ACTION: &str = "worker.screenshots";
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

/// `RESOURCE_TYPE_SITES` (`app/init/constants.php`).
const RESOURCE_TYPE_SITES: &str = "sites";

/// `Appwrite\Screenshots\Access::BUCKET`.
const SCREENSHOTS_BUCKET_ID: &str = "screenshots";

/// `Appwrite\Event\Message\Screenshot`.
#[derive(Debug, Clone)]
pub struct ScreenshotMessage {
    pub project: ProjectContext,
    pub deployment_id: String,
}

impl ScreenshotMessage {
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let Some(obj) = value.as_object() else {
            return Err("Missing payload".to_owned());
        };
        if obj.is_empty() {
            return Err("Missing payload".to_owned());
        }
        let project = obj.get("project").map(ProjectContext::from_json).unwrap_or_default();
        let deployment_id = match obj.get("deploymentId") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        Ok(Self { project, deployment_id })
    }
}

/// Internal error classification distinguishing permanent failures, browser errors, and retryable errors.
enum CaptureError {
    Permanent(String),
    Browser(BrowserError),
    Transient(String),
}

impl CaptureError {
    fn message(&self) -> &str {
        match self {
            CaptureError::Permanent(m) | CaptureError::Transient(m) => m,
            CaptureError::Browser(e) => &e.message,
        }
    }

    fn should_abandon(&self, is_last_attempt: bool) -> bool {
        match self {
            CaptureError::Permanent(_) => true,
            CaptureError::Browser(e) => e.is_unroutable() || is_last_attempt,
            CaptureError::Transient(_) => is_last_attempt,
        }
    }
}

/// Core runner implementing `Appwrite\Platform\Modules\Functions\Workers\Screenshots::action`
/// and Cloud's `Appwrite\Cloud\Platform\Modules\Functions\Workers\Screenshots::getHeaders`.
pub struct ScreenshotRunner {
    store: Arc<dyn ScreenshotStore>,
    storage: Arc<dyn ScreenshotStorage>,
    browser: Arc<dyn BrowserClient>,
    realtime: Arc<dyn RealtimePublisher>,
    signing_keys: SigningKeys,
    router_override: String,
    force_https: bool,
    is_cloud: bool,
    capture_counter: Counter<u64>,
    capture_duration: Histogram<f64>,
}

impl ScreenshotRunner {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        store: Arc<dyn ScreenshotStore>,
        storage: Arc<dyn ScreenshotStorage>,
        browser: Arc<dyn BrowserClient>,
        realtime: Arc<dyn RealtimePublisher>,
        signing_keys: SigningKeys,
        router_override: String,
        force_https: bool,
        is_cloud: bool,
    ) -> Self {
        let meter = opentelemetry::global::meter("worker-screenshots");
        let capture_counter = meter.u64_counter("worker.screenshots.capture").build();
        let capture_duration = meter.f64_histogram("worker.screenshots.capture.duration").with_unit("s").build();
        Self {
            store,
            storage,
            browser,
            realtime,
            signing_keys,
            router_override,
            force_https,
            is_cloud,
            capture_counter,
            capture_duration,
        }
    }

    fn router_url(&self, rule_domain: &str) -> String {
        config::router_url(&self.router_override, self.force_https, rule_domain)
    }

    /// Handles one `v1-screenshots` delivery, finishing `span` with status and error if retried.
    pub async fn handle(&self, delivery: &Delivery, span: Span) -> Result<(), queue::Failure> {
        let payload = &delivery.envelope.payload;
        appwrite_worker::continue_trace(&span, payload["traceparent"].as_str(), payload["requestId"].as_str());
        span.set("message.attempt", (delivery.attempts + 1) as f64);
        match self.handle_payload(&delivery.envelope.payload, delivery.is_last_attempt, &span).await {
            Ok(()) => {
                span.finish();
                Ok(())
            }
            Err(reason) => {
                span.finish_with(Some(Level::Error), Some(SpanFailure::new("screenshots", reason)));
                Err(queue::Failure::Retry)
            }
        }
    }

    /// Processes a single screenshot payload. Returns `Ok(())` on success or abandon, and
    /// `Err(reason)` when the broker should retry.
    pub async fn handle_payload(&self, payload: &Value, is_last_attempt: bool, span: &Span) -> Result<(), String> {
        let mut msg = ScreenshotMessage::from_json(payload)?;
        span.set("project.id", msg.project.id.as_str());
        span.set("deployment.id", msg.deployment_id.as_str());

        // Production `Appwrite\Event\Message\Screenshot` serializes only `$id`, `$sequence`, and
        // `database`, so hydrate the project's current read roles and team from the platform DB
        // (matching `app/init/worker/message.php`).
        if msg.project.read_permissions.is_empty()
            && let Some(fresh) = self.store.get_project_fresh(&msg.project.id).await?
        {
            msg.project.read_permissions = fresh.read_roles();
            if msg.project.team_id.is_empty() {
                msg.project.team_id = fresh.team_id;
            }
            if msg.project.team_internal_id.is_empty() {
                msg.project.team_internal_id = fresh.team_internal_id;
            }
        }
        let project = &msg.project;

        let Some(deployment) = self.store.get_deployment(project, &msg.deployment_id).await? else {
            self.abandon(project, &msg.deployment_id, "Deployment not found", span);
            return Ok(());
        };

        let site_id = deployment.resource_id.clone();
        span.set("site.id", site_id.as_str());

        let Some(site) = self.store.get_site(project, &site_id).await? else {
            self.abandon(project, &msg.deployment_id, "Site not found", span);
            return Ok(());
        };

        span.set("site.framework", site.framework.as_str());

        let mut bucket: Option<BucketRow> = None;
        let mut uploaded_files: Vec<(String, String)> = Vec::new();

        let result = self
            .run_capture(
                project,
                &deployment.id,
                &deployment.sequence,
                &site.id,
                &site.framework,
                span,
                &mut bucket,
                &mut uploaded_files,
            )
            .await;

        match result {
            Ok(()) => {
                self.record_capture_result("success");
                Ok(())
            }
            Err(err) => {
                let reason = err.message();
                let date = utc_hms();
                let fail_log = format!(
                    "\x1b[90m[{date}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[33m Screenshot capturing failed. Deployment will continue. Reason: {reason} \x1b[0m\n"
                );
                // Best-effort log append — never mask the original error or prevent rollback.
                let _ = self.append_log(project, &site.id, &deployment.id, &fail_log).await;

                self.record_capture_result("failure");

                if let Some(bucket_row) = bucket.as_ref() {
                    self.rollback_screenshots(project, bucket_row, &uploaded_files).await;
                }

                if err.should_abandon(is_last_attempt) {
                    self.abandon(project, &deployment.id, reason, span);
                    return Ok(());
                }

                Err(reason.to_owned())
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_capture(
        &self,
        project: &ProjectContext,
        deployment_id: &str,
        deployment_sequence: &str,
        site_id: &str,
        framework: &str,
        span: &Span,
        bucket_out: &mut Option<BucketRow>,
        uploaded_files: &mut Vec<(String, String)>,
    ) -> Result<(), CaptureError> {
        let rule = self
            .store
            .find_deployment_rule(&project.sequence, deployment_sequence)
            .await
            .map_err(CaptureError::Transient)?
            .ok_or_else(|| CaptureError::Permanent("Rule for deployment not found".to_owned()))?;

        span.set("rule.domain", rule.domain.as_str());
        span.set("rule.trigger", rule.trigger.as_str());

        let bucket = self
            .store
            .get_bucket(SCREENSHOTS_BUCKET_ID)
            .await
            .map_err(CaptureError::Transient)?
            .ok_or_else(|| CaptureError::Permanent("Bucket not found".to_owned()))?;
        *bucket_out = Some(bucket.clone());

        let url = self.router_url(&rule.domain);
        let headers = self.build_headers(project, &rule.domain, &rule.deployment_id).await?;
        let sleep_ms = framework_screenshot_sleep(framework);

        let date = utc_hms();
        let start_log = format!(
            "\x1b[90m[{date}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[97m Screenshot capturing started. \x1b[0m\n"
        );
        self.append_log(project, site_id, deployment_id, &start_log).await.map_err(CaptureError::Transient)?;

        let (light_png, dark_png) = self.capture_themes(&url, &headers, sleep_ms).await?;
        span.set("screenshot.count", 2i64);

        if self.store.get_deployment(project, deployment_id).await.map_err(CaptureError::Transient)?.is_none() {
            return Err(CaptureError::Permanent("Deployment deleted during capture".to_owned()));
        }

        // The project may have moved to another team since the build queued this capture.
        let permissions = match self.store.get_project_fresh(&project.id).await.map_err(CaptureError::Transient)? {
            Some(fresh) => fresh.screenshot_permissions(),
            None => Vec::new(),
        };

        let mut light_file_id = String::new();
        let mut dark_file_id = String::new();

        for (is_light, png) in [(true, light_png), (false, dark_png)] {
            let file_id = utopia_database::id::unique().map_err(|e| CaptureError::Transient(e.to_string()))?;
            let file_name = format!("{file_id}.png");
            let stored = self
                .storage
                .write_png(&project.id, &bucket.id, &file_id, png)
                .await
                .map_err(CaptureError::Transient)?;
            uploaded_files.push((file_id.clone(), stored.path.clone()));

            let file_row = NewFileRow {
                id: file_id.clone(),
                permissions: permissions.clone(),
                bucket_id: bucket.id.clone(),
                bucket_internal_id: bucket.sequence.clone(),
                name: file_name.clone(),
                path: stored.path,
                signature: stored.signature,
                mime_type: "image/png".to_owned(),
                size_original: i64::try_from(stored.size_original).unwrap_or(i64::MAX),
                size_actual: i64::try_from(stored.size_actual).unwrap_or(i64::MAX),
                search: format!("{file_id} {file_name}"),
            };

            self.store.create_file_document(&bucket.sequence, &file_row).await.map_err(CaptureError::Transient)?;

            if is_light {
                light_file_id = file_id;
            } else {
                dark_file_id = file_id;
            }
        }

        let date = utc_hms();
        let finished_log = format!(
            "\x1b[90m[{date}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[97m Screenshot capturing finished. \x1b[0m\n"
        );
        self.append_log(project, site_id, deployment_id, &finished_log).await.map_err(CaptureError::Transient)?;

        let updated_deployment = self
            .store
            .update_deployment_screenshots(project, deployment_id, &light_file_id, &dark_file_id)
            .await
            .map_err(CaptureError::Transient)?
            .ok_or_else(|| CaptureError::Permanent("Deployment deleted during capture".to_owned()))?;

        // The deployment owns them now, and the Deletes worker removes them with it.
        let captured = std::mem::take(uploaded_files);

        let _ = self
            .realtime
            .publish_deployment_update(
                &project.id,
                &project.read_permissions,
                site_id,
                deployment_id,
                Value::Object(updated_deployment.payload),
            )
            .await;

        let site_updated = self
            .store
            .update_site_screenshots(project, site_id, deployment_id, &light_file_id, &dark_file_id)
            .await
            .map_err(|e| {
                *uploaded_files = captured.clone();
                CaptureError::Transient(e)
            })?;

        if !site_updated {
            *uploaded_files = captured;
            return Err(CaptureError::Permanent("Site deleted during capture".to_owned()));
        }

        Ok(())
    }

    async fn build_headers(
        &self,
        project: &ProjectContext,
        rule_domain: &str,
        rule_deployment_id: &str,
    ) -> Result<BTreeMap<String, String>, CaptureError> {
        let signing_key = self.signing_keys.signing_key().map_err(CaptureError::Transient)?;
        let zero_secret = if self.is_cloud {
            self.resolve_zero_secret(project).await.map_err(CaptureError::Transient)?
        } else {
            None
        };
        build_capture_headers(
            signing_key,
            &project.id,
            &project.sequence,
            rule_domain,
            rule_deployment_id,
            zero_secret.as_deref(),
        )
        .map_err(CaptureError::Transient)
    }

    async fn resolve_zero_secret(&self, project: &ProjectContext) -> Result<Option<String>, String> {
        let Some(fresh) = self.store.get_project_fresh(&project.id).await? else {
            return Ok(None);
        };
        if !fresh.labels.iter().any(|l| l == "zero") {
            return Ok(None);
        }
        let team_internal_id = if !fresh.team_internal_id.is_empty() {
            fresh.team_internal_id.as_str()
        } else {
            project.team_internal_id.as_str()
        };
        self.store.find_zero_transfer_secret(&project.sequence, team_internal_id).await
    }

    async fn capture_themes(
        &self,
        url: &str,
        headers: &BTreeMap<String, String>,
        sleep_ms: u64,
    ) -> Result<(Vec<u8>, Vec<u8>), CaptureError> {
        let start = Instant::now();
        let res = self.browser.capture_pair(url, headers, sleep_ms).await;
        let result = if res.is_ok() { "success" } else { "failure" };
        self.capture_duration.record(
            start.elapsed().as_secs_f64(),
            &[
                KeyValue::new("resourceType", RESOURCE_TYPE_SITES),
                KeyValue::new("theme", "both"),
                KeyValue::new("result", result),
            ],
        );
        res.map_err(CaptureError::Browser)
    }

    async fn append_log(
        &self,
        project: &ProjectContext,
        site_id: &str,
        deployment_id: &str,
        log_line: &str,
    ) -> Result<(), String> {
        let Some(updated) = self.store.append_deployment_logs(project, deployment_id, log_line).await? else {
            return Ok(());
        };
        if let Err(err) = self
            .realtime
            .publish_deployment_update(
                &project.id,
                &project.read_permissions,
                site_id,
                deployment_id,
                Value::Object(updated.payload),
            )
            .await
        {
            eprintln!("Realtime send failed: {err}");
        }
        Ok(())
    }

    async fn rollback_screenshots(&self, project: &ProjectContext, bucket: &BucketRow, files: &[(String, String)]) {
        for (file_id, path) in files {
            match self.storage.delete_if_exists(&project.id, path).await {
                Ok(true) => {
                    if let Err(err) = self.store.delete_file_document(&bucket.sequence, file_id).await {
                        eprintln!("Failed to delete screenshot {file_id}: {err}");
                    }
                }
                Ok(false) => {
                    // Keep the row while the object is still there, so it stays findable.
                    eprintln!("Failed to delete screenshot {file_id}: {path}");
                }
                Err(err) => {
                    eprintln!("Failed to delete screenshot {file_id}: {err}");
                }
            }
        }
    }

    fn abandon(&self, project: &ProjectContext, deployment_id: &str, reason: &str, span: &Span) {
        span.set("screenshot.status", "failed");
        span.set("screenshot.reason", reason);
        eprintln!("Screenshot abandoned: project={} deployment={} reason={}", project.id, deployment_id, reason);
    }

    fn record_capture_result(&self, result: &'static str) {
        self.capture_counter
            .add(1, &[KeyValue::new("resourceType", RESOURCE_TYPE_SITES), KeyValue::new("result", result)]);
    }
}

fn utc_hms() -> String {
    let iso = Timestamp::now().format_tz();
    // `YYYY-MM-DDTHH:MM:SS.mmm+00:00` -> `HH:MM:SS`
    iso.get(11..19).unwrap_or("00:00:00").to_owned()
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
            start.set("queue.name", "v1-screenshots");
            start.finish_with(None, Some(SpanFailure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };

    Span::set_exporters(appwrite_worker::exporters(&config.worker));
    let start = span(&config, "process.start");

    let meters = match appwrite_worker::meters(&config.worker, "screenshots") {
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
            Ok((config, runner, worker)) => {
                start.finish();
                let consume = Consume::fixed(usize::try_from(config.concurrency).unwrap_or(1).max(1), 0);
                worker
                    .run(
                        consume,
                        stop,
                        |error| span(&config, ACTION).finish_with(None, Some(SpanFailure::from_error(&error))),
                        async |delivery: &Delivery| runner.handle(delivery, span(&config, ACTION)).await,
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
/// to `php_std::Value`) permanently in static caches tuned for the API server. This worker mounts
/// Redis primarily to invalidate keys on document updates and reads deployments once (each with
/// potentially large `buildLogs`), so retaining decoded payloads in process RAM only bloats RSS.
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
) -> Result<(Config, ScreenshotRunner, Worker), SpanFailure> {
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

    let store: Arc<dyn ScreenshotStore> = Arc::new(Databases::connect(&config, cache).await.map_err(start_err)?);
    let realtime: Arc<dyn RealtimePublisher> =
        Arc::new(RedisRealtimePublisher::connect(config.pubsub_dsn().as_deref()).await.map_err(start_err)?);
    let storage: Arc<dyn ScreenshotStorage> =
        Arc::new(UtopiaScreenshotStorage::new(&config.storage).map_err(start_err)?);
    let browser: Arc<dyn BrowserClient> = Arc::new(HttpBrowserClient::new(
        config.screenshots.browser_host.clone(),
        Duration::from_secs(config.screenshots.timeout),
    ));
    let signing_keys = SigningKeys::from_env(&config.screenshots.signing_key_current);
    signing_keys.signing_key().map_err(|e| start_err(e.to_owned()))?;

    let queue_name = config.queue_name().to_owned();
    let queue_dsn = config.screenshots_queue_dsn();
    let worker = Worker::connect(&queue_dsn, &queue_name).await.map_err(|e| SpanFailure::from_error(&e))?;

    let runner = ScreenshotRunner::new(
        store,
        storage,
        browser,
        realtime,
        signing_keys,
        config.screenshots.router.clone(),
        config.screenshots.force_https != "disabled",
        config.is_cloud(),
    );

    Ok((config, runner, worker))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use async_trait::async_trait;
    use serde_json::{Map, json};

    use super::*;
    use crate::db::{DeploymentRow, FreshProject, RuleRow, SiteRow};
    use crate::storage::StoredFile;

    #[derive(Default)]
    struct FakeStore {
        deployments: Mutex<HashMap<String, DeploymentRow>>,
        sites: Mutex<HashMap<String, SiteRow>>,
        rules: Mutex<HashMap<(String, String), RuleRow>>,
        buckets: Mutex<HashMap<String, BucketRow>>,
        projects: Mutex<HashMap<String, FreshProject>>,
        zero_secrets: Mutex<HashMap<(String, String), String>>,
        files: Mutex<HashMap<String, NewFileRow>>,
        deleted_files: Mutex<Vec<String>>,
        delete_deployment_after_capture: Mutex<bool>,
        delete_site_before_update: Mutex<bool>,
    }

    impl FakeStore {
        fn seeded() -> Self {
            let store = Self::default();
            let mut payload = Map::new();
            payload.insert("$id".to_owned(), json!("dep1"));
            payload.insert("$sequence".to_owned(), json!("101"));
            payload.insert("resourceId".to_owned(), json!("site1"));
            payload.insert("buildLogs".to_owned(), json!("build ok\n"));
            store.deployments.lock().unwrap().insert(
                "dep1".to_owned(),
                DeploymentRow {
                    id: "dep1".to_owned(),
                    sequence: "101".to_owned(),
                    resource_id: "site1".to_owned(),
                    build_logs: "build ok\n".to_owned(),
                    payload,
                },
            );
            store
                .sites
                .lock()
                .unwrap()
                .insert("site1".to_owned(), SiteRow { id: "site1".to_owned(), framework: "vue".to_owned() });
            store.rules.lock().unwrap().insert(
                ("42".to_owned(), "101".to_owned()),
                RuleRow {
                    domain: "dep1.appwrite.network".to_owned(),
                    trigger: "deployment".to_owned(),
                    deployment_id: "dep1".to_owned(),
                },
            );
            store
                .buckets
                .lock()
                .unwrap()
                .insert("screenshots".to_owned(), BucketRow { id: "screenshots".to_owned(), sequence: "9".to_owned() });
            store.projects.lock().unwrap().insert(
                "proj1".to_owned(),
                FreshProject {
                    team_id: "team1".to_owned(),
                    team_internal_id: "7".to_owned(),
                    read_permission_strings: vec![r#"read("team:team1")"#.to_owned()],
                    labels: vec!["zero".to_owned()],
                },
            );
            store.zero_secrets.lock().unwrap().insert(("42".to_owned(), "7".to_owned()), "zero-secret-123".to_owned());
            store
        }
    }

    #[async_trait]
    impl ScreenshotStore for FakeStore {
        async fn get_deployment(&self, _p: &ProjectContext, id: &str) -> Result<Option<DeploymentRow>, String> {
            Ok(self.deployments.lock().unwrap().get(id).cloned())
        }

        async fn get_site(&self, _p: &ProjectContext, id: &str) -> Result<Option<SiteRow>, String> {
            Ok(self.sites.lock().unwrap().get(id).cloned())
        }

        async fn find_deployment_rule(&self, pseq: &str, dseq: &str) -> Result<Option<RuleRow>, String> {
            Ok(self.rules.lock().unwrap().get(&(pseq.to_owned(), dseq.to_owned())).cloned())
        }

        async fn get_bucket(&self, id: &str) -> Result<Option<BucketRow>, String> {
            Ok(self.buckets.lock().unwrap().get(id).cloned())
        }

        async fn get_project_fresh(&self, id: &str) -> Result<Option<FreshProject>, String> {
            Ok(self.projects.lock().unwrap().get(id).cloned())
        }

        async fn find_zero_transfer_secret(&self, pseq: &str, tseq: &str) -> Result<Option<String>, String> {
            Ok(self.zero_secrets.lock().unwrap().get(&(pseq.to_owned(), tseq.to_owned())).cloned())
        }

        async fn append_deployment_logs(
            &self,
            _p: &ProjectContext,
            id: &str,
            line: &str,
        ) -> Result<Option<DeploymentRow>, String> {
            let mut map = self.deployments.lock().unwrap();
            let Some(dep) = map.get_mut(id) else { return Ok(None) };
            dep.build_logs.push_str(line);
            dep.payload.insert("buildLogs".to_owned(), json!(dep.build_logs));
            Ok(Some(dep.clone()))
        }

        async fn create_file_document(&self, _bucket_seq: &str, file: &NewFileRow) -> Result<(), String> {
            self.files.lock().unwrap().insert(file.id.clone(), file.clone());
            Ok(())
        }

        async fn delete_file_document(&self, _bucket_seq: &str, file_id: &str) -> Result<(), String> {
            self.files.lock().unwrap().remove(file_id);
            self.deleted_files.lock().unwrap().push(file_id.to_owned());
            Ok(())
        }

        async fn update_deployment_screenshots(
            &self,
            _p: &ProjectContext,
            id: &str,
            light: &str,
            dark: &str,
        ) -> Result<Option<DeploymentRow>, String> {
            if *self.delete_deployment_after_capture.lock().unwrap() {
                self.deployments.lock().unwrap().remove(id);
                return Ok(None);
            }
            let mut map = self.deployments.lock().unwrap();
            let Some(dep) = map.get_mut(id) else { return Ok(None) };
            dep.payload.insert("screenshotLight".to_owned(), json!(light));
            dep.payload.insert("screenshotDark".to_owned(), json!(dark));
            Ok(Some(dep.clone()))
        }

        async fn update_site_screenshots(
            &self,
            _p: &ProjectContext,
            id: &str,
            _deployment_id: &str,
            _light: &str,
            _dark: &str,
        ) -> Result<bool, String> {
            if *self.delete_site_before_update.lock().unwrap() {
                self.sites.lock().unwrap().remove(id);
                return Ok(false);
            }
            Ok(self.sites.lock().unwrap().contains_key(id))
        }
    }

    #[derive(Default)]
    struct FakeStorage {
        objects: Mutex<HashMap<String, Vec<u8>>>,
        fail_delete: Mutex<bool>,
    }

    #[async_trait]
    impl ScreenshotStorage for FakeStorage {
        async fn write_png(&self, proj: &str, bucket: &str, id: &str, png: Vec<u8>) -> Result<StoredFile, String> {
            let path = format!("/storage/uploads/app-{proj}/{bucket}/{id}.png");
            let size = png.len() as u64;
            self.objects.lock().unwrap().insert(path.clone(), png);
            Ok(StoredFile { path, signature: "deadbeef".to_owned(), size_original: size, size_actual: size })
        }

        async fn delete_if_exists(&self, _proj: &str, path: &str) -> Result<bool, String> {
            if *self.fail_delete.lock().unwrap() {
                return Ok(false);
            }
            self.objects.lock().unwrap().remove(path);
            Ok(true)
        }
    }

    struct BrowserCall {
        url: String,
        headers: BTreeMap<String, String>,
        sleep_ms: u64,
    }

    struct FakeBrowser {
        calls: Mutex<Vec<BrowserCall>>,
        error: Mutex<Option<BrowserError>>,
    }

    impl FakeBrowser {
        fn ok() -> Self {
            Self { calls: Mutex::new(Vec::new()), error: Mutex::new(None) }
        }

        fn failing(err: BrowserError) -> Self {
            Self { calls: Mutex::new(Vec::new()), error: Mutex::new(Some(err)) }
        }
    }

    #[async_trait]
    impl BrowserClient for FakeBrowser {
        async fn capture(
            &self,
            url: &str,
            theme: &str,
            headers: &BTreeMap<String, String>,
            sleep_ms: u64,
        ) -> Result<Vec<u8>, BrowserError> {
            self.calls.lock().unwrap().push(BrowserCall { url: url.to_owned(), headers: headers.clone(), sleep_ms });
            if let Some(err) = self.error.lock().unwrap().clone() {
                return Err(err);
            }
            Ok(format!("png-{theme}").into_bytes())
        }
    }

    struct RealtimeEvent {
        roles: Vec<String>,
    }

    #[derive(Default)]
    struct FakeRealtime {
        events: Mutex<Vec<RealtimeEvent>>,
    }

    #[async_trait]
    impl RealtimePublisher for FakeRealtime {
        async fn publish_deployment_update(
            &self,
            _project_id: &str,
            roles: &[String],
            _site_id: &str,
            _deployment_id: &str,
            _payload: Value,
        ) -> Result<(), String> {
            self.events.lock().unwrap().push(RealtimeEvent { roles: roles.to_vec() });
            Ok(())
        }
    }

    /// Mirrors production `Appwrite\Event\Message\Screenshot::toArray()`, which serializes only
    /// `$id`, `$sequence`, and `database` (no `readPermissions` or `teamId`).
    fn make_payload(deployment_id: &str) -> Value {
        json!({
            "project": {
                "$id": "proj1",
                "$sequence": "42",
                "database": "database_db_main"
            },
            "deploymentId": deployment_id
        })
    }

    fn test_keys() -> SigningKeys {
        SigningKeys {
            versions: HashMap::from([("1".to_owned(), "test-secret-key".to_owned())]),
            current: "1".to_owned(),
        }
    }

    #[tokio::test]
    async fn happy_path_captures_both_themes_with_zero_token_stores_pngs_and_publishes_realtime() {
        let store = Arc::new(FakeStore::seeded());
        let storage = Arc::new(FakeStorage::default());
        let browser = Arc::new(FakeBrowser::ok());
        let realtime = Arc::new(FakeRealtime::default());

        let runner = ScreenshotRunner::new(
            store.clone(),
            storage.clone(),
            browser.clone(),
            realtime.clone(),
            test_keys(),
            String::new(),
            true,
            true,
        );

        let span = Span::new("screenshots");
        runner.handle_payload(&make_payload("dep1"), false, &span).await.unwrap();

        // Both themes captured concurrently with vue's 5000ms sleep and Cloud Zero header.
        let calls = browser.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        for call in calls.iter() {
            assert_eq!(call.url, "https://dep1.appwrite.network/");
            assert_eq!(call.sleep_ms, 5000);
            assert_eq!(call.headers.get("x-appwrite-project").map(String::as_str), Some("proj1"));
            assert_eq!(call.headers.get("x-appwrite-hostname").map(String::as_str), Some("dep1.appwrite.network"));
            assert!(call.headers.get("x-appwrite-key").unwrap().starts_with("ephemeral_"));
            assert_eq!(
                call.headers.get("x-appwrite-zero-token").map(String::as_str),
                Some(browser::zero_access_token("zero-secret-123").as_str())
            );
        }

        // Two PNGs persisted in storage + platform bucket with fresh project read permissions.
        assert_eq!(storage.objects.lock().unwrap().len(), 2);
        let files = store.files.lock().unwrap();
        assert_eq!(files.len(), 2);
        for f in files.values() {
            assert_eq!(f.permissions, vec![r#"read("team:team1")"#]);
            assert_eq!(f.mime_type, "image/png");
        }

        // Deployment updated with both screenshot IDs and start+finish ANSI logs.
        let dep = store.deployments.lock().unwrap().get("dep1").unwrap().clone();
        assert!(dep.build_logs.contains("Screenshot capturing started."));
        assert!(dep.build_logs.contains("Screenshot capturing finished."));
        assert!(!dep.payload["screenshotLight"].as_str().unwrap().is_empty());
        assert!(!dep.payload["screenshotDark"].as_str().unwrap().is_empty());

        // 3 Realtime updates: started log, finished log, and screenshot IDs update, each carrying
        // the hydrated project read roles even though the queue message omits `readPermissions`.
        let rt_events = realtime.events.lock().unwrap();
        assert_eq!(rt_events.len(), 3);
        for ev in rt_events.iter() {
            assert_eq!(ev.roles, vec!["team:team1"]);
        }
    }

    #[tokio::test]
    async fn rolls_back_files_and_abandons_when_site_deleted_mid_capture() {
        let store = Arc::new(FakeStore::seeded());
        *store.delete_site_before_update.lock().unwrap() = true;
        let storage = Arc::new(FakeStorage::default());
        let browser = Arc::new(FakeBrowser::ok());
        let realtime = Arc::new(FakeRealtime::default());

        let runner = ScreenshotRunner::new(
            store.clone(),
            storage.clone(),
            browser,
            realtime,
            test_keys(),
            String::new(),
            true,
            false,
        );

        let span = Span::new("screenshots");
        // PermanentFailure abandons cleanly (Ok(())) after rolling back both uploaded files.
        runner.handle_payload(&make_payload("dep1"), false, &span).await.unwrap();
        assert!(storage.objects.lock().unwrap().is_empty());
        assert!(store.files.lock().unwrap().is_empty());
        assert_eq!(store.deleted_files.lock().unwrap().len(), 2);
        let dep = store.deployments.lock().unwrap().get("dep1").unwrap().clone();
        assert!(dep.build_logs.contains("Site deleted during capture"));
    }

    #[tokio::test]
    async fn keeps_db_file_row_when_storage_delete_fails_during_rollback() {
        let store = Arc::new(FakeStore::seeded());
        *store.delete_deployment_after_capture.lock().unwrap() = true;
        let storage = Arc::new(FakeStorage::default());
        *storage.fail_delete.lock().unwrap() = true;
        let browser = Arc::new(FakeBrowser::ok());
        let realtime = Arc::new(FakeRealtime::default());

        let runner = ScreenshotRunner::new(
            store.clone(),
            storage.clone(),
            browser,
            realtime,
            test_keys(),
            String::new(),
            true,
            false,
        );

        runner.handle_payload(&make_payload("dep1"), false, &Span::new("screenshots")).await.unwrap();
        // Object delete returned false -> DB rows must stay intact so objects remain findable.
        assert_eq!(store.files.lock().unwrap().len(), 2);
        assert!(store.deleted_files.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn retries_transient_browser_error_then_abandons_on_last_attempt_or_unroutable() {
        let store = Arc::new(FakeStore::seeded());
        let storage = Arc::new(FakeStorage::default());
        let browser = Arc::new(FakeBrowser::failing(BrowserError::new("browser crashed", 500)));
        let realtime = Arc::new(FakeRealtime::default());

        let runner = ScreenshotRunner::new(
            store.clone(),
            storage.clone(),
            browser,
            realtime.clone(),
            test_keys(),
            String::new(),
            false,
            false,
        );

        // First attempt retries.
        let res = runner.handle_payload(&make_payload("dep1"), false, &Span::new("screenshots")).await;
        assert!(res.is_err());

        // Last attempt abandons cleanly.
        runner.handle_payload(&make_payload("dep1"), true, &Span::new("screenshots")).await.unwrap();

        // Unroutable error abandons immediately even when is_last_attempt == false.
        let unroutable_runner = ScreenshotRunner::new(
            store,
            storage,
            Arc::new(FakeBrowser::failing(BrowserError::new("Host 10.0.0.1 is not publicly routable", 400))),
            realtime,
            test_keys(),
            String::new(),
            false,
            false,
        );
        unroutable_runner.handle_payload(&make_payload("dep1"), false, &Span::new("screenshots")).await.unwrap();
    }

    #[tokio::test]
    async fn abandons_when_deployment_or_site_missing() {
        let store = Arc::new(FakeStore::seeded());
        let storage = Arc::new(FakeStorage::default());
        let browser = Arc::new(FakeBrowser::ok());
        let realtime = Arc::new(FakeRealtime::default());

        let runner = ScreenshotRunner::new(
            store.clone(),
            storage,
            browser.clone(),
            realtime,
            test_keys(),
            String::new(),
            false,
            false,
        );

        runner.handle_payload(&make_payload("missing-dep"), false, &Span::new("screenshots")).await.unwrap();
        assert!(browser.calls.lock().unwrap().is_empty());

        store.sites.lock().unwrap().remove("site1");
        runner.handle_payload(&make_payload("dep1"), false, &Span::new("screenshots")).await.unwrap();
        assert!(browser.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn direct_codec_writes_its_writer_s_bytes_and_reads_every_shared_format() {
        let mut arr = php_std::Array::new();
        arr.set(php_std::ArrayKey::from("time"), php_std::Value::Int(1_700_000_000));
        arr.set(php_std::ArrayKey::from("data"), php_std::Value::from("screenshot"));
        let val = php_std::Value::Array(arr);
        let entries = [
            utopia_cache::Igbinary.encode(&val).unwrap(),
            utopia_cache::MessagePack.encode(&val).unwrap(),
            utopia_cache::Json.encode(&val).unwrap(),
        ];

        for writer in [AnyCodec::Igbinary, AnyCodec::MessagePack, AnyCodec::Json] {
            let codec = DirectCompat { writer };
            assert_eq!(codec.encode(&val).unwrap(), writer.encode(&val).unwrap(), "{writer:?}");
            for entry in &entries {
                assert_eq!(codec.decode(entry).unwrap(), val, "{writer:?}");
            }
            assert!(codec.decode(b"").is_err());
            assert!(codec.decode(b"\0\0\0\x09anything").is_err());
        }
    }
}
