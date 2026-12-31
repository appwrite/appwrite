//! Shutdown hooks: events (realtime, functions, webhooks), deletes, audits,
//! usage and onboarding. They run after the response is produced, in a
//! background task, exactly like PHP runs them after `send()` (PHP: the
//! `Http::shutdown()` hooks of `app/controllers/general.php` and
//! `app/controllers/shared/api.php`).
//!
//! One module per `shutdown` entry of `crates/appwrite/hooks.json`, each
//! adding its step to [`Job`]. PHP's order: `abuse-reset`, `cache-write`,
//! then (`session-limit` alongside) the function events cache purge, the
//! deletes, the database listeners' `users.[userId].create` events, the
//! queued messages, `events`, `audits`, `usage` (with `usage-status`) and
//! `onboarding`.
//!
//! `onboarding` alone runs before the response is returned. PHP runs it
//! inline in the request's coroutine, right after `send()`, so its project
//! write and cache purge land as the request completes; at the end of the
//! background task they waited behind every other step and could land after
//! the next request began. It writes only the first time a stage completes,
//! and nothing else here orders against it. On a console route, where it
//! completes a stage of the project in the path, it is a background task of
//! its own: the answer does not wait for it.

mod abuse_reset;
mod audits;
pub(in crate::platform) mod cache_write;
mod events;
pub(in crate::platform) mod failures;
mod onboarding;
mod session_limit;
mod usage;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bytes::Bytes;
use http::StatusCode;
use serde_json::Value;
use utopia_database::Authorization;

use crate::auth::{KeyType, roles};
use crate::database::Project;
use crate::database::documents::User;
use crate::event::{self, FunctionMessage, Text, WebhookMessage};
use crate::geo::Geo;
use crate::platform::context::{AuditData, AuditEvent, Context, Mode};
use crate::platform::hooks::init::usage_context::RequestInfo;
use crate::platform::hooks::resources::database_listeners::UsageMetric;
use crate::platform::{Emission, Finished, Group, Route, State};
use crate::response_cache;

/// The shutdown work of a successful `api` request, prepared from its
/// context when the response is final, and scheduled with the response's
/// sent size once it is compressed ([`crate::platform::layers::ShutdownLayer`]).
#[derive(Clone)]
pub(in crate::platform) struct Job {
    state: Arc<State>,
    /// The request's `scope` ([`Context::scope`]), for the databases the job opens.
    scope: String,
    authorization: Arc<Authorization>,
    /// The request's `geo` ([`Context::geo`]): the state's when `None`.
    geo: Option<Arc<Geo>>,
    project: Arc<Project>,
    route: Arc<Route>,
    mode: Mode,
    key_kind: Option<KeyType>,
    actor: Value,
    /// Who the audit names (`$auditContext->user`), and the impersonator
    /// behind them (`impersonatorUser`).
    audit_actor: Value,
    impersonator: Value,
    /// The stored key behind the request, by id and type, or `None`.
    audit_key: Option<Value>,
    /// What the audit resource's `{request.*}` and `{user.$id}` read: the
    /// route's params, and the target user's id.
    audit_request: serde_json::Map<String, Value>,
    audit_user_id: String,
    /// The audit's resource the action set, `None` to render the route's.
    audit_resource: Option<String>,
    /// The details of that audit, and the request's other audit events.
    audit_data: AuditData,
    audit_events: Vec<AuditEvent>,
    /// The request's hostname (`$request->getHostname()`), which the audit
    /// names; the usage context's is the origin's.
    hostname: String,
    /// The user agent the audit names (`$request->getUserAgent('')`): an
    /// API key's `X-Forwarded-User-Agent`; the usage context's is the one sent.
    user_agent: String,
    has_user: bool,
    privileged: bool,
    params: Vec<(String, String)>,
    /// The project a console route names in its path.
    managed_project: Option<String>,
    /// The event an action set (`setEvent()`), over the route's.
    event: Option<String>,
    payload: Bytes,
    /// Payload keys left out of realtime messages.
    sensitive: Vec<String>,
    /// The database contexts of an event about a database's documents.
    database: Option<Box<event::DatabaseContext>>,
    /// The bucket context of an event about a bucket's files.
    bucket: Option<Box<event::BucketContext>>,
    /// The events a commit wrote, one per document.
    batch: Vec<Emission>,
    /// The transaction whose events are published before the answer.
    batch_transaction: Option<String>,
    /// Whether an event or message of this job could not be sent.
    unsent: Arc<AtomicBool>,
    created_users: Vec<(String, Bytes)>,
    /// An API key's disabled metrics: suffixes of the metric keys left out.
    disabled_metrics: Vec<String>,
    /// The user whose session the request created (the session limit).
    session_user: Option<String>,
    /// What the abuse limits are kept per (the failure limits' release).
    abuse_params: Vec<(String, String)>,
    /// A key or a privileged caller: exempt from the limits that do not
    /// count for everyone.
    abuse_trusted: bool,
    /// The abuse limits' multiplier: 100 on a project with increased limits.
    abuse_multiplier: i64,
    /// The response cache entry to write (`cache` routes).
    cache: Option<cache_write::Entry>,
    /// A function changed: its events cache is purged.
    functions_changed: bool,
    deletes: Vec<Value>,
    queued: Vec<(String, Value)>,
    metrics: Vec<UsageMetric>,
    /// Inputs for the route's `usage.resource` when the edition reads it
    /// ([`crate::platform::Hooks::usage_resource_path`]).
    usage_resource: Option<UsageResource>,
    request: RequestInfo,
    status: StatusCode,
    response_size: usize,
    /// What the edition keeps for its shutdown hook ([`crate::platform::Hooks::finishing`]).
    kept: Option<Arc<dyn std::any::Any + Send + Sync>>,
    /// When true, only flush side effects already committed before a partial-batch error
    /// (`deletes`, `queued`, and `batch`), skipping route-level events, audits, usage and hooks.
    committed_only: bool,
    /// The audit of a failed sign-in, recovery or MFA attempt ([`failures`]).
    failure: Option<failures::Failure>,
}

