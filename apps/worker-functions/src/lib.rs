//! The functions queue's worker (`v1-functions`): executes asynchronous HTTP, scheduled, and
//! event-triggered Appwrite Functions via the OpenRuntimes Executor.
//!
//! Runs identically on Appwrite CE and Appwrite Cloud:
//! - Consumes `v1-functions` on NATS JetStream or Redis (`utopia-queue::Worker`), holding leases
//!   alive for executions up to 900s and draining cleanly on `SIGTERM`.
//! - Async `http` executions carrying an enriched `deployment` + `function` + `ProjectContext`
//!   execute with zero database reads.
//! - Scheduled (`schedule`) and event-triggered (`events`) executions query only the minimal
//!   project/platform rows needed and share redelivery tracking via `utopia-cache`.
//!
//! Downstream editions can decide which event and scheduled runs start, without adding
//! edition-specific code to CE, by calling [`run_with`] with a custom [`RunPolicy`] builder.

mod config;
mod db;
mod events;
mod executor;
mod policy;
mod project_key;
mod runtimes;

use std::collections::HashMap;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use opentelemetry::KeyValue;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use redis::aio::ConnectionManager;
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utopia_auth::jwt::Hs256;
use utopia_cache::{Cache, Redis as RedisCache};
use utopia_config::{Config as _, Environment, Errors, File, Yaml};
use utopia_database::{datetime, id};
use utopia_dsn::Dsn;
use utopia_lock::{Distributed, Lock};
use utopia_queue::{Consume, Delivery, Failure as QueueFailure, Worker};
use utopia_span::exporter::SentryField;
use utopia_span::{Exporter, Failure, Level, Sentry, Span, Stdout};
use utopia_telemetry::OtlpExporter;

pub use crate::config::Config;
use crate::config::OpenSslKeys;
use crate::db::{Databases, ScheduleStore};
pub use crate::events::ProjectContext;
use crate::events::{
    ALLOWLIST_HEADERS_REQUEST, ALLOWLIST_HEADERS_RESPONSE, DeploymentPayload, FunctionMessage, FunctionRecord,
    Publishers, Redelivery, UserContext, build_execution_message, build_function_event_message,
    build_realtime_messages, build_usage_message, build_webhook_message, execution_public_payload,
    filter_allowlisted_headers, generate_execution_update_events, should_drop_execution_log, strip_reserved_headers,
    truncate_output,
};
use crate::executor::{ExecutionRequest, Executor, microtime_now};
pub use crate::policy::{DefaultRunPolicy, PolicyContext, RunPolicy};
use crate::runtimes::{
    API_KEY_EPHEMERAL, APP_VERSION_STABLE, KEY_PURPOSE, KEY_PURPOSE_CLAIM, RuntimeRegistry, function_scopes,
    specification, start_command,
};

const ACTION: &str = "worker.functions";
const SENTRY_FLUSH: Duration = Duration::from_secs(2);
/// `APP_PROJECT_ACCESS` / `BILLING_TEAM_ACCESS` (24 hours).
const PROJECT_ACCESS_TTL_SECS: i64 = 24 * 60 * 60;
const EVENT_PAGE_LIMIT: usize = 100;
/// The error of an execution whose run the policy refused.
const REFUSED: &str =
    "The execution was not started because the project or its organization can no longer run this function.";

struct AppState {
    config: Config,
    keys: OpenSslKeys,
    runtimes: RuntimeRegistry,
    sample_rates: HashMap<i64, f64>,
    executor: Executor,
    db: Databases,
    publishers: Publishers,
    cache: Cache,
    locks_redis: ConnectionManager,
}

/// Runs `worker-functions` with [`DefaultRunPolicy`].
pub fn run() -> ExitCode {
    run_with(async |_| Ok(DefaultRunPolicy))
}

