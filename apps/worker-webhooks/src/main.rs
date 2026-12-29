//! The webhooks queue's worker (`v1-webhooks`): delivers signed HTTP POST webhooks to customer
//! endpoints with SSRF protection, per-webhook redelivery tracking, failure pausing, owner alerts,
//! and usage reporting.
//!
//! Runs identically on Appwrite CE and Appwrite Cloud:
//! - Consumes `v1-webhooks` on NATS JetStream or Redis (`utopia-queue::Worker`), sharing the
//!   `worker` consumer with PHP during rolling deploys and draining cleanly on `SIGTERM`.
//! - Logs receiver delivery failures (`error.type: webhook_delivery_failed`) to stdout and retries
//!   them through the broker without sending alerts to Sentry.

mod alert;
mod config;
mod db;
mod delivery;
mod project_key;

use std::future::Future;
use std::pin::Pin;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use appwrite_logging::Logging;
use appwrite_worker::outcome::{self, Outcome};
use serde_json::Value;
use utopia_cache::{AnyCodec, Cache, Compat, Redis as RedisCache};
use utopia_client::PublicInternet;
use utopia_queue::{self as queue, Consume, Delivery, Publisher, Worker};
use utopia_span::{Exporter, Failure, Level, Span, Stdout};

use crate::alert::{
    METRIC_WEBHOOKS_FAILED, METRIC_WEBHOOKS_SENT, OwnerUser, PauseAlert, ProjectRecord, WebhookRecord,
    build_pause_notifications, build_usage_message,
};
use crate::config::{Config, OpenSslKeys};
use crate::db::{PausedWebhook, PlatformDb, purge_cached_platform_document};
use crate::delivery::{DeliveryOutcome, DeliveryRequest, Redelivery, deliver_http, format_failure_logs};

const ACTION: &str = "worker.webhooks";
/// Unpublished receiver failure type: logged to stdout and retried by the broker, never sent to Sentry.
const WEBHOOK_DELIVERY_FAILED: &str = "webhook_delivery_failed";
const SENTRY_FLUSH: Duration = Duration::from_secs(2);

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Platform database and cache abstraction so the delivery flow is unit-testable without a live DB.
trait PlatformStore: Send + Sync {
    fn get_project<'a>(&'a self, project_id: &'a str) -> BoxFuture<'a, Result<Option<ProjectRecord>, String>>;
    fn list_webhooks<'a>(&'a self, project_internal_id: &'a str) -> BoxFuture<'a, Result<Vec<WebhookRecord>, String>>;
    fn record_failure_and_claim_pause<'a>(
        &'a self,
        webhook_id: &'a str,
        project_id: &'a str,
        logs: &'a str,
        threshold: i64,
    ) -> BoxFuture<'a, Result<Option<PausedWebhook>, String>>;
    fn reset_attempts<'a>(&'a self, webhook_id: &'a str, project_id: &'a str) -> BoxFuture<'a, Result<(), String>>;
    fn find_team_owners<'a>(&'a self, team_internal_id: &'a str) -> BoxFuture<'a, Result<Vec<OwnerUser>, String>>;
}

/// Queue publisher abstraction for `v1-notifications` and `v1-stats-usage`.
trait EventSink: Send + Sync {
    fn enqueue_notification<'a>(&'a self, payload: Value) -> BoxFuture<'a, Result<(), String>>;
    fn enqueue_usage<'a>(&'a self, payload: Value) -> BoxFuture<'a, Result<(), String>>;
}

struct LivePlatformStore {
    db: PlatformDb,
    cache: Option<Arc<Cache>>,
}

impl PlatformStore for LivePlatformStore {
    fn get_project<'a>(&'a self, project_id: &'a str) -> BoxFuture<'a, Result<Option<ProjectRecord>, String>> {
        Box::pin(async move { self.db.get_project(project_id).await })
    }

    fn list_webhooks<'a>(&'a self, project_internal_id: &'a str) -> BoxFuture<'a, Result<Vec<WebhookRecord>, String>> {
        Box::pin(async move { self.db.list_webhooks(project_internal_id).await })
    }

    fn record_failure_and_claim_pause<'a>(
        &'a self,
        webhook_id: &'a str,
        project_id: &'a str,
        logs: &'a str,
        threshold: i64,
    ) -> BoxFuture<'a, Result<Option<PausedWebhook>, String>> {
        Box::pin(async move {
            let paused = self.db.record_failure_and_claim_pause(webhook_id, logs, threshold).await?;
            purge_cached_platform_document(
                self.cache.as_deref(),
                self.db.schema(),
                self.db.namespace(),
                "webhooks",
                webhook_id,
            )
            .await;
            purge_cached_platform_document(
                self.cache.as_deref(),
                self.db.schema(),
                self.db.namespace(),
                "projects",
                project_id,
            )
            .await;
            Ok(paused)
        })
    }

    fn reset_attempts<'a>(&'a self, webhook_id: &'a str, project_id: &'a str) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move {
            self.db.reset_attempts(webhook_id).await?;
            purge_cached_platform_document(
                self.cache.as_deref(),
                self.db.schema(),
                self.db.namespace(),
                "webhooks",
                webhook_id,
            )
            .await;
            purge_cached_platform_document(
                self.cache.as_deref(),
                self.db.schema(),
                self.db.namespace(),
                "projects",
                project_id,
            )
            .await;
            Ok(())
        })
    }

    fn find_team_owners<'a>(&'a self, team_internal_id: &'a str) -> BoxFuture<'a, Result<Vec<OwnerUser>, String>> {
        Box::pin(async move { self.db.find_team_owners(team_internal_id).await })
    }
}