/// How long an answer waits for its batch to be published. The job goes on after it.
const BATCH_WAIT: Duration = Duration::from_secs(10);

/// The request's shutdown work, from its context and the response's status,
/// content type and (uncompressed) body; the sent size is set when it is
/// scheduled.
pub(in crate::platform) fn prepare(
    context: Context,
    status: StatusCode,
    content_type: String,
    body: Bytes,
    action: bool,
) -> Job {
    let info = RequestInfo::of(&context);
    let runs_hooks = status.as_u16() < 400 && !context.failed && !context.state.is_shadow();
    let kept = runs_hooks.then(|| context.state.hooks.finishing(&context)).flatten();
    let user_agent = context.user_agent("");
    // The event's user is the one the action names (`setUser()`), else the one the
    // request signed in as, whatever key it sends too.
    let actor = match (&context.events.actor, context.roles_user()) {
        (Some(actor), _) => actor.clone(),
        (None, Some(user)) => user.message_payload(),
        (None, None) => event::empty_user(),
    };
    let audit_actor = audits::actor(
        context.roles_user(),
        context.key.as_ref(),
        context.mode == Mode::Admin,
        &context.project.id,
        &context.hostname,
    );
    let impersonator = match (&context.target_user, &context.user) {
        (Some(_), Some(user)) => audits::impersonator(user, context.mode == Mode::Admin),
        _ => event::empty_user(),
    };
    let audit_request =
        context.route.audit().map(|audit| resource_params(&context, audit.resource)).unwrap_or_default();
    let audit_user_id = context.roles_user().map(|u| u.id.clone()).unwrap_or_default();
    // The `session` group's session limit: the user of the session created.
    let session_user = if context.route.has_group(Group::Session) && status.as_u16() < 400 {
        let named = || {
            let body = status.is_success().then(|| crate::answer::read(&body)).flatten()?;
            body.get("userId").and_then(Value::as_str).map(str::to_owned)
        };
        context.events.session_user.clone().or_else(named).filter(|id| !id.is_empty())
    } else {
        None
    };
    // The `cache` routes' entry: the request's key and the payload. Only an
    // action's response has a payload (PHP's `file()`); a hit the init hook
    // sent (`send()`) leaves it empty, so the shutdown writes nothing. Writing
    // it back would recreate an entry the deletes worker purged since the
    // hit read it, and serve the old bytes for good.
    let cache = if context.route.labels().cache && action {
        let negotiated = context.negotiated_params();
        let key = response_cache::identifier(
            context.request.uri(),
            &response_cache::keyed(context.request.params(), &negotiated),
            context.route.labels().cache_params,
            context.request.header_or_empty("x-appwrite-project"),
        );
        // The route's params: its path params over the request's.
        let mut params = context.request.params().clone();
        for (name, value) in &context.path_params {
            params.insert(name.clone(), value.clone());
        }
        let missed =
            context.response_headers.iter().any(|(name, value)| *name == "x-appwrite-cache" && value == "miss");
        cache_write::Entry::of(key, context.route.labels(), &params, status.as_u16(), &content_type, &body)
            .map(|entry| cache_write::Entry { missed, ..entry })
    } else {
        None
    };
    let usage_resource = UsageResource::capture(&context, &body);
    let payload = context.events.payload.clone().unwrap_or(body);
    let listened = std::mem::take(&mut *context.listened.lock().unwrap_or_else(|e| e.into_inner()));
    // `create-trigger-events`: each created user, as the listener renders it.
    let created_users = listened
        .users
        .iter()
        .map(|document| {
            let user = User::from(document);
            let payload =
                crate::response::current(&crate::response::UserModel { user: &user, render: context.render() });
            (user.id.clone(), Bytes::from(payload))
        })
        .collect();
    let managed_project = context
        .path_params
        .iter()
        .filter(|_| context.project.is_console())
        .find(|(name, _)| name == "projectId")
        .and_then(|(_, id)| id.as_str())
        .map(str::to_owned);
    let privileged = context.is_privileged();
    let abuse_trusted = context.is_key() || privileged;
    let abuse_multiplier =
        if context.state.config.abuse_increased_projects.contains(&context.project.id) { 100 } else { 1 };
    Job {
        state: context.state.clone(),
        scope: context.scope(),
        authorization: context.authorization.clone(),
        geo: context.geo.clone(),
        project: context.project.clone(),
        route: context.route.clone(),
        mode: context.mode,
        key_kind: context.key.as_ref().filter(|k| k.role == roles::KEYS).map(|k| k.kind),
        disabled_metrics: context.key.as_ref().map(|k| k.disabled_metrics.clone()).unwrap_or_default(),
        actor,
        audit_actor,
        impersonator,
        audit_key: audits::key(context.key.as_ref()),
        audit_request,
        audit_user_id,
        audit_resource: context.events.audit_resource,
        audit_data: context.events.audit_data,
        audit_events: context.events.audit_events,
        hostname: context.hostname.clone(),
        user_agent,
        has_user: context.user.is_some(),
        privileged,
        params: context.events.params,
        managed_project,
        event: context.events.event,
        payload,
        sensitive: context.events.sensitive,
        database: context.events.database,
        bucket: context.events.bucket,
        batch: context.events.batch,
        batch_transaction: context.events.batch_transaction,
        unsent: Arc::default(),
        created_users,
        functions_changed: listened.functions,
        cache,
        session_user,
        abuse_trusted,
        abuse_multiplier,
        abuse_params: context.abuse_params,
        deletes: context.events.deletes,
        queued: context.events.queued,
        metrics: listened.metrics,
        usage_resource,
        request: info,
        status,
        response_size: 0,
        kept,
        committed_only: false,
        failure: None,
    }
}