/// Runs `worker-functions` with a custom [`RunPolicy`].
pub fn run_with<P, F>(build_policy: F) -> ExitCode
where
    P: RunPolicy + 'static,
    F: AsyncFnOnce(&PolicyContext<'_>) -> Result<P, String>,
{
    let config = match load() {
        Ok(config) => config,
        Err(errors) => {
            Span::set_exporters(vec![Arc::new(Stdout::new())]);
            Span::new("process.start").finish_with(None, Some(Failure::new("process.start", errors.to_string())));
            return ExitCode::FAILURE;
        }
    };
    Span::set_exporters(exporters(&config));
    let start = span(&config, "process.start");

    let keys = match OpenSslKeys::from_env(&config.openssl_key_current) {
        Ok(keys) => keys,
        Err(error) => {
            start.finish_with(None, Some(Failure::new("process.start", error)));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };
    let sample_rates = match config.sample_rates() {
        Ok(rates) => rates,
        Err(error) => {
            start.finish_with(None, Some(Failure::new("process.start", error)));
            Span::flush(SENTRY_FLUSH);
            return ExitCode::FAILURE;
        }
    };
    let meters = match meters(&config) {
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
        let stop = match utopia_queue::shutdown() {
            Ok(stop) => stop,
            Err(error) => {
                start.finish_with(None, Some(Failure::from_error(&error)));
                return ExitCode::FAILURE;
            }
        };
        let policy = match build_policy(&PolicyContext {
            config: &config,
            platform_namespace: &config.platform_namespace(),
            console_dsn: &config.console_db_dsn(),
        })
        .await
        {
            Ok(policy) => policy,
            Err(error) => {
                start.finish_with(None, Some(Failure::new("process.start", error)));
                return ExitCode::FAILURE;
            }
        };
        match connect(config, keys, sample_rates).await {
            Ok((state, worker)) => {
                let state = Arc::new(state);
                let concurrency = state.config.concurrency.max(1) as usize;
                start.finish();
                worker
                    .run(
                        Consume::fixed(concurrency, 0),
                        stop,
                        |error| {
                            span(&state.config, ACTION).finish_with(None, Some(Failure::from_error(&error)));
                        },
                        async |delivery: &Delivery| handle_delivery(&state, &policy, delivery).await,
                    )
                    .await;
                span(&state.config, "process.stop").finish();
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

fn load() -> Result<Config, Errors> {
    let environment = Environment::new();
    match std::env::args_os().nth(1) {
        Some(path) => Config::load(&[&File::new(path, Yaml), &environment]),
        None => Config::load(&[&environment]),
    }
}

async fn connect(
    config: Config,
    keys: OpenSslKeys,
    sample_rates: HashMap<i64, f64>,
) -> Result<(AppState, Worker), Failure> {
    let queue_dsn = config.resolve_queue_dsn(config.queue.functions_dsn.as_ref());
    let worker =
        Worker::connect(&queue_dsn, &config.queue.functions_name).await.map_err(|e| Failure::from_error(&e))?;
    let publishers = Publishers::connect(&config).await.map_err(|e| Failure::new("connect.publishers", e))?;
    let db = Databases::connect(&config, keys.clone()).await.map_err(|e| Failure::new("connect.db", e))?;

    let cache_url = config.resolve_redis_dsn(config.redis.cache.as_ref());
    let cache_conn = redis::Client::open(cache_url.as_str())
        .map_err(|e| Failure::new("connect.cache", e.to_string()))?
        .get_connection_manager()
        .await
        .map_err(|e| Failure::new("connect.cache", e.to_string()))?;
    let raw_cache = Cache::from_dyn(Arc::new(RedisCache::new(cache_conn.clone())));
    let cache = if config.redis.cache_namespace.is_empty() {
        raw_cache
    } else {
        raw_cache.with_namespace(&config.redis.cache_namespace)
    };

    let locks_url = config.resolve_redis_dsn(config.redis.locks.as_ref());
    let locks_redis = if locks_url == cache_url {
        cache_conn
    } else {
        redis::Client::open(locks_url.as_str())
            .map_err(|e| Failure::new("connect.locks", e.to_string()))?
            .get_connection_manager()
            .await
            .map_err(|e| Failure::new("connect.locks", e.to_string()))?
    };

    let runtimes = RuntimeRegistry::for_host(&config.runtimes_v2_allowlist());
    let executor = Executor::new(config.executor.host.clone(), config.executor.secret.expose().clone());

    Ok((AppState { config, keys, runtimes, sample_rates, executor, db, publishers, cache, locks_redis }, worker))
}

async fn handle_delivery(state: &AppState, policy: &impl RunPolicy, delivery: &Delivery) -> Result<(), QueueFailure> {
    let span = span(&state.config, ACTION);
    span.set("queue.pid", delivery.envelope.pid.as_str());
    span.set("message.timestamp", delivery.envelope.timestamp.to_string());
    span.set("message.attempt", (delivery.attempts + 1) as i64);

    let result = process_message(state, policy, delivery, &span).await;
    // `outcome` and `reason` as `appwrite_worker::outcome` writes them; `execution.skipped` stays for one release.
    match &result {
        Ok(()) => {
            // A subscriber failed but its redelivery could not be recorded, so the message is acknowledged.
            if !span.get("event.subscriber.failure").is_null() {
                span.set("outcome", "failed").set("reason", "subscriber_failed");
            } else if let Some(reason) = span.get("execution.skipped").as_str().map(str::to_owned) {
                span.set("outcome", "skipped").set("reason", reason);
            } else {
                span.set("outcome", "success");
            }
            span.finish();
        }
        Err((failure, err_msg)) => {
            match failure {
                QueueFailure::Retry => span.set("outcome", "retry").set("reason", "exception"),
                QueueFailure::Permanent => span.set("outcome", "failed").set("reason", "invalid_message"),
            };
            span.finish_with(None, Some(Failure::new("worker.functions", err_msg.clone())));
            return Err(*failure);
        }
    }
    Ok(())
}

/// Whether `policy` skips the run of `function_id`, its reason recorded on `span` under `key`.
///
/// An event's subscribers share one span, so each records under a key of its own.
async fn skipped(
    policy: &impl RunPolicy,
    span: &Span,
    key: &str,
    project: &ProjectContext,
    function_id: &str,
) -> Result<bool, (QueueFailure, String)> {
    let reason = policy.before_run(project, function_id).await.map_err(|e| (QueueFailure::Retry, e))?;
    if let Some(reason) = &reason {
        span.set(key, reason.as_str());
    }
    Ok(reason.is_some())
}

/// Whether `policy` refuses a run created through the API, now or as a delayed execution.
///
/// The API checked the run when it was created, and a run that is not started here stays `waiting`:
/// the run goes ahead when the policy cannot be read.
async fn refused(
    policy: &impl RunPolicy,
    span: &Span,
    trigger: &str,
    project: &ProjectContext,
    function_id: &str,
) -> bool {
    let answer = match trigger {
        "http" => policy.before_api_run(project, function_id).await,
        _ => policy.before_run(project, function_id).await,
    };
    match answer {
        Ok(None) => false,
        Ok(Some(reason)) => {
            span.set("execution.skipped", reason);
            true
        }
        Err(error) => {
            span.set("execution.policy.error", error);
            false
        }
    }
}

async fn process_message(
    state: &AppState,
    policy: &impl RunPolicy,
    delivery: &Delivery,
    span: &Span,
) -> Result<(), (QueueFailure, String)> {
    let msg = FunctionMessage::from_json(&delivery.envelope.payload)
        .map_err(|err| (QueueFailure::Permanent, err.to_owned()))?;

    span.set("project.id", msg.project.id.as_str());
    span.set("payload.type", msg.msg_type.as_str());
    span.set("type", msg.msg_type.as_str());

    if msg.project.is_empty() {
        span.set("execution.skipped", "project_not_found");
        return Ok(());
    }
    if msg.project.is_console() {
        span.set("execution.skipped", "console");
        return Ok(());
    }

    // Fast path for enriched async `http` executions: `Executions/Create.php` already validated
    // project existence, recorded access, and attached `$function` + `$deployment` + `$user`, so
    // only the policy may read: the project can be blocked while the run waits.
    if msg.msg_type == "http" && msg.function.is_some() && msg.deployment.is_some() {
        let project = msg.project.clone();
        let function = msg.function.clone().unwrap();
        let deployment = msg.deployment.clone();
        let mut user = msg.user.clone();
        if user.is_empty() && !msg.user_id.is_empty() {
            user = state
                .db
                .get_user(&project, &msg.user_id)
                .await
                .map_err(|e| (QueueFailure::Retry, e))?
                .unwrap_or_default();
        }
        if refused(policy, span, "http", &project, &function.id).await {
            refuse(state, span, &project, &function, "http", &msg, &user).await;
            return Ok(());
        }
        let jwt = resolve_user_jwt(state, &project, &user, &function, &msg.jwt);
        let platform = resolve_platform(state, &msg.platform);
        span.set("function.id", function.id.as_str());
        return execute(
            state,
            span,
            &project,
            &function,
            deployment,
            "http",
            &msg.path,
            &msg.method,
            &msg.headers,
            &platform,
            Some(&msg.body),
            &user,
            jwt.as_deref(),
            None,
            None,
            non_empty_opt(&msg.execution_id()),
            non_empty_opt(&msg.execution_created_at()),
        )
        .await;
    }

    // For `schedule`, `event`, or unenriched legacy `http` messages: load live project from Platform DB.
    let project_row = state.db.get_project(&msg.project.id).await.map_err(|e| (QueueFailure::Retry, e))?;

    let Some(project_row) = project_row else {
        span.set("execution.skipped", "project_not_found");
        return Ok(());
    };
    if !msg.project.sequence.is_empty() && project_row.context.sequence != msg.project.sequence {
        span.set("execution.skipped", "project_not_found");
        return Ok(());
    }
    let project = project_row.context;

    // Best-effort project/team access timestamp update (24h throttled via Redis lock).
    if msg.msg_type != "http" {
        update_project_access(state, &project, &project_row.accessed_at).await;
    }

    // One-shot scheduled execution claiming (`type == "schedule"` && `execution.scheduleId != ""`).
    let schedule_id = msg.schedule_id();
    if msg.msg_type == "schedule" && !schedule_id.is_empty() {
        enqueue_scheduled_execution(
            &state.db,
            async |payload| state.publishers.publish_function(payload).await,
            resolve_platform(state, &Map::new()),
            &project,
            &msg.execution_id(),
            &schedule_id,
            &msg.function_id,
        )
        .await
        .map_err(|e| (QueueFailure::Retry, e))?;
        return Ok(());
    }

    let mut user = msg.user.clone();
    if user.is_empty() && !msg.user_id.is_empty() {
        user =
            state.db.get_user(&project, &msg.user_id).await.map_err(|e| (QueueFailure::Retry, e))?.unwrap_or_default();
    }

    let platform = resolve_platform(state, &msg.platform);

    // Event fan-out mode (`!events.isEmpty()`).
    if !msg.events.is_empty() {
        let redelivery = Redelivery::new(&state.cache, &msg.event_id, &delivery.envelope.pid, delivery.attempts, true);
        let mut handled: Vec<String> = Vec::new();
        let mut first_failure: Option<(QueueFailure, String)> = None;
        let mut offset = 0usize;

        loop {
            let page = match state.db.find_functions_by_events(&project, &msg.events, EVENT_PAGE_LIMIT, offset).await {
                Ok(rows) => rows,
                Err(err) => {
                    first_failure.get_or_insert((QueueFailure::Retry, err));
                    break;
                }
            };
            let count = page.len();
            offset += EVENT_PAGE_LIMIT;

            for (fn_id, fn_events) in page {
                if !msg.events.iter().any(|e| fn_events.contains(e)) {
                    continue;
                }
                if redelivery.was_handled(&fn_id, span).await {
                    span.set("event.subscriber.skipped_handled", fn_id.as_str());
                    continue;
                }
                let key = format!("event.subscriber.skipped.{fn_id}");
                match skipped(policy, span, &key, &project, &fn_id).await {
                    Ok(false) => {}
                    Ok(true) => continue,
                    Err(err) => {
                        first_failure.get_or_insert(err);
                        continue;
                    }
                }
                let full_fn = match state.db.get_function(&project, &fn_id).await {
                    Ok(Some(f)) => f,
                    Ok(None) => continue,
                    Err(err) => {
                        first_failure.get_or_insert((QueueFailure::Retry, err));
                        continue;
                    }
                };
                let mut ev_headers = Map::new();
                ev_headers.insert("user-agent".into(), Value::String(format!("Appwrite/{APP_VERSION_STABLE}")));
                ev_headers.insert("content-type".into(), Value::String("application/json".to_owned()));
                let event_data = if !msg.body.is_empty() {
                    Some(msg.body.clone())
                } else {
                    serde_json::to_string(&msg.payload).ok()
                };
                match execute(
                    state,
                    span,
                    &project,
                    &full_fn,
                    None,
                    "event",
                    "/",
                    "POST",
                    &ev_headers,
                    &platform,
                    None,
                    &user,
                    None,
                    msg.events.first().map(String::as_str),
                    event_data.as_deref(),
                    None,
                    None,
                )
                .await
                {
                    Ok(()) => handled.push(fn_id),
                    Err(err) => {
                        first_failure.get_or_insert(err);
                    }
                }
            }
            if count < EVENT_PAGE_LIMIT {
                break;
            }
        }

        let Some(failure) = first_failure else {
            return Ok(());
        };
        if !redelivery.record(&handled, span).await {
            span.set("event.subscriber.failure", failure.1.as_str());
            return Ok(());
        }
        return Err(failure);
    }

    // Direct `http` (legacy/unenriched) or `schedule` execution.
    let target_fn_id =
        msg.function.as_ref().map(|f| f.id.as_str()).filter(|s| !s.is_empty()).unwrap_or(&msg.function_id);

    match msg.msg_type.as_str() {
        "http" => {
            let function = match msg.function.clone() {
                Some(f) => f,
                None => {
                    match state.db.get_function(&project, target_fn_id).await.map_err(|e| (QueueFailure::Retry, e))? {
                        Some(f) => f,
                        None => {
                            span.set("execution.skipped", "function_not_found");
                            return Ok(());
                        }
                    }
                }
            };
            if refused(policy, span, "http", &project, &function.id).await {
                refuse(state, span, &project, &function, "http", &msg, &user).await;
                return Ok(());
            }
            let jwt = resolve_user_jwt(state, &project, &user, &function, &msg.jwt);
            span.set("function.id", function.id.as_str());
            execute(
                state,
                span,
                &project,
                &function,
                msg.deployment.clone(),
                "http",
                &msg.path,
                &msg.method,
                &msg.headers,
                &platform,
                Some(&msg.body),
                &user,
                jwt.as_deref(),
                None,
                None,
                non_empty_opt(&msg.execution_id()),
                non_empty_opt(&msg.execution_created_at()),
            )
            .await
        }
        "schedule" => {
            span.set("function.id", target_fn_id);
            // A cron run has no execution yet; a delayed one was created through the API and does.
            let delayed = !msg.execution_id().is_empty();
            if !delayed && skipped(policy, span, "execution.skipped", &project, target_fn_id).await? {
                return Ok(());
            }
            let refused = delayed && refused(policy, span, "schedule", &project, target_fn_id).await;
            // Scheduler snapshots omit variables; always read fresh function + vars from Project DB.
            let Some(function) =
                state.db.get_function(&project, target_fn_id).await.map_err(|e| (QueueFailure::Retry, e))?
            else {
                span.set("execution.skipped", "function_not_found");
                return Ok(());
            };
            if refused {
                refuse(state, span, &project, &function, "schedule", &msg, &user).await;
                return Ok(());
            }
            let jwt = resolve_user_jwt(state, &project, &user, &function, &msg.jwt);
            span.set("function.id", function.id.as_str());
            execute(
                state,
                span,
                &project,
                &function,
                None,
                "schedule",
                &msg.path,
                &msg.method,
                &msg.headers,
                &platform,
                Some(&msg.body),
                &user,
                jwt.as_deref(),
                None,
                None,
                non_empty_opt(&msg.execution_id()),
                None,
            )
            .await
        }
        _ => Ok(()),
    }
}

/// Claims a one-shot execution schedule (`active = false`), enqueues a
/// runnable `type: "schedule"` message, and deletes the schedule row.
async fn enqueue_scheduled_execution(
    db: &impl ScheduleStore,
    publish: impl AsyncFnOnce(&Value) -> Result<String, String>,
    platform: Map<String, Value>,
    project: &ProjectContext,
    execution_id: &str,
    schedule_id: &str,
    fallback_function_id: &str,
) -> Result<(), String> {
    let now = datetime::now();
    let Some(claimed) = db.claim_schedule(schedule_id, &now).await? else {
        return Ok(());
    };
    let function_id = claimed
        .data
        .get("functionId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_function_id);

    if function_id.is_empty() {
        let _ = db.delete_schedule(schedule_id).await;
        return Ok(());
    }

    let follow_up = json!({
        "project": project.to_json(),
        "user": Value::Null,
        "userId": claimed.data.get("userId").and_then(Value::as_str).unwrap_or(""),
        "function": Value::Null,
        "functionId": function_id,
        "deployment": Value::Null,
        "execution": { "$id": execution_id },
        "type": "schedule",
        "jwt": "",
        "payload": [],
        "events": [],
        "body": claimed.data.get("body").and_then(Value::as_str).unwrap_or(""),
        "path": claimed.data.get("path").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("/"),
        "headers": claimed.data.get("headers").cloned().unwrap_or_else(|| json!([])),
        "method": claimed.data.get("method").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("POST"),
        "platform": platform,
        "eventId": "",
    });

    if let Err(err) = publish(&follow_up).await {
        // Publish failed: release the claim so a later retry can publish it.
        if let Err(release) = db.release_schedule(schedule_id, &datetime::now()).await {
            return Err(format!(
                "Failed to publish execution {execution_id}: {err}. Recovery failed for schedule {schedule_id}: {release}"
            ));
        }
        return Err(err);
    }

    // Once published, keep the schedule inactive even if cleanup fails so it cannot double-fire.
    if !db.delete_schedule(schedule_id).await? {
        return Err("Failed to remove claimed execution schedule".to_owned());
    }
    Ok(())
}

/// Best-effort 24h-throttled `projects.accessedAt` (and optional `teams.accessedAt`) update.
async fn update_project_access(state: &AppState, project: &ProjectContext, accessed_at: &str) {
    let now_unix = unix_now();
    let cutoff_unix = now_unix - PROJECT_ACCESS_TTL_SECS;
    if let Some(prev) = parse_timestamp_unix(accessed_at)
        && prev >= cutoff_unix
    {
        return;
    }
    let lock_key = format!("lock:platform:projects:{}:accessedAt", project.id);
    let lock = Distributed::new(state.locks_redis.clone(), lock_key, PROJECT_ACCESS_TTL_SECS);
    if !lock.try_acquire().await.unwrap_or(false) {
        return;
    }
    let now_sql = datetime::now();
    if state.db.update_project_accessed_at(&project.id, &now_sql).await.is_ok() && state.config.update_team_access() {
        let cutoff_sql = format_unix_sql(cutoff_unix);
        let _ = state.db.update_team_accessed_at_if_stale(&project.team_id, &cutoff_sql, &now_sql).await;
    }
    let _ = lock.release().await;
}

/// The failed execution of a run that never reached the executor.
///
/// A run created through the API already has an execution, so it keeps that ID and creation time.
#[expect(clippy::too_many_arguments)]
fn failed_execution(
    message: &str,
    function: &FunctionRecord,
    trigger: &str,
    path: &str,
    method: &str,
    user: &UserContext,
    jwt: Option<&str>,
    event: Option<&str>,
    execution_id: Option<&str>,
    created_at: Option<&str>,
) -> Map<String, Value> {
    let execution_id = execution_id.map(str::to_owned).unwrap_or_else(|| id::unique().unwrap_or_default());
    let mut headers = Map::new();
    headers.insert("x-appwrite-execution-id".into(), Value::String(execution_id.clone()));
    headers.insert("x-appwrite-trigger".into(), Value::String(trigger.to_owned()));
    headers.insert("x-appwrite-event".into(), Value::String(event.unwrap_or("").to_owned()));
    headers.insert("x-appwrite-user-id".into(), Value::String(user.id.clone()));
    headers.insert("x-appwrite-user-jwt".into(), Value::String(jwt.unwrap_or("").to_owned()));
    let headers_filtered = filter_allowlisted_headers(&headers, ALLOWLIST_HEADERS_REQUEST);
    let permissions = if user.id.is_empty() { json!([]) } else { json!([format!("read(\"user:{}\")", user.id)]) };
    let now = datetime::now();

    let mut execution = Map::new();
    execution.insert("$id".into(), Value::String(execution_id));
    execution.insert("$createdAt".into(), Value::String(created_at.unwrap_or(&now).to_owned()));
    execution.insert("$updatedAt".into(), Value::String(now));
    execution.insert("$permissions".into(), permissions);
    execution.insert("resourceInternalId".into(), Value::String(function.sequence.clone()));
    execution.insert("resourceId".into(), Value::String(function.id.clone()));
    execution.insert("resourceType".into(), Value::String("functions".to_owned()));
    execution.insert("deploymentInternalId".into(), Value::String(String::new()));
    execution.insert("deploymentId".into(), Value::String(String::new()));
    execution.insert("trigger".into(), Value::String(trigger.to_owned()));
    execution.insert("status".into(), Value::String("failed".to_owned()));
    execution.insert("responseStatusCode".into(), Value::from(0));
    execution.insert("responseHeaders".into(), json!([]));
    execution.insert("requestPath".into(), Value::String(path.to_owned()));
    execution.insert("requestMethod".into(), Value::String(method.to_owned()));
    execution.insert("requestHeaders".into(), Value::Array(headers_filtered));
    execution.insert("errors".into(), Value::String(message.to_owned()));
    execution.insert("logs".into(), Value::String(String::new()));
    execution.insert("duration".into(), Value::from(0.0));

    execution
}

fn record_failed(span: &Span, function: &FunctionRecord, execution: &Map<String, Value>, trigger: &str) {
    span.set("function.id", function.id.as_str());
    span.set("execution.id", execution.get("$id").and_then(Value::as_str).unwrap_or_default());
    span.set("deployment.id", execution.get("deploymentId").and_then(Value::as_str).unwrap_or_default());
    span.set("execution.trigger", trigger);
    span.set("execution.status", "failed");
}

/// Dispatches a failed `ExecutionCompleted` snapshot when deployment validation fails before execution.
#[expect(clippy::too_many_arguments)]
async fn fail_before_execution(
    state: &AppState,
    span: &Span,
    message: &str,
    project: &ProjectContext,
    function: &FunctionRecord,
    trigger: &str,
    path: &str,
    method: &str,
    user: &UserContext,
    jwt: Option<&str>,
    event: Option<&str>,
    execution_id: Option<&str>,
    created_at: Option<&str>,
) {
    let execution =
        failed_execution(message, function, trigger, path, method, user, jwt, event, execution_id, created_at);
    record_failed(span, function, &execution, trigger);
    let spec = specification(&function.runtime_specification);
    dispatch_execution_completed(state, span, project, function, &execution, spec).await;
}

/// Fails the execution of a run the policy refused, so it does not stay `waiting`. It is not metered.
async fn refuse(
    state: &AppState,
    span: &Span,
    project: &ProjectContext,
    function: &FunctionRecord,
    trigger: &str,
    msg: &FunctionMessage,
    user: &UserContext,
) {
    let execution = refused_execution(function, trigger, msg, user);
    record_failed(span, function, &execution, trigger);
    log_execution(state, span, project, &execution).await;
}

fn refused_execution(
    function: &FunctionRecord,
    trigger: &str,
    msg: &FunctionMessage,
    user: &UserContext,
) -> Map<String, Value> {
    let mut execution = failed_execution(
        REFUSED,
        function,
        trigger,
        &msg.path,
        &msg.method,
        user,
        None,
        None,
        non_empty_opt(&msg.execution_id()),
        non_empty_opt(&msg.execution_created_at()),
    );
    if let Some(deployment) = &msg.deployment {
        execution.insert("deploymentInternalId".into(), Value::String(deployment.sequence.clone()));
        execution.insert("deploymentId".into(), Value::String(deployment.id.clone()));
    }
    execution
}

/// Build the worker inputs without opening a connection to any service.
#[expect(clippy::too_many_arguments)]
fn prepare_execution(
    key: &str,
    domain: &str,
    protocol: &str,
    runtime: &appwrite_runtimes::RuntimeInfo,
    deployment: &DeploymentPayload,
    project: &ProjectContext,
    function: &FunctionRecord,
    trigger: &str,
    path: &str,
    method: &str,
    raw_headers: &Map<String, Value>,
    platform: &Map<String, Value>,
    data: Option<&str>,
    user: &UserContext,
    jwt: Option<&str>,
    event: Option<&str>,
    event_data: Option<&str>,
    execution_id: &str,
    created_at: Option<&str>,
) -> Result<(Map<String, Value>, ExecutionRequest), (QueueFailure, String)> {
    let mut headers = strip_reserved_headers(raw_headers, &["x-appwrite-client-ip"]);
    let spec = specification(&function.runtime_specification);
    // Mint ephemeral API key JWT (`API_KEY_EPHEMERAL . "_" . jwt`).
    let jwt_expiry = function.timeout.saturating_add(60);
    let api_key_jwt = sign_hs256(
        key,
        json!({
            KEY_PURPOSE_CLAIM: KEY_PURPOSE,
            "projectId": project.id,
            "projectSequence": project.sequence,
            "scopes": function_scopes(&function.scopes),
            "functionId": function.id,
            "exp": unix_now().saturating_add(jwt_expiry as i64),
        }),
    )
    .map_err(|e| (QueueFailure::Retry, format!("sign ephemeral api key: {e}")))?;

    headers.insert("x-appwrite-execution-id".into(), Value::String(execution_id.to_owned()));
    headers.insert("x-appwrite-key".into(), Value::String(format!("{API_KEY_EPHEMERAL}_{api_key_jwt}")));
    headers.insert("x-appwrite-trigger".into(), Value::String(trigger.to_owned()));
    headers.insert("x-appwrite-event".into(), Value::String(event.unwrap_or("").to_owned()));
    headers.insert("x-appwrite-user-id".into(), Value::String(user.id.clone()));
    headers.insert("x-appwrite-user-jwt".into(), Value::String(jwt.unwrap_or("").to_owned()));
    headers.insert("x-appwrite-country-code".into(), Value::String(String::new()));
    headers.insert("x-appwrite-continent-code".into(), Value::String(String::new()));
    headers.insert("x-appwrite-continent-eu".into(), Value::String("false".to_owned()));

    let request_headers_filtered = filter_allowlisted_headers(&headers, ALLOWLIST_HEADERS_REQUEST);
    let now = datetime::now();
    let permissions = if user.id.is_empty() { json!([]) } else { json!([format!("read(\"user:{}\")", user.id)]) };

    let mut execution = Map::new();
    execution.insert("$id".into(), Value::String(execution_id.to_owned()));
    execution.insert("$permissions".into(), permissions);
    execution.insert("$createdAt".into(), Value::String(created_at.unwrap_or(&now).to_owned()));
    execution.insert("$updatedAt".into(), Value::String(now));
    execution.insert("resourceInternalId".into(), Value::String(function.sequence.clone()));
    execution.insert("resourceId".into(), Value::String(function.id.clone()));
    execution.insert("resourceType".into(), Value::String("functions".to_owned()));
    execution.insert("deploymentInternalId".into(), Value::String(deployment.sequence.clone()));
    execution.insert("deploymentId".into(), Value::String(deployment.id.clone()));
    execution.insert("trigger".into(), Value::String(trigger.to_owned()));
    execution.insert("status".into(), Value::String("processing".to_owned()));
    execution.insert("responseStatusCode".into(), Value::from(0));
    execution.insert("responseHeaders".into(), json!([]));
    execution.insert("requestPath".into(), Value::String(path.to_owned()));
    execution.insert("requestMethod".into(), Value::String(method.to_owned()));
    execution.insert("requestHeaders".into(), Value::Array(request_headers_filtered));
    execution.insert("errors".into(), Value::String(String::new()));
    execution.insert("logs".into(), Value::String(String::new()));
    execution.insert("duration".into(), Value::from(0.0));

    let body = match event_data.filter(|s| !s.is_empty()) {
        Some(ed) => ed,
        None => data.unwrap_or(""),
    };

    // Assemble env vars in exact PHP precedence: V2 -> varsProject -> vars -> Appwrite system/VCS.
    let mut vars = Map::new();
    if function.version == "v2" {
        vars.insert("APPWRITE_FUNCTION_TRIGGER".into(), Value::String(trigger.to_owned()));
        vars.insert("APPWRITE_FUNCTION_DATA".into(), Value::String(body.to_owned()));
        vars.insert("APPWRITE_FUNCTION_EVENT_DATA".into(), Value::String(body.to_owned()));
        vars.insert("APPWRITE_FUNCTION_EVENT".into(), Value::String(event.unwrap_or("").to_owned()));
        vars.insert("APPWRITE_FUNCTION_USER_ID".into(), Value::String(user.id.clone()));
        vars.insert("APPWRITE_FUNCTION_JWT".into(), Value::String(jwt.unwrap_or("").to_owned()));
    }
    for (k, v) in &function.vars_project {
        vars.insert(k.clone(), Value::String(v.clone()));
    }
    for (k, v) in &function.vars {
        vars.insert(k.clone(), Value::String(v.clone()));
    }
    let api_hostname = platform.get("apiHostname").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(domain);
    let endpoint = format!("{}://{api_hostname}/v1", protocol);

    vars.insert("APPWRITE_FUNCTION_API_ENDPOINT".into(), Value::String(endpoint));
    vars.insert("APPWRITE_FUNCTION_ID".into(), Value::String(function.id.clone()));
    vars.insert("APPWRITE_FUNCTION_NAME".into(), Value::String(function.name.clone()));
    vars.insert("APPWRITE_FUNCTION_DEPLOYMENT".into(), Value::String(deployment.id.clone()));
    vars.insert("APPWRITE_FUNCTION_PROJECT_ID".into(), Value::String(project.id.clone()));
    vars.insert("APPWRITE_FUNCTION_RUNTIME_NAME".into(), Value::String(runtime.name.to_owned()));
    vars.insert("APPWRITE_FUNCTION_RUNTIME_VERSION".into(), Value::String(runtime.version.to_owned()));
    vars.insert("APPWRITE_FUNCTION_CPUS".into(), Value::from(spec.cpus));
    vars.insert("APPWRITE_FUNCTION_MEMORY".into(), Value::from(spec.memory));
    vars.insert("APPWRITE_VERSION".into(), Value::String(APP_VERSION_STABLE.to_owned()));
    vars.insert("APPWRITE_REGION".into(), Value::String(project.region.clone()));
    vars.insert("APPWRITE_DEPLOYMENT_TYPE".into(), Value::String(deployment.deploy_type.clone()));
    vars.insert("APPWRITE_VCS_REPOSITORY_ID".into(), Value::String(deployment.provider_repository_id.clone()));
    vars.insert("APPWRITE_VCS_REPOSITORY_NAME".into(), Value::String(deployment.provider_repository_name.clone()));
    vars.insert("APPWRITE_VCS_REPOSITORY_OWNER".into(), Value::String(deployment.provider_repository_owner.clone()));
    vars.insert("APPWRITE_VCS_REPOSITORY_URL".into(), Value::String(deployment.provider_repository_url.clone()));
    vars.insert("APPWRITE_VCS_REPOSITORY_BRANCH".into(), Value::String(deployment.provider_branch.clone()));
    vars.insert("APPWRITE_VCS_REPOSITORY_BRANCH_URL".into(), Value::String(deployment.provider_branch_url.clone()));
    vars.insert("APPWRITE_VCS_COMMIT_HASH".into(), Value::String(deployment.provider_commit_hash.clone()));
    vars.insert("APPWRITE_VCS_COMMIT_MESSAGE".into(), Value::String(deployment.provider_commit_message.clone()));
    vars.insert("APPWRITE_VCS_COMMIT_URL".into(), Value::String(deployment.provider_commit_url.clone()));
    vars.insert("APPWRITE_VCS_COMMIT_AUTHOR_NAME".into(), Value::String(deployment.provider_commit_author.clone()));
    vars.insert("APPWRITE_VCS_COMMIT_AUTHOR_URL".into(), Value::String(deployment.provider_commit_author_url.clone()));
    vars.insert("APPWRITE_VCS_ROOT_DIRECTORY".into(), Value::String(deployment.provider_root_directory.clone()));

    let cmd = start_command(&deployment.start_command, runtime.start_command);
    let runtime_entrypoint =
        if function.version == "v2" { String::new() } else { format!("nohup helpers/start.sh \"{cmd}\"") };

    let request = ExecutionRequest {
        project_id: project.id.clone(),
        deployment_id: deployment.id.clone(),
        body: (!body.is_empty()).then(|| body.to_owned()),
        variables: vars,
        timeout: function.timeout,
        image: runtime.image.clone(),
        source: deployment.build_path.clone(),
        entrypoint: deployment.entrypoint.clone(),
        version: function.version.clone(),
        path: path.to_owned(),
        method: method.to_owned(),
        headers,
        cpus: spec.cpus,
        memory: spec.memory,
        logging: function.logging,
        runtime_entrypoint,
    };
    Ok((execution, request))
}

/// Executes a function via the OpenRuntimes Executor and dispatches all post-execution events.
///
/// Only returns `Err` **before** the Executor is called. Once the Executor call begins, any error
/// is recorded onto the execution document and acknowledged so user code is never run twice.
#[expect(clippy::too_many_arguments)]
async fn execute(
    state: &AppState,
    span: &Span,
    project: &ProjectContext,
    function: &FunctionRecord,
    embedded_deployment: Option<DeploymentPayload>,
    trigger: &str,
    path: &str,
    method: &str,
    raw_headers: &Map<String, Value>,
    platform: &Map<String, Value>,
    data: Option<&str>,
    user: &UserContext,
    jwt: Option<&str>,
    event: Option<&str>,
    event_data: Option<&str>,
    execution_id: Option<&str>,
    created_at: Option<&str>,
) -> Result<(), (QueueFailure, String)> {
    let spec = specification(&function.runtime_specification);

    span.set("function.id", function.id.as_str());
    span.set("deployment.id", function.deployment_id.as_str());
    span.set("execution.trigger", trigger);

    // Resolve deployment: prefer embedded payload (zero DB reads on `http`), else query Project DB.
    let deployment = match embedded_deployment {
        Some(dep) => Some(dep),
        None => {
            state.db.get_deployment(project, &function.deployment_id).await.map_err(|e| (QueueFailure::Retry, e))?
        }
    };

    let Some(deployment) = deployment else {
        let msg = "The execution could not be completed because a corresponding deployment was not found. A function deployment needs to be created before it can be executed. Please create a deployment for your function and try again.";
        fail_before_execution(
            state,
            span,
            msg,
            project,
            function,
            trigger,
            path,
            method,
            user,
            jwt,
            event,
            execution_id,
            created_at,
        )
        .await;
        return Ok(());
    };
    if deployment.resource_id != function.id {
        let msg = "The execution could not be completed because a corresponding deployment was not found. A function deployment needs to be created before it can be executed. Please create a deployment for your function and try again.";
        fail_before_execution(
            state,
            span,
            msg,
            project,
            function,
            trigger,
            path,
            method,
            user,
            jwt,
            event,
            execution_id,
            created_at,
        )
        .await;
        return Ok(());
    }
    if deployment.status != "ready" {
        let msg = "The execution could not be completed because the build is not ready. Please wait for the build to complete and try again.";
        fail_before_execution(
            state,
            span,
            msg,
            project,
            function,
            trigger,
            path,
            method,
            user,
            jwt,
            event,
            execution_id,
            created_at,
        )
        .await;
        return Ok(());
    }

    let Some(runtime) = state.runtimes.get(&function.version, &function.runtime) else {
        return Err((QueueFailure::Retry, format!("Runtime \"{}\" is not supported", function.runtime)));
    };

    let execution_id = execution_id.map(str::to_owned).unwrap_or_else(|| id::unique().unwrap_or_default());
    span.set("execution.id", execution_id.as_str());
    let (mut execution, request) = prepare_execution(
        &state.keys.signing,
        &state.config.domain,
        state.config.protocol(),
        runtime,
        &deployment,
        project,
        function,
        trigger,
        path,
        method,
        raw_headers,
        platform,
        data,
        user,
        jwt,
        event,
        event_data,
        &execution_id,
        created_at,
    )?;

    // --- Point of no return: Executor call begins ---
    let duration_start = microtime_now();
    let mut exec_error: Option<(String, i64)> = None;

    match state.executor.create_execution(request).await {
        Ok(mut resp) => {
            let status = if resp.status_code >= 500 { "failed" } else { "completed" };
            resp.headers.insert("x-appwrite-execution-id".into(), Value::String(execution_id.clone()));
            let resp_headers_filtered = filter_allowlisted_headers(&resp.headers, ALLOWLIST_HEADERS_RESPONSE);
            let logs = truncate_output("Logs", &resp.logs);
            let errors = truncate_output("Errors", &resp.errors);
            let elapsed = (microtime_now() - duration_start).max(0.0);

            execution.insert("status".into(), Value::String(status.to_owned()));
            execution.insert("responseStatusCode".into(), Value::from(resp.status_code));
            execution.insert("responseHeaders".into(), Value::Array(resp_headers_filtered));
            execution.insert("logs".into(), Value::String(logs));
            execution.insert("errors".into(), Value::String(errors));
            execution.insert("duration".into(), Value::from(elapsed));
        }
        Err(err) => {
            let (err_msg, err_code) = err.execution_error();
            let elapsed = (microtime_now() - duration_start).max(0.0);
            execution.insert("duration".into(), Value::from(elapsed));
            execution.insert("status".into(), Value::String("failed".to_owned()));
            execution.insert("responseStatusCode".into(), Value::from(500));
            execution.insert("errors".into(), Value::String(format!("{err_msg}\nError Code: {err_code}")));
            exec_error = Some((err_msg, err_code));
        }
    }

    execution.insert("$updatedAt".into(), Value::String(datetime::now()));
    if let Some(status) = execution.get("status").and_then(Value::as_str) {
        span.set("execution.status", status);
    }

    // Persist execution snapshot (`v1-executions`) and record usage (`v1-stats-usage`).
    dispatch_execution_completed(state, span, project, function, &execution, spec).await;

    // Best-effort notifications (webhooks, realtime, cascading functions). Never return Err.
    let all_events = generate_execution_update_events(&function.id, &execution_id);
    let public_payload = execution_public_payload(&execution, true);

    let webhook_event_id = id::unique().unwrap_or_default();
    let webhook_msg = build_webhook_message(project, user, &all_events, &public_payload, &webhook_event_id);
    if let Err(err) = state.publishers.publish_webhook(&webhook_msg).await {
        span.set("execution.notify.error", format!("webhook: {err}"));
    }

    let now_tz = datetime::format_tz(Some(&datetime::now())).unwrap_or_default();
    let realtime_msgs = build_realtime_messages(project, &function.id, &execution_id, &all_events, &execution, &now_tz);
    if !realtime_msgs.is_empty()
        && let Err(err) = state.publishers.publish_realtime(&realtime_msgs).await
    {
        span.set("execution.notify.error", format!("realtime: {err}"));
    }

    let fn_event_id = id::unique().unwrap_or_default();
    let fn_event_msg =
        build_function_event_message(project, user, &all_events, &public_payload, platform, &fn_event_id);
    if let Err(err) = state.publishers.publish_function(&fn_event_msg).await {
        span.set("execution.notify.error", format!("functions: {err}"));
    }

    if let Some((err_msg, err_code)) = exec_error {
        span.set("execution.error", format!("Function execution failed: {err_msg}"));
        span.set("execution.error.code", err_code);
    }

    Ok(())
}

async fn dispatch_execution_completed(
    state: &AppState,
    span: &Span,
    project: &ProjectContext,
    function: &FunctionRecord,
    execution: &Map<String, Value>,
    spec: crate::runtimes::Specification,
) {
    log_execution(state, span, project, execution).await;

    let usage_msg = build_usage_message(project, execution, function, spec);
    if let Err(err) = state.publishers.publish_usage(&usage_msg).await {
        span.set("execution.usage.error", err);
    }
}

async fn log_execution(state: &AppState, span: &Span, project: &ProjectContext, execution: &Map<String, Value>) {
    if should_drop_execution_log(project.sequence_i64(), &state.sample_rates) {
        span.set("execution.sampled", true);
    } else {
        let exec_msg = build_execution_message(project, execution);
        if let Err(err) = state.publishers.publish_execution(&exec_msg).await {
            span.set("execution.log.error", err);
        }
    }
}

fn resolve_user_jwt(
    state: &AppState,
    project: &ProjectContext,
    user: &UserContext,
    function: &FunctionRecord,
    existing_jwt: &str,
) -> Option<String> {
    if !existing_jwt.is_empty() {
        return Some(existing_jwt.to_owned());
    }
    if user.id.is_empty() {
        return None;
    }
    let exp = unix_now().saturating_add(function.timeout.saturating_add(60) as i64);
    sign_hs256(
        &state.keys.signing,
        json!({
            "projectId": project.id,
            "userId": user.id,
            "exp": exp,
        }),
    )
    .ok()
}

fn sign_hs256(secret: &str, claims: Value) -> Result<String, String> {
    let signer = Hs256::new(secret.as_bytes()).map_err(|e| e.to_string())?;
    signer.sign(&claims).map_err(|e| e.to_string())
}

fn resolve_platform(state: &AppState, msg_platform: &Map<String, Value>) -> Map<String, Value> {
    if !msg_platform.is_empty() {
        return msg_platform.clone();
    }
    let mut map = Map::new();
    map.insert("apiHostname".into(), Value::String(state.config.domain.clone()));
    map
}

fn non_empty_opt(s: &str) -> Option<&str> {
    if s.is_empty() { None } else { Some(s) }
}

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn parse_timestamp_unix(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = php_std::datetime::DateTime::new(trimmed.as_bytes(), None, &php_std::datetime::TzInfo::utc()).ok()?;
    (1..=9999).contains(&parsed.fields().0).then(|| parsed.timestamp())
}

fn format_unix_sql(unix: i64) -> String {
    OffsetDateTime::from_unix_timestamp(unix).ok().and_then(|dt| dt.format(&Rfc3339).ok()).unwrap_or_else(datetime::now)
}

fn meters(config: &Config) -> Result<Option<SdkMeterProvider>, Failure> {
    let Some(endpoint) = config.metrics.clone() else {
        return Ok(None);
    };
    let exporter = OtlpExporter::new(&endpoint).map_err(|error| Failure::from_error(&error))?;
    let mut resource = Resource::builder_empty()
        .with_service_name("functions")
        .with_attribute(KeyValue::new("service.namespace", config.edition.clone()));
    if let Some(host) = config.hostname.clone() {
        resource = resource.with_attribute(KeyValue::new("service.instance.id", host));
    }
    let meters = SdkMeterProvider::builder()
        .with_resource(resource.build())
        .with_reader(PeriodicReader::builder(exporter).with_interval(Duration::from_secs(60)).build())
        .build();
    opentelemetry::global::set_meter_provider(meters.clone());
    Ok(Some(meters))
}

fn span(config: &Config, action: &str) -> Span {
    let span = Span::new(action);
    span.set("queue.name", config.queue.functions_name.as_str());
    if let Some(region) = &config.region {
        span.set("region", region.as_str());
    }
    span
}

fn sample(span: &Span) -> bool {
    if span.error().is_some() || !span.action().starts_with("worker.") {
        return true;
    }
    span.get("level").as_str() != Some("info") || span.get("message.attempt").to_number() > 1.0
}

fn exporters(config: &Config) -> Vec<Arc<dyn Exporter>> {
    let mut exporters: Vec<Arc<dyn Exporter>> = vec![Arc::new(Stdout::new().sampler(sample))];
    if let Some(sentry) = sentry(config) {
        exporters.push(Arc::new(sentry));
    }
    exporters
}

fn sentry(config: &Config) -> Option<Sentry> {
    let raw = config.logging.as_ref()?.expose();
    match parse_sentry_dsn(raw).and_then(|dsn| Sentry::new(&dsn).map_err(|error| error.to_string())) {
        Ok(mut sentry) => {
            let environment = if config.environment == "production" { "production" } else { "staging" };
            sentry = sentry.environment(environment).release(config.version.clone()).classifier(|key| match key {
                "region" | "project.id" | "project.region" => SentryField::Tag,
                _ => SentryField::Context,
            });
            if let Some(server) = config.service_identifier.as_ref().or(config.hostname.as_ref()) {
                sentry = sentry.server_name(server.clone());
            }
            Some(sentry)
        }
        Err(error) => {
            let s = span(config, "process.sentry");
            s.set("level", Level::Warn.as_str());
            s.finish_with(None, Some(Failure::new("process.sentry", error)));
            None
        }
    }
}

fn parse_sentry_dsn(raw: &str) -> Result<String, String> {
    let dsn = Dsn::parse(raw).map_err(|e| format!("invalid _APP_LOGGING_CONFIG: {e}"))?;
    if dsn.scheme() != "sentry" {
        return Err(format!("unsupported logging provider '{}'", dsn.scheme()));
    }
    let project_id = dsn.user().ok_or("missing Sentry project id")?;
    let key = dsn.password().ok_or("missing Sentry key")?;
    let host = dsn.host();
    if host.is_empty() {
        return Err("missing Sentry host".to_owned());
    }
    Ok(format!("https://{}@{host}/{}", String::from_utf8_lossy(key), String::from_utf8_lossy(project_id)))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::db::ClaimedSchedule;

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    enum Schedule {
        #[default]
        Active,
        Claimed,
        Deleted,
    }

    #[derive(Default)]
    struct Schedules {
        state: Cell<Schedule>,
        fail_release: bool,
    }

    impl ScheduleStore for Schedules {
        async fn claim_schedule(&self, id: &str, _: &str) -> Result<Option<ClaimedSchedule>, String> {
            assert_eq!(id, "sched-1");
            if self.state.get() != Schedule::Active {
                return Ok(None);
            }
            self.state.set(Schedule::Claimed);
            let mut data = Map::new();
            data.insert("functionId".into(), json!("function"));
            Ok(Some(ClaimedSchedule { data }))
        }

        async fn release_schedule(&self, id: &str, _: &str) -> Result<(), String> {
            assert_eq!(id, "sched-1");
            if self.fail_release {
                return Err("database unavailable".into());
            }
            self.state.set(Schedule::Active);
            Ok(())
        }

        async fn delete_schedule(&self, id: &str) -> Result<bool, String> {
            assert_eq!(id, "sched-1");
            Ok(self.state.replace(Schedule::Deleted) != Schedule::Deleted)
        }
    }

    struct Policy;

    impl RunPolicy for Policy {
        async fn before_run(&self, project: &ProjectContext, function_id: &str) -> Result<Option<String>, String> {
            assert_eq!(project.id, "p1");
            match function_id {
                "allowed" => Ok(None),
                "refused" => Ok(Some("reason".to_owned())),
                _ => Err("lookup failed".to_owned()),
            }
        }
    }

    #[tokio::test]
    async fn a_policy_skips_a_run_and_its_failure_is_retried() {
        let project = ProjectContext { id: "p1".into(), ..Default::default() };

        let span = Span::new(ACTION);
        let run = async |function_id: &str| skipped(&Policy, &span, function_id, &project, function_id).await;

        assert_eq!(run("refused").await, Ok(true));
        assert_eq!(run("allowed").await, Ok(false));
        assert_eq!(span.get("refused").as_str(), Some("reason"));
        assert_eq!(span.get("allowed").as_str(), None);
        assert_eq!(run("other").await, Err((QueueFailure::Retry, "lookup failed".to_owned())));

        assert_eq!(skipped(&DefaultRunPolicy, &span, "default", &project, "refused").await, Ok(false));
    }

    struct ApiPolicy;

    impl RunPolicy for ApiPolicy {
        async fn before_run(&self, _: &ProjectContext, _: &str) -> Result<Option<String>, String> {
            Ok(Some("before_run".to_owned()))
        }

        async fn before_api_run(&self, _: &ProjectContext, function_id: &str) -> Result<Option<String>, String> {
            Ok((function_id == "refused").then(|| "before_api_run".to_owned()))
        }
    }

    #[tokio::test]
    async fn an_api_run_is_asked_about_on_its_own() {
        let project = ProjectContext { id: "p1".into(), ..Default::default() };
        let span = Span::new(ACTION);

        assert!(!refused(&ApiPolicy, &span, "http", &project, "allowed").await);
        assert!(refused(&ApiPolicy, &span, "http", &project, "refused").await);
        assert_eq!(span.get("execution.skipped").as_str(), Some("before_api_run"));
        assert!(refused(&ApiPolicy, &span, "schedule", &project, "allowed").await);
        assert_eq!(span.get("execution.skipped").as_str(), Some("before_run"));

        // `Policy` has no rules of its own for API runs.
        assert!(!refused(&Policy, &span, "http", &project, "refused").await);
    }

    #[tokio::test]
    async fn a_run_with_an_execution_starts_when_the_policy_cannot_be_read() {
        struct Unreadable;

        impl RunPolicy for Unreadable {
            async fn before_run(&self, _: &ProjectContext, _: &str) -> Result<Option<String>, String> {
                Err("lookup failed".to_owned())
            }

            async fn before_api_run(&self, _: &ProjectContext, _: &str) -> Result<Option<String>, String> {
                Err("lookup failed".to_owned())
            }
        }

        let project = ProjectContext { id: "p1".into(), ..Default::default() };
        for trigger in ["http", "schedule"] {
            let span = Span::new(ACTION);
            assert!(!refused(&Unreadable, &span, trigger, &project, "function").await);
            assert_eq!(span.get("execution.policy.error").as_str(), Some("lookup failed"));
            assert_eq!(span.get("execution.skipped").as_str(), None);
        }
    }

    #[test]
    fn a_refused_run_keeps_its_deployment() {
        let function = FunctionRecord { id: "function".into(), ..Default::default() };
        let user = UserContext::default();
        let payload = json!({
            "type": "http",
            "project": { "$id": "p1", "$sequence": "1" },
            "deployment": { "$id": "deployment", "$sequence": "7", "status": "ready" },
            "execution": { "$id": "execution" },
        });
        let msg = FunctionMessage::from_json(&payload).unwrap();

        let execution = refused_execution(&function, "http", &msg, &user);
        assert_eq!(execution["$id"], "execution");
        assert_eq!(execution["deploymentId"], "deployment");
        assert_eq!(execution["deploymentInternalId"], "7");
        assert_eq!(execution["errors"], REFUSED);
    }

    #[test]
    fn a_failed_run_keeps_the_execution_it_was_created_with() {
        let function = FunctionRecord { id: "function".into(), ..Default::default() };
        let user = UserContext { id: "user".into(), ..Default::default() };
        let failed = |execution_id: Option<&str>, created_at: Option<&str>| {
            failed_execution(REFUSED, &function, "http", "/", "POST", &user, None, None, execution_id, created_at)
        };

        let created = failed(Some("execution"), Some("2026-12-30 09:00:00.000"));
        assert_eq!(created["$id"], "execution");
        assert_eq!(created["$createdAt"], "2026-12-30 09:00:00.000");
        assert_eq!(created["$permissions"], json!(["read(\"user:user\")"]));
        assert_eq!(created["status"], "failed");
        assert_eq!(created["errors"], REFUSED);
        assert!(
            created["requestHeaders"]
                .as_array()
                .unwrap()
                .iter()
                .all(|header| header["name"] != "x-appwrite-execution-id" || header["value"] == "execution")
        );

        let event = failed(None, None);
        assert_ne!(event["$id"], "");
        assert_eq!(event["$createdAt"], event["$updatedAt"]);
    }

    #[tokio::test]
    async fn failed_publish_releases_schedule_for_redelivery() {
        let db = Schedules::default();
        let project = ProjectContext::default();
        let mut accepted = Vec::new();
        let mut offline = true;
        let mut publish = async |message: &Value| {
            assert_eq!(db.state.get(), Schedule::Claimed);
            if std::mem::take(&mut offline) {
                return Err("queue unavailable".to_owned());
            }
            accepted.push(message["execution"]["$id"].clone());
            Ok("queued".to_owned())
        };

        let first = enqueue_scheduled_execution(&db, &mut publish, Map::new(), &project, "exec-1", "sched-1", "").await;
        assert_eq!(first.unwrap_err(), "queue unavailable");
        assert_eq!(db.state.get(), Schedule::Active);

        enqueue_scheduled_execution(&db, &mut publish, Map::new(), &project, "exec-1", "sched-1", "").await.unwrap();
        assert_eq!(db.state.get(), Schedule::Deleted);
        assert_eq!(accepted, ["exec-1"]);
    }

    #[tokio::test]
    async fn reports_both_publish_and_release_failures() {
        let db = Schedules { fail_release: true, ..Default::default() };
        let error = enqueue_scheduled_execution(
            &db,
            async |_| Err("queue unavailable".to_owned()),
            Map::new(),
            &ProjectContext::default(),
            "exec-1",
            "sched-1",
            "",
        )
        .await
        .unwrap_err();
        assert!(error.contains("exec-1: queue unavailable"), "{error}");
        assert!(error.contains("sched-1: database unavailable"), "{error}");
    }
}