struct LiveEventSink {
    notifications_queue: String,
    usage_queue: String,
    notifications: Arc<Publisher>,
    usage: Option<Arc<Publisher>>,
}

impl EventSink for LiveEventSink {
    fn enqueue_notification<'a>(&'a self, payload: Value) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move {
            self.notifications
                .publish(&self.notifications_queue, &payload)
                .await
                .map(|_| ())
                .map_err(|e| format!("publish notification: {e}"))
        })
    }

    fn enqueue_usage<'a>(&'a self, payload: Value) -> BoxFuture<'a, Result<(), String>> {
        Box::pin(async move {
            let Some(usage) = &self.usage else {
                return Ok(());
            };
            usage.publish(&self.usage_queue, &payload).await.map(|_| ()).map_err(|e| format!("publish usage: {e}"))
        })
    }
}

struct WebhookRunner<S: PlatformStore, E: EventSink> {
    config: Config,
    destinations: Arc<PublicInternet>,
    store: S,
    events: E,
    cache: Option<Arc<Cache>>,
}

fn main() -> ExitCode {
    let config: Config = match appwrite_worker::load() {
        Ok(config) => config,
        Err(errors) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            let start = Span::new("process.start");
            start.set("queue.name", "v1-webhooks");
            start.finish_with(None, Some(Failure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };
    Span::set_exporters(exporters(&config));
    let start = span(&config, "process.start");

    let meters = match appwrite_worker::meters(&config.worker, "webhooks") {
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
            Ok((runner, worker)) => {
                start.finish();
                let consume = Consume::fixed(runner.config.concurrency as usize, 0);
                worker
                    .run(
                        consume,
                        stop,
                        |error| span(&runner.config, ACTION).finish_with(None, Some(Failure::from_error(&error))),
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

/// Stdout + Sentry, with receiver delivery failures (`webhook_delivery_failed`) excluded from Sentry
/// to match `Appwrite\Extend\Exception::WEBHOOK_DELIVERY_FAILED` (`publish => false`).
fn exporters(config: &Config) -> Vec<Arc<dyn Exporter>> {
    let mut list: Vec<Arc<dyn Exporter>> = vec![Arc::new(Stdout::new().sampler(appwrite_worker::sample))];
    let logging = Logging {
        config: config.worker.logging.as_ref().map(|dsn| dsn.expose().clone()),
        environment: config.worker.environment.clone(),
        version: config.worker.version.clone(),
        server_name: config.worker.service_identifier.clone().or_else(|| config.worker.hostname.clone()),
    };
    if let Some(sentry) = appwrite_logging::sentry(&logging, appwrite_logging::classify) {
        list.push(Arc::new(
            sentry.sampler(|span| span.error().is_none_or(|err| err.class() != WEBHOOK_DELIVERY_FAILED)),
        ));
    }
    list
}

fn span(config: &Config, action: &str) -> Span {
    appwrite_worker::span(&config.worker, config.queue.name.as_str(), action)
}

async fn connect(config: Config) -> Result<(WebhookRunner<LivePlatformStore, LiveEventSink>, Worker), Failure> {
    let start_err = |message: String| Failure::new("process.start", message);
    let destinations = Arc::new(config.destinations().map_err(start_err)?);
    let keys = OpenSslKeys::from_env();

    let cache = match config.cache_dsn() {
        Some(dsn) => {
            let conn = redis::Client::open(dsn.as_str())
                .map_err(|e| start_err(format!("cache open: {e}")))?
                .get_connection_manager()
                .await
                .map_err(|e| start_err(format!("cache connect: {e}")))?;
            // Reads igbinary, MessagePack and JSON entries, as PHP's and the API's
            // readers do; writes what `_APP_CACHE_CODEC` names, as they do.
            let writer = AnyCodec::named(&config.redis.cache_codec).map_err(start_err)?;
            let raw = Cache::from_dyn(Arc::new(RedisCache::with_codec(conn, Compat::new(writer))));
            let cache = if config.redis.cache_namespace.is_empty() {
                raw
            } else {
                raw.with_namespace(&config.redis.cache_namespace)
            };
            Some(Arc::new(cache))
        }
        None => None,
    };

    let db_dsn = config.platform_db_dsn();
    let db = PlatformDb::connect(&db_dsn, config.platform_namespace(), config.platform_schema(), keys)
        .await
        .map_err(start_err)?;

    let webhooks_dsn = config.resolve_queue_dsn(config.queue.webhooks_dsn.as_ref());
    let notifications_dsn = config.resolve_queue_dsn(config.queue.notifications_dsn.as_ref());

    let worker = Worker::connect(&webhooks_dsn, &config.queue.name).await.map_err(|e| Failure::from_error(&e))?;
    let notifications_pub = Arc::new(
        Publisher::connect(&notifications_dsn).await.map_err(|e| start_err(format!("notifications publisher: {e}")))?,
    );
    let usage_pub = if config.usage_stats_enabled() {
        let usage_dsn = config.resolve_queue_dsn(config.queue.usage_dsn.as_ref());
        if usage_dsn == notifications_dsn {
            Some(notifications_pub.clone())
        } else {
            Some(Arc::new(
                Publisher::connect(&usage_dsn).await.map_err(|e| start_err(format!("usage publisher: {e}")))?,
            ))
        }
    } else {
        None
    };

    let store = LivePlatformStore { db, cache: cache.clone() };
    let events = LiveEventSink {
        notifications_queue: config.queue.notifications_name.clone(),
        usage_queue: config.queue.usage_name.clone(),
        notifications: notifications_pub,
        usage: usage_pub,
    };

    let runner = WebhookRunner { config, destinations, store, events, cache };
    Ok((runner, worker))
}

impl<S: PlatformStore, E: EventSink> WebhookRunner<S, E> {
    async fn handle(&self, delivery: &Delivery) -> Result<(), queue::Failure> {
        self.process(delivery.envelope.pid.as_str(), delivery.attempts, &delivery.envelope.payload).await
    }

    async fn process(&self, pid: &str, attempts: u64, payload: &Value) -> Result<(), queue::Failure> {
        let message_span = span(&self.config, ACTION);
        message_span.set("message.id", pid).set("message.attempt", (attempts + 1) as i64);

        let Some(obj) = payload.as_object().filter(|m| !m.is_empty()) else {
            return finish_retry(message_span, "Error", "Missing payload");
        };

        let events: Vec<String> = obj
            .get("events")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();

        let webhook_payload = match obj.get("body").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            Some(body) => body.to_owned(),
            None => serde_json::to_string(obj.get("payload").unwrap_or(&Value::Null)).unwrap_or_else(|_| "null".into()),
        };

        let user_id = obj
            .get("user")
            .and_then(Value::as_object)
            .and_then(|u| u.get("$id"))
            .map(val_to_string)
            .unwrap_or_default();
        if !user_id.is_empty() {
            message_span.set("user.id", user_id.as_str());
        }

        let event_id = obj.get("eventId").and_then(Value::as_str).unwrap_or("");

        let payload_project = obj.get("project").and_then(Value::as_object);
        let project_id = payload_project.and_then(|p| p.get("$id")).map(val_to_string).unwrap_or_default();
        let expected_seq = payload_project.and_then(|p| p.get("$sequence")).map(val_to_string).unwrap_or_default();

        if !project_id.is_empty() {
            message_span.set("project.id", project_id.as_str());
        }

        // Console project has no webhooks; empty project ID cannot resolve.
        if project_id.is_empty() || project_id == "console" {
            if project_id.is_empty() {
                message_span.set("webhooks.skipped", "project_not_found");
            }
            let reason = if project_id.is_empty() { "project_not_found" } else { "console" };
            outcome::record(&message_span, Outcome::Skipped, Some(reason));
            message_span.finish();
            return Ok(());
        }

        let project = match self.store.get_project(&project_id).await {
            Ok(Some(project)) => {
                if !expected_seq.is_empty() && project.sequence != expected_seq {
                    message_span.set("webhooks.skipped", "project_not_found");
                    outcome::record(&message_span, Outcome::Skipped, Some("project_not_found"));
                    message_span.finish();
                    return Ok(());
                }
                project
            }
            Ok(None) => {
                message_span.set("webhooks.skipped", "project_not_found");
                outcome::record(&message_span, Outcome::Skipped, Some("project_not_found"));
                message_span.finish();
                return Ok(());
            }
            Err(err) => {
                return finish_retry(message_span, "Database", err);
            }
        };

        message_span
            .set("project.sequence", project.sequence.as_str())
            .set("project.region", project.region.as_str())
            .set("project.database", project.database.as_str());

        let webhooks = match self.store.list_webhooks(&project.sequence).await {
            Ok(webhooks) => webhooks,
            Err(err) => return finish_retry(message_span, "Database", err),
        };

        let redelivery = Redelivery::new(self.cache.as_deref(), event_id, pid, attempts, false);
        let user_agent = self.config.user_agent();

        let mut errors: Vec<String> = Vec::new();
        let mut worker_errors: Vec<String> = Vec::new();
        let mut delivered: Vec<String> = Vec::new();

        for webhook in &webhooks {
            if !webhook.enabled {
                continue;
            }
            if !webhook.events.iter().any(|we| events.iter().any(|e| e == we)) {
                continue;
            }
            if redelivery.was_handled(&webhook.id, &message_span).await {
                message_span.set("webhooks.skipped_delivered", webhook.id.as_str());
                continue;
            }
            if let Some(err) = &webhook.http_pass_error {
                worker_errors.push(format!("decrypt httpPass for webhook {}: {err}", webhook.id));
                continue;
            }

            outcome::security(&message_span, "webhook.delivery");
            let delivery_id = redelivery.id(&webhook.id);
            let outcome = deliver_http(DeliveryRequest {
                destinations: self.destinations.clone(),
                user_agent: &user_agent,
                events: &events,
                payload: &webhook_payload,
                webhook,
                user_id: &user_id,
                project: &project,
                delivery_id: &delivery_id,
            })
            .await;

            match self.record_outcome(&events, webhook, &project, &outcome, &message_span).await {
                Ok(Some(err_log)) => errors.push(err_log),
                Ok(None) => delivered.push(webhook.id.clone()),
                Err(infra_err) => {
                    redelivery.record(&delivered, &message_span).await;
                    message_span.set("webhooks.delivered", delivered.len() as i64);
                    return finish_retry(message_span, "Worker", infra_err);
                }
            }
        }

        message_span.set("webhooks.delivered", delivered.len() as i64);
        if worker_errors.is_empty() && errors.is_empty() {
            outcome::record(&message_span, Outcome::Success, None);
            message_span.finish();
            return Ok(());
        }

        redelivery.record(&delivered, &message_span).await;
        if !worker_errors.is_empty() {
            worker_errors.extend(errors);
            return finish_retry(message_span, "Worker", worker_errors.join(" / \n\n"));
        }
        let combined = errors.join(" / \n\n");
        finish_retry(message_span, WEBHOOK_DELIVERY_FAILED, combined)
    }

    async fn record_outcome(
        &self,
        events: &[String],
        webhook: &WebhookRecord,
        project: &ProjectRecord,
        outcome: &DeliveryOutcome,
        span: &Span,
    ) -> Result<Option<String>, String> {
        let (error_log, metric_key) = if outcome.is_failure() {
            let logs = format_failure_logs(&webhook.url, events, outcome);
            let paused = self
                .store
                .record_failure_and_claim_pause(
                    &webhook.id,
                    &project.id,
                    &logs,
                    self.config.webhook.max_failed_attempts,
                )
                .await?;

            if let Some(paused) = paused {
                let owners = self.store.find_team_owners(&project.team_internal_id).await?;
                if !owners.is_empty() {
                    let console_url = self.config.console_url();
                    let body_template = self.config.email_base_template();
                    let notifications = build_pause_notifications(&PauseAlert {
                        owners: &owners,
                        attempts: paused.attempts,
                        status_code: outcome.status_code,
                        webhook,
                        updated_at: &paused.updated_at,
                        project,
                        console_url: &console_url,
                        body_template: &body_template,
                    });
                    for notification in notifications {
                        self.events.enqueue_notification(notification).await?;
                    }
                }
            }
            (Some(logs), METRIC_WEBHOOKS_FAILED)
        } else {
            if webhook.attempts > 0 {
                self.store.reset_attempts(&webhook.id, &project.id).await?;
            }
            (None, METRIC_WEBHOOKS_SENT)
        };

        if self.config.usage_stats_enabled() {
            let usage = build_usage_message(project, &webhook.sequence, metric_key);
            if let Err(err) = self.events.enqueue_usage(usage).await {
                // Match PHP UsagePublisher::enqueue(): never retry a webhook delivery because usage publishing failed.
                span.set("usage.publish.error", err);
            }
        }
        Ok(error_log)
    }
}

fn finish_retry(span: Span, kind: &str, message: impl Into<String>) -> Result<(), queue::Failure> {
    let reason = match kind {
        "Database" => "database",
        "Worker" => "worker",
        WEBHOOK_DELIVERY_FAILED => "delivery_failed",
        _ => "invalid_payload",
    };
    outcome::record(&span, Outcome::Retry, Some(reason));
    span.finish_with(Some(Level::Error), Some(Failure::new(kind, message.into())));
    Err(queue::Failure::Retry)
}

fn val_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use utopia_cache::{Cache, Memory};
    use utopia_config::{Config as _, Environment};
    use utopia_span::Span;

    use super::{
        BoxFuture, Config, EventSink, PausedWebhook, PlatformStore, WEBHOOK_DELIVERY_FAILED, WebhookRunner, exporters,
        finish_retry,
    };
    use crate::alert::{METRIC_WEBHOOKS_FAILED, METRIC_WEBHOOKS_SENT, OwnerUser, ProjectRecord, WebhookRecord};
    use crate::delivery::{sign_sha1, sign_sha256};

    #[derive(Default)]
    struct MockStore {
        projects: Mutex<HashMap<String, ProjectRecord>>,
        webhooks: Mutex<HashMap<String, Vec<WebhookRecord>>>,
        owners: Mutex<Vec<OwnerUser>>,
        reset_calls: Mutex<Vec<String>>,
    }

    impl PlatformStore for Arc<MockStore> {
        fn get_project<'a>(&'a self, project_id: &'a str) -> BoxFuture<'a, Result<Option<ProjectRecord>, String>> {
            Box::pin(async move { Ok(self.projects.lock().unwrap().get(project_id).cloned()) })
        }

        fn list_webhooks<'a>(
            &'a self,
            project_internal_id: &'a str,
        ) -> BoxFuture<'a, Result<Vec<WebhookRecord>, String>> {
            Box::pin(
                async move { Ok(self.webhooks.lock().unwrap().get(project_internal_id).cloned().unwrap_or_default()) },
            )
        }

        fn record_failure_and_claim_pause<'a>(
            &'a self,
            webhook_id: &'a str,
            _project_id: &'a str,
            _logs: &'a str,
            threshold: i64,
        ) -> BoxFuture<'a, Result<Option<PausedWebhook>, String>> {
            Box::pin(async move {
                let mut map = self.webhooks.lock().unwrap();
                for list in map.values_mut() {
                    if let Some(wh) = list.iter_mut().find(|w| w.id == webhook_id) {
                        wh.attempts += 1;
                        let pause = wh.enabled && wh.attempts >= threshold;
                        if pause {
                            wh.enabled = false;
                            return Ok(Some(PausedWebhook {
                                attempts: wh.attempts,
                                updated_at: "2026-01-01T00:00:00.000+00:00".into(),
                            }));
                        }
                        return Ok(None);
                    }
                }
                Ok(None)
            })
        }

        fn reset_attempts<'a>(
            &'a self,
            webhook_id: &'a str,
            _project_id: &'a str,
        ) -> BoxFuture<'a, Result<(), String>> {
            Box::pin(async move {
                self.reset_calls.lock().unwrap().push(webhook_id.to_owned());
                let mut map = self.webhooks.lock().unwrap();
                for list in map.values_mut() {
                    if let Some(wh) = list.iter_mut().find(|w| w.id == webhook_id) {
                        wh.attempts = 0;
                    }
                }
                Ok(())
            })
        }

        fn find_team_owners<'a>(&'a self, _team_internal_id: &'a str) -> BoxFuture<'a, Result<Vec<OwnerUser>, String>> {
            Box::pin(async move { Ok(self.owners.lock().unwrap().clone()) })
        }
    }

    #[derive(Default)]
    struct MockEvents {
        notifications: Mutex<Vec<Value>>,
        usage: Mutex<Vec<Value>>,
    }

    impl EventSink for Arc<MockEvents> {
        fn enqueue_notification<'a>(&'a self, payload: Value) -> BoxFuture<'a, Result<(), String>> {
            Box::pin(async move {
                self.notifications.lock().unwrap().push(payload);
                Ok(())
            })
        }

        fn enqueue_usage<'a>(&'a self, payload: Value) -> BoxFuture<'a, Result<(), String>> {
            Box::pin(async move {
                self.usage.lock().unwrap().push(payload);
                Ok(())
            })
        }
    }

    async fn spawn_http_mock(
        status: &'static str,
        body: &'static str,
    ) -> (String, Arc<Mutex<Vec<(HashMap<String, String>, String)>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let received = Arc::new(Mutex::new(Vec::new()));
        let rec_clone = received.clone();

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let rec = rec_clone.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    let mut header_end = None;
                    let mut content_len = 0usize;
                    while let Ok(n) = socket.read(&mut tmp).await {
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                        if header_end.is_none()
                            && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                        {
                            header_end = Some(pos + 4);
                            let head = String::from_utf8_lossy(&buf[..pos]);
                            for line in head.lines().skip(1) {
                                if let Some((k, v)) = line.split_once(':')
                                    && k.eq_ignore_ascii_case("content-length")
                                {
                                    content_len = v.trim().parse().unwrap_or(0);
                                }
                            }
                        }
                        if let Some(end) = header_end
                            && buf.len() >= end + content_len
                        {
                            break;
                        }
                    }
                    if let Some(end) = header_end {
                        let head = String::from_utf8_lossy(&buf[..end - 4]);
                        let mut headers = HashMap::new();
                        for line in head.lines().skip(1) {
                            if let Some((k, v)) = line.split_once(':') {
                                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
                            }
                        }
                        let req_body = String::from_utf8_lossy(&buf[end..end + content_len]).into_owned();
                        rec.lock().unwrap().push((headers, req_body));
                    }
                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        (format!("http://127.0.0.1:{}/hook", addr.port()), received)
    }

    fn test_config(allow_loopback: bool, max_attempts: &str) -> Config {
        let mut vars = vec![
            ("_APP_VERSION", "1.53.292"),
            ("_APP_EMAIL_SECURITY", "sec@appwrite.io"),
            ("_APP_CONSOLE_URL", "https://console.example.test"),
            ("_APP_WEBHOOK_MAX_FAILED_ATTEMPTS", max_attempts),
        ];
        if allow_loopback {
            vars.push(("_APP_ALLOWED_INTERNAL_ADDRESSES", "127.0.0.1/32"));
        }
        Config::load(&[&Environment::from_iter(vars)]).unwrap()
    }

    #[tokio::test]
    async fn delivers_signed_webhook_with_basic_auth_and_resets_attempts() {
        let (url, received) = spawn_http_mock("200 OK", "ok").await;
        let store = Arc::new(MockStore::default());
        store.projects.lock().unwrap().insert(
            "proj-1".into(),
            ProjectRecord {
                id: "proj-1".into(),
                sequence: "10".into(),
                name: "My App".into(),
                team_internal_id: "team-1".into(),
                region: "fra".into(),
                database: "console".into(),
            },
        );
        store.webhooks.lock().unwrap().insert(
            "10".into(),
            vec![WebhookRecord {
                id: "wh-1".into(),
                sequence: "77".into(),
                name: "Café\r\n通知 🚀".into(),
                url: url.clone(),
                http_user: "alice".into(),
                http_pass: "secret".into(),
                http_pass_error: None,
                security: false,
                events: vec!["users.*.create".into()],
                signature_key: "sig-key-123".into(),
                enabled: true,
                attempts: 3,
            }],
        );
        let events = Arc::new(MockEvents::default());
        let config = test_config(true, "10");
        let destinations = Arc::new(config.destinations().unwrap());
        let runner = WebhookRunner {
            config,
            destinations,
            store: store.clone(),
            events: events.clone(),
            cache: Some(Arc::new(Cache::from_dyn(Arc::new(Memory::new())))),
        };

        let msg = json!({
            "eventId": "evt-1",
            "events": ["users.u1.create", "users.*.create"],
            "project": { "$id": "proj-1", "$sequence": "10" },
            "user": { "$id": "u1" },
            "payload": { "hello": "world" }
        });

        runner.process("pid-1", 0, &msg).await.expect("delivery succeeds");

        let reqs = received.lock().unwrap();
        assert_eq!(reqs.len(), 1);
        let (headers, body) = &reqs[0];
        assert_eq!(body, r#"{"hello":"world"}"#);
        assert_eq!(headers["x-appwrite-webhook-id"], "wh-1");
        assert_eq!(headers["x-appwrite-webhook-name"], "Café通知 🚀");
        assert_eq!(headers["x-appwrite-webhook-user-id"], "u1");
        assert_eq!(headers["x-appwrite-webhook-project-id"], "proj-1");
        assert_eq!(headers["x-appwrite-webhook-events"], "users.u1.create,users.*.create");
        assert_eq!(headers["authorization"], "Basic YWxpY2U6c2VjcmV0");
        assert_eq!(headers["x-appwrite-webhook-signature"], sign_sha1(&url, body, "sig-key-123"));
        let delivery_id = &headers["x-appwrite-webhook-delivery-id"];
        let ts = &headers["x-appwrite-webhook-timestamp"];
        assert_eq!(headers["x-appwrite-webhook-signature-256"], sign_sha256(delivery_id, ts, body, "sig-key-123"));

        assert_eq!(store.reset_calls.lock().unwrap().as_slice(), &["wh-1"]);
        let usage = events.usage.lock().unwrap();
        assert_eq!(usage.len(), 1);
        assert_eq!(usage[0]["metrics"][0]["key"], METRIC_WEBHOOKS_SENT);
        assert_eq!(usage[0]["metrics"][0]["resourceInternalId"], "77");
    }

    #[tokio::test]
    async fn redelivery_retries_only_failed_webhook_and_pauses_with_owner_alert() {
        let (ok_url, ok_received) = spawn_http_mock("200 OK", "ok").await;
        let (fail_url, fail_received) = spawn_http_mock("500 Internal Server Error", "down").await;

        let store = Arc::new(MockStore::default());
        store.projects.lock().unwrap().insert(
            "proj-1".into(),
            ProjectRecord {
                id: "proj-1".into(),
                sequence: "10".into(),
                name: "Prod".into(),
                team_internal_id: "team-1".into(),
                region: "fra".into(),
                database: "console".into(),
            },
        );
        store.owners.lock().unwrap().push(OwnerUser {
            id: "owner-1".into(),
            sequence: "101".into(),
            email: "owner@example.test".into(),
            name: "Ada".into(),
        });
        store.webhooks.lock().unwrap().insert(
            "10".into(),
            vec![
                WebhookRecord {
                    id: "wh-ok".into(),
                    sequence: "1".into(),
                    name: "Healthy".into(),
                    url: ok_url,
                    http_user: String::new(),
                    http_pass: String::new(),
                    http_pass_error: None,
                    security: false,
                    events: vec!["users.*.create".into()],
                    signature_key: "k1".into(),
                    enabled: true,
                    attempts: 0,
                },
                WebhookRecord {
                    id: "wh-fail".into(),
                    sequence: "2".into(),
                    name: "Failing".into(),
                    url: fail_url,
                    http_user: String::new(),
                    http_pass: String::new(),
                    http_pass_error: None,
                    security: false,
                    events: vec!["users.*.create".into()],
                    signature_key: "k2".into(),
                    enabled: true,
                    attempts: 1,
                },
            ],
        );

        let events = Arc::new(MockEvents::default());
        let config = test_config(true, "2");
        let destinations = Arc::new(config.destinations().unwrap());
        let runner = WebhookRunner {
            config,
            destinations,
            store: store.clone(),
            events: events.clone(),
            cache: Some(Arc::new(Cache::from_dyn(Arc::new(Memory::new())))),
        };

        let msg = json!({
            "eventId": "evt-99",
            "events": ["users.*.create"],
            "project": { "$id": "proj-1", "$sequence": "10" },
            "payload": { "x": 1 }
        });

        // Attempt 0: wh-ok succeeds, wh-fail hits attempt 2 -> paused + owner alert sent -> message retries
        let err = runner.process("pid-1", 0, &msg).await.expect_err("must request retry");
        assert!(matches!(err, utopia_queue::Failure::Retry));
        assert_eq!(ok_received.lock().unwrap().len(), 1);
        assert_eq!(fail_received.lock().unwrap().len(), 1);
        assert_eq!(events.notifications.lock().unwrap().len(), 1);
        assert_eq!(
            events.notifications.lock().unwrap()[0]["deduplicationKey"],
            "webhook:wh-fail:paused:2026-01-01T00:00:00.000+00:00"
        );

        // Attempt 1 (redelivery): wh-ok MUST be skipped via Redelivery cache; wh-fail is now disabled -> succeeds!
        runner.process("pid-2", 1, &msg).await.expect("redelivery succeeds without re-sending healthy webhook");
        assert_eq!(ok_received.lock().unwrap().len(), 1, "healthy webhook must not be called twice");
        assert_eq!(fail_received.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn blocks_ssrf_private_loopback_when_not_allowlisted() {
        let (url, received) = spawn_http_mock("200 OK", "should-not-reach").await;
        let store = Arc::new(MockStore::default());
        store.projects.lock().unwrap().insert(
            "proj-1".into(),
            ProjectRecord {
                id: "proj-1".into(),
                sequence: "10".into(),
                name: "Prod".into(),
                team_internal_id: String::new(),
                region: "fra".into(),
                database: "console".into(),
            },
        );
        store.webhooks.lock().unwrap().insert(
            "10".into(),
            vec![WebhookRecord {
                id: "wh-ssrf".into(),
                sequence: "9".into(),
                name: "Internal".into(),
                url,
                http_user: String::new(),
                http_pass: String::new(),
                http_pass_error: None,
                security: false,
                events: vec!["users.*.create".into()],
                signature_key: "k".into(),
                enabled: true,
                attempts: 0,
            }],
        );
        let events = Arc::new(MockEvents::default());
        let config = test_config(false, "10");
        let destinations = Arc::new(config.destinations().unwrap());
        let runner = WebhookRunner { config, destinations, store, events: events.clone(), cache: None };

        let msg = json!({
            "eventId": "evt-ssrf",
            "events": ["users.*.create"],
            "project": { "$id": "proj-1", "$sequence": "10" },
            "payload": {}
        });

        assert!(runner.process("pid-ssrf", 0, &msg).await.is_err());
        assert_eq!(received.lock().unwrap().len(), 0, "SSRF request must never dial loopback");
        assert_eq!(events.usage.lock().unwrap()[0]["metrics"][0]["key"], METRIC_WEBHOOKS_FAILED);
    }

    #[test]
    fn sentry_sampler_drops_webhook_delivery_failed_but_keeps_worker_errors() {
        let cfg = Config::load(&[&Environment::from_iter([
            ("_APP_LOGGING_CONFIG", "sentry://42:pub_key@o0.ingest.sentry.io/"),
            ("_APP_ENV", "production"),
        ])])
        .unwrap();
        let exps = exporters(&cfg);
        assert_eq!(exps.len(), 2);
        let sentry = &exps[1];

        let delivery_fail = Span::new("worker.webhooks");
        delivery_fail.set("level", "error");
        delivery_fail.set_error(utopia_span::Failure::new(WEBHOOK_DELIVERY_FAILED, "500"));
        assert!(!sentry.sample(&delivery_fail), "receiver failure must not alert Sentry");

        let db_fail = Span::new("worker.webhooks");
        db_fail.set("level", "error");
        db_fail.set_error(utopia_span::Failure::new("Database", "connection lost"));
        assert!(sentry.sample(&db_fail), "real worker/DB errors must still alert Sentry");
    }

    #[test]
    fn a_retried_message_records_its_outcome_and_reason() {
        for (kind, reason) in
            [(WEBHOOK_DELIVERY_FAILED, "delivery_failed"), ("Database", "database"), ("Error", "invalid_payload")]
        {
            let span = Span::new("worker.webhooks");
            assert!(finish_retry(span.clone(), kind, "boom").is_err());
            assert_eq!(span.get("outcome").as_str(), Some("retry"), "{kind}");
            assert_eq!(span.get("reason").as_str(), Some(reason), "{kind}");
        }
    }

    #[tokio::test]
    async fn preserves_pre_encoded_body_and_skips_recreated_project_sequence() {
        let (url, received) = spawn_http_mock("200 OK", "ok").await;
        let store = Arc::new(MockStore::default());
        store.projects.lock().unwrap().insert(
            "proj-1".into(),
            ProjectRecord {
                id: "proj-1".into(),
                sequence: "20".into(),
                name: "Recreated".into(),
                team_internal_id: String::new(),
                region: "fra".into(),
                database: "console".into(),
            },
        );
        store.webhooks.lock().unwrap().insert(
            "20".into(),
            vec![WebhookRecord {
                id: "wh-1".into(),
                sequence: "1".into(),
                name: "Hook".into(),
                url: url.clone(),
                http_user: String::new(),
                http_pass: String::new(),
                http_pass_error: None,
                security: false,
                events: vec!["users.*.create".into()],
                signature_key: "k".into(),
                enabled: true,
                attempts: 0,
            }],
        );
        let events = Arc::new(MockEvents::default());
        let config = test_config(true, "10");
        let destinations = Arc::new(config.destinations().unwrap());
        let runner = WebhookRunner { config, destinations, store, events: events.clone(), cache: None };

        // Stale sequence (10 != 20): must skip cleanly with zero deliveries
        let stale = json!({
            "eventId": "evt-stale",
            "events": ["users.*.create"],
            "project": { "$id": "proj-1", "$sequence": "10" },
            "payload": {}
        });
        runner.process("pid-stale", 0, &stale).await.expect("stale sequence skips cleanly");
        assert_eq!(received.lock().unwrap().len(), 0);

        // Matching sequence with pre-encoded `body`: sent verbatim instead of re-encoding `payload`
        let with_body = json!({
            "eventId": "evt-body",
            "events": ["users.*.create"],
            "project": { "$id": "proj-1", "$sequence": "20" },
            "body": r#"{"emptyObject":{}}"#,
            "payload": { "emptyObject": [] }
        });
        runner.process("pid-body", 0, &with_body).await.expect("body delivery succeeds");
        let reqs = received.lock().unwrap();
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].1, r#"{"emptyObject":{}}"#);
        assert_eq!(reqs[0].0["x-appwrite-webhook-signature"], sign_sha1(&url, r#"{"emptyObject":{}}"#, "k"));
    }

    #[tokio::test]
    async fn rejects_response_exceeding_5mib_cap() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut tmp = [0u8; 4096];
                let _ = socket.read(&mut tmp).await;
                let total = crate::delivery::MAX_RESPONSE_BYTES + 4096;
                let header = format!("HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n");
                let _ = socket.write_all(header.as_bytes()).await;
                let chunk = vec![b'a'; 65536];
                let mut sent = 0;
                while sent < total {
                    let take = (total - sent).min(chunk.len());
                    if socket.write_all(&chunk[..take]).await.is_err() {
                        break;
                    }
                    sent += take;
                }
            }
        });

        let store = Arc::new(MockStore::default());
        store.projects.lock().unwrap().insert(
            "proj-big".into(),
            ProjectRecord {
                id: "proj-big".into(),
                sequence: "5".into(),
                name: "Big".into(),
                team_internal_id: String::new(),
                region: "fra".into(),
                database: "console".into(),
            },
        );
        store.webhooks.lock().unwrap().insert(
            "5".into(),
            vec![WebhookRecord {
                id: "wh-big".into(),
                sequence: "5".into(),
                name: "BigResp".into(),
                url: format!("http://127.0.0.1:{}/big", addr.port()),
                http_user: String::new(),
                http_pass: String::new(),
                http_pass_error: None,
                security: false,
                events: vec!["users.*.create".into()],
                signature_key: "k".into(),
                enabled: true,
                attempts: 0,
            }],
        );
        let events = Arc::new(MockEvents::default());
        let config = test_config(true, "10");
        let destinations = Arc::new(config.destinations().unwrap());
        let runner = WebhookRunner { config, destinations, store, events: events.clone(), cache: None };

        let msg = json!({
            "eventId": "evt-big",
            "events": ["users.*.create"],
            "project": { "$id": "proj-big", "$sequence": "5" },
            "payload": {}
        });
        assert!(runner.process("pid-big", 0, &msg).await.is_err());
        assert_eq!(events.usage.lock().unwrap()[0]["metrics"][0]["key"], METRIC_WEBHOOKS_FAILED);
    }

    #[tokio::test]
    async fn skips_usage_when_usage_stats_disabled() {
        let (url, received) = spawn_http_mock("200 OK", "ok").await;
        let store = Arc::new(MockStore::default());
        store.projects.lock().unwrap().insert(
            "proj-nou".into(),
            ProjectRecord {
                id: "proj-nou".into(),
                sequence: "12".into(),
                name: "NoUsage".into(),
                team_internal_id: String::new(),
                region: "fra".into(),
                database: "console".into(),
            },
        );
        store.webhooks.lock().unwrap().insert(
            "12".into(),
            vec![WebhookRecord {
                id: "wh-nou".into(),
                sequence: "12".into(),
                name: "Hook".into(),
                url,
                http_user: String::new(),
                http_pass: String::new(),
                http_pass_error: None,
                security: false,
                events: vec!["users.*.create".into()],
                signature_key: "k".into(),
                enabled: true,
                attempts: 0,
            }],
        );
        let events = Arc::new(MockEvents::default());
        let config = Config::load(&[&Environment::from_iter([
            ("_APP_ALLOWED_INTERNAL_ADDRESSES", "127.0.0.1/32"),
            ("_APP_USAGE_STATS", "disabled"),
        ])])
        .unwrap();
        let destinations = Arc::new(config.destinations().unwrap());
        let runner = WebhookRunner { config, destinations, store, events: events.clone(), cache: None };

        let msg = json!({
            "eventId": "evt-nou",
            "events": ["users.*.create"],
            "project": { "$id": "proj-nou", "$sequence": "12" },
            "payload": {}
        });
        runner.process("pid-nou", 0, &msg).await.expect("delivery succeeds");
        assert_eq!(received.lock().unwrap().len(), 1);
        assert!(events.usage.lock().unwrap().is_empty(), "must not publish usage when _APP_USAGE_STATS=disabled");
    }

    #[tokio::test]
    async fn undecryptable_webhook_does_not_block_sibling_webhooks() {
        let (bad_url, bad_received) = spawn_http_mock("200 OK", "ok").await;
        let (good_url, good_received) = spawn_http_mock("200 OK", "ok").await;

        let store = Arc::new(MockStore::default());
        store.projects.lock().unwrap().insert(
            "proj-iso".into(),
            ProjectRecord {
                id: "proj-iso".into(),
                sequence: "15".into(),
                name: "Iso".into(),
                team_internal_id: String::new(),
                region: "fra".into(),
                database: "console".into(),
            },
        );
        store.webhooks.lock().unwrap().insert(
            "15".into(),
            vec![
                WebhookRecord {
                    id: "wh-bad".into(),
                    sequence: "1".into(),
                    name: "BadKey".into(),
                    url: bad_url,
                    http_user: "alice".into(),
                    http_pass: String::new(),
                    http_pass_error: Some("missing key version 9".into()),
                    security: false,
                    events: vec!["users.*.create".into()],
                    signature_key: "k1".into(),
                    enabled: true,
                    attempts: 0,
                },
                WebhookRecord {
                    id: "wh-good".into(),
                    sequence: "2".into(),
                    name: "Good".into(),
                    url: good_url,
                    http_user: String::new(),
                    http_pass: String::new(),
                    http_pass_error: None,
                    security: false,
                    events: vec!["users.*.create".into()],
                    signature_key: "k2".into(),
                    enabled: true,
                    attempts: 0,
                },
            ],
        );

        let events = Arc::new(MockEvents::default());
        let config = test_config(true, "10");
        let destinations = Arc::new(config.destinations().unwrap());
        let runner = WebhookRunner {
            config,
            destinations,
            store: store.clone(),
            events: events.clone(),
            cache: Some(Arc::new(Cache::from_dyn(Arc::new(Memory::new())))),
        };

        let msg = json!({
            "eventId": "evt-iso",
            "events": ["users.*.create"],
            "project": { "$id": "proj-iso", "$sequence": "15" },
            "payload": {}
        });

        // Attempt 0: sibling delivers, bad webhook is never dialed nor counted as receiver failure, message retries
        assert!(runner.process("pid-iso-1", 0, &msg).await.is_err());
        assert_eq!(good_received.lock().unwrap().len(), 1, "healthy sibling webhook must still be delivered");
        assert_eq!(bad_received.lock().unwrap().len(), 0, "undecryptable webhook must not be dialed");
        assert_eq!(store.webhooks.lock().unwrap()["15"][0].attempts, 0, "bad key must not increment receiver attempts");

        // Attempt 1 after key is restored: good webhook is skipped via redelivery cache, bad webhook delivers
        {
            let mut map = store.webhooks.lock().unwrap();
            let wh = &mut map.get_mut("15").unwrap()[0];
            wh.http_pass = "fixed".into();
            wh.http_pass_error = None;
        }
        runner.process("pid-iso-2", 1, &msg).await.expect("retry delivers previously blocked webhook only");
        assert_eq!(good_received.lock().unwrap().len(), 1, "healthy sibling must not be redelivered");
        assert_eq!(bad_received.lock().unwrap().len(), 1);
    }
}