/// Shutdown work for a failed request that already stored something: flushes only the explicitly
/// queued `deletes`, `queued` messages and `batch` emissions, and the events of the users it created.
pub(in crate::platform) fn prepare_committed(
    context: Context,
    status: StatusCode,
    failure: Option<failures::Failure>,
) -> Job {
    let mut job = prepare(context, status, String::new(), Bytes::new(), false);
    job.failure = failure;
    job.committed_only = true;
    job.cache = None;
    job.session_user = None;
    job.event = None;
    job.functions_changed = false;
    job.usage_resource = None;
    job.metrics.clear();
    job
}

/// Audit and usage renderers only look up literal `{request.key}` references.
/// Keep those values, with the last path parameter winning as in the full
/// merged map. A write's data can be much larger than its resource path.
fn resource_params(context: &Context, template: &str) -> serde_json::Map<String, Value> {
    let mut params = serde_json::Map::new();
    for (start, prefix) in template.match_indices("{request.") {
        let Some((key, _)) = template[start + prefix.len()..].split_once('}') else { break };
        let value = context
            .path_params
            .iter()
            .rev()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
            .or_else(|| context.request.params().get(key));
        if let Some(value) = value {
            params.insert(key.to_owned(), value.clone());
        }
    }
    params
}

/// Keep the original response for usage references even when events use a
/// different payload. Parse it in the usage hook, after scheduling shutdown.
#[derive(Clone)]
enum UsageResource {
    Path(String),
    Template { template: &'static str, request: serde_json::Map<String, Value>, response: Option<Bytes> },
}

impl UsageResource {
    fn capture(context: &Context, body: &Bytes) -> Option<Self> {
        if !context.route.has_group(Group::Api) {
            return None;
        }
        // The action's own path counts in every edition, the route's label only where it is read.
        if let Some(path) = &context.usage_path {
            return Some(Self::Path(path.clone()));
        }
        let template = context.route.labels().usage_resource;
        if template.is_empty() || !context.state.hooks.usage_resource_path() {
            return None;
        }
        let request = resource_params(context, template);
        let reads_response = template.split('{').skip(1).any(|reference| !reference.starts_with("request."));
        Some(Self::Template { template, request, response: reads_response.then(|| body.clone()) })
    }

    fn render(&self) -> String {
        match self {
            Self::Path(path) => path.clone(),
            Self::Template { template, request, response } => {
                let payload = match response.as_ref().and_then(|body| crate::answer::read(body)) {
                    Some(Value::Object(payload)) => payload,
                    _ => serde_json::Map::new(),
                };
                cache_write::render(template, request, &payload)
            }
        }
    }
}

/// An event's payload as queued: the response's, or PHP's empty array
/// (`$queueForEvents`'s payload when no response sets one).
fn raw(bytes: &Bytes) -> Text<'static> {
    let text = std::str::from_utf8(bytes).unwrap_or("[]");
    Text::new(text).unwrap_or_else(|_| Text::new("[]").expect("valid json"))
}

impl Job {
    /// Runs onboarding, the cache write, the success limits' hits and a batch the answer waits for, then the rest in a background
    /// task a stopping process waits for ([`crate::jobs`]); `response_size`
    /// is the bytes sent (`getSize()`).
    pub(in crate::platform) async fn schedule(mut self, response_size: usize) {
        // A shadow process schedules nothing: a dry run's job is recorded ([`Job::capture`]).
        if self.state.is_shadow() {
            return;
        }
        self.response_size = response_size;
        if !self.committed_only {
            let stages = self.stages();
            if !self.project.is_console() {
                self.onboarding(stages).await;
            } else if !stages.is_empty() {
                let job = self.clone();
                self.state.jobs.spawn(async move { job.onboarding(stages).await });
            }
            // The response cache is written before the response goes out, as PHP's
            // shutdown writes it in the request: a purge that follows the response
            // (an overwrite's) must not be undone by a write still pending.
            self.cache_write().await;
            abuse_reset::abuse_count(
                &self.state,
                *self.route.labels(),
                self.abuse_trusted,
                self.abuse_multiplier,
                &self.abuse_params,
            )
            .await;
        }
        if let Some(transaction) = self.batch_transaction.take() {
            self.batch_first(transaction).await;
        }
        let jobs = self.state.jobs.clone();
        jobs.spawn(self.run());
    }

    /// Publishes the batch in a job of its own, which the answer waits for up to [`BATCH_WAIT`].
    /// Neither a slow broker nor a failed job changes the answer: the writes are stored.
    async fn batch_first(&mut self, transaction: String) {
        let batch = std::mem::take(&mut self.batch);
        if batch.is_empty() {
            return;
        }
        let (mut job, rows, id) = (self.clone(), batch.len(), &self.project.id);
        // The rest of this request's work counts on its own.
        job.unsent = Arc::default();
        let mut events = self.state.commit_events.start(BATCH_WAIT, id.clone(), transaction, rows);
        let sending = self.state.jobs.spawn(async move {
            let project = job.project.message_payload();
            job.dispatch_batch(&project, &project, batch, |sent| events.ended(sent)).await;
        });
        match utopia_async::timeout(BATCH_WAIT, sending).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::error!(project = %id, rows, %error, "a commit's events could not all be sent"),
            Err(_) => tracing::warn!(project = %id, rows, "a commit's events were still being sent when it answered"),
        }
    }

    /// A dry run's shutdown work ([`crate::shadow::DryRun`]), before the response is
    /// returned: the steps that only publish (deletes, created users' events, queued
    /// messages, events, audits, usage) run, and the publishers record them. The steps that
    /// write elsewhere are skipped and named in the effects: onboarding (the platform
    /// database), the abuse reset (the limits' Redis), the session limit and the edition's
    /// shutdown hooks. The response cache is only written for reads.
    pub(in crate::platform) async fn capture(mut self, run: &crate::shadow::DryRun, response_size: usize) {
        self.response_size = response_size;
        let project_payload = self.project.message_payload();
        let trimmed = project_payload.clone();
        let batch = std::mem::take(&mut self.batch);
        if self.committed_only {
            self.dispatch_committed(&project_payload, &trimmed, batch).await;
            return;
        }
        run.skipped("onboarding");
        if !self.route.labels().abuse.is_empty() {
            run.skipped("abuse-reset");
        }
        if self.session_user.is_some() {
            run.skipped("session-limit");
        }
        run.skipped("edition-shutdown");
        self.dispatch(&project_payload, &trimmed, batch).await;
    }

    async fn run(mut self) {
        // Functions, webhooks and events all carry the project's context.
        let project_payload = self.project.message_payload();
        let trimmed = project_payload.clone();
        let batch = std::mem::take(&mut self.batch);
        if self.committed_only {
            self.dispatch_committed(&project_payload, &trimmed, batch).await;
            self.failure().await;
            return;
        }

        abuse_reset::abuse_reset(&self.state, *self.route.labels(), self.abuse_trusted, &self.abuse_params).await;
        // The session limit only deletes rows and purges their cache, which
        // the work below neither reads nor orders against: it runs alongside.
        utopia_async::join!(self.session_limit(), self.dispatch(&project_payload, &trimmed, batch));

        // The edition's shutdown hooks: its groups' come after the `api` group's.
        let finished = Finished {
            state: self.state.clone(),
            project: self.project.clone(),
            route: self.route.clone(),
            event: self.event.clone().or_else(|| self.route.event().map(str::to_owned)).filter(|e| !e.is_empty()),
            params: self.params.clone(),
            authorization: self.authorization.clone(),
            kept: self.kept.clone(),
        };
        self.state.hooks.shutdown(&finished).await;
    }

    /// Flushes only the side effects of what is already stored (`deletes`, `created_users`, `queued`, `batch`).
    async fn dispatch_committed(&self, project_payload: &Value, trimmed: &Value, batch: Vec<Emission>) {
        for delete in &self.deletes {
            self.publish(&self.state.config.queue_deletes, delete).await;
        }
        self.dispatch_created_users(project_payload, trimmed).await;
        for (queue, message) in &self.queued {
            self.publish(queue, message).await;
        }
        self.dispatch_batch(project_payload, trimmed, batch, |_| {}).await;
    }

    /// Database listener: `users.[userId].create`.
    async fn dispatch_created_users(&self, project_payload: &Value, trimmed: &Value) {
        for (user_id, payload) in &self.created_users {
            let params = vec![("userId".to_owned(), user_id.clone())];
            let pattern = "users.[userId].create";
            let Ok(events) = event::generate_events(pattern, &params) else { continue };
            let payload = raw(payload);
            let message =
                FunctionMessage::new(project_payload, &self.actor, &payload, &events, &self.state.config.platform);
            self.publish(&self.state.config.queue_functions, &message).await;
            if !self.project.webhooks.is_empty() {
                let message = WebhookMessage::new(trimmed, &self.actor, &payload, &events);
                self.publish(&self.state.config.queue_webhooks, &message).await;
            }
            if !self.project.is_console() {
                self.realtime(&events, pattern, &params, &payload).await;
            }
        }
    }

    /// `ended` is told after each event whether all its messages were sent.
    async fn dispatch_batch(
        &self,
        project_payload: &Value,
        trimmed: &Value,
        batch: Vec<Emission>,
        mut ended: impl FnMut(bool),
    ) {
        if batch.is_empty() {
            return;
        }
        let mut job = self.clone();
        for emission in batch {
            job.params = emission.params;
            job.payload = emission.payload;
            job.sensitive = emission.sensitive;
            job.database = emission.database;
            job.bucket = emission.bucket;
            let database_type = job.database.as_ref().map(|database| database.kind.as_str());
            match event::generate_database_events(&emission.event, &job.params, database_type) {
                Ok(events) => job.trigger(&events, &emission.event, project_payload, trimmed).await,
                Err(e) => {
                    job.unsent.store(true, Ordering::Relaxed);
                    tracing::warn!(error = %e, pattern = emission.event, "event generation failed");
                }
            }
            ended(!job.unsent.swap(false, Ordering::Relaxed));
        }
    }

    /// The messages, purges and records of the request, in PHP's order.
    async fn dispatch(&self, project_payload: &Value, trimmed: &Value, batch: Vec<Emission>) {
        let (project_payload, trimmed) = (project_payload.clone(), trimmed.clone());
        // `purge-function-events-cache`.
        if self.functions_changed
            && let Some(key) = self.function_events_key().await
        {
            let _ = self.state.cache.purge(&key, "").await;
        }

        for delete in &self.deletes {
            self.publish(&self.state.config.queue_deletes, delete).await;
        }

        self.dispatch_created_users(&project_payload, &trimmed).await;

        for (queue, message) in &self.queued {
            self.publish(queue, message).await;
        }

        // An empty event is one the action reset (`$queueForEvents->reset()`).
        if let Some(pattern) = self.event.as_deref().or(self.route.event()).filter(|p| !p.is_empty()) {
            let database_type = self.database.as_ref().map(|database| database.kind.as_str());
            match event::generate_database_events(pattern, &self.params, database_type) {
                Ok(events) => self.trigger(&events, pattern, &project_payload, &trimmed).await,
                Err(e) => tracing::warn!(error = %e, pattern, "event generation failed"),
            }
        }

        // The batch was moved out before dispatch. Reuse one job for all document events
        // without changing the request context used by audit, usage and edition hooks.
        self.dispatch_batch(&project_payload, &trimmed, batch, |_| {}).await;

        self.audit().await;
        self.usage().await;
    }

    fn publish_failure(&self, queue: &str, error: &str) {
        self.unsent.store(true, Ordering::Relaxed);
        if self.route.name() == "createExecution" {
            let id = self.params.iter().find(|(k, _)| k == "executionId").map(|(_, v)| v.as_str());
            tracing::error!(execution_id = id, queue, "execution shutdown publish failed");
            let step = if queue == self.state.config.queue_usage { "usage" } else { "event" };
            self.state
                .telemetry
                .counter("functions.execution.publish.failures", None, None)
                .add(1, &[("step", utopia_telemetry::Value::from(step))]);
        } else {
            tracing::warn!(error, queue, "queue publish failed");
        }
    }

    async fn publish<T: serde::Serialize>(&self, queue: &str, payload: &T) {
        if let Err(e) = self.state.publisher.publish(queue, payload).await {
            self.publish_failure(queue, &e.to_string());
        }
    }

    async fn publish_value(&self, queue: &str, payload: Value) {
        if let Err(e) = self.state.publisher.publish_value(queue, payload).await {
            self.publish_failure(queue, &e.to_string());
        }
    }
}
