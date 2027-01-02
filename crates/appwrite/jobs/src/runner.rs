use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex as SyncMutex};
use std::time::{Duration, Instant};

use appwrite_compute::artifacts::Artifact as BuildArtifact;
use appwrite_core::config::env_int;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::{Databases, Project};
use appwrite_core::platform::State;
use appwrite_core::{Error, Result};
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::{Mutex, oneshot};
use utopia_database::datetime::Timestamp;
use utopia_database::{Authorization, Database, Document, Query};
use utopia_span::Span;
use utopia_storage::DeviceType;

use crate::callback::{Artifact, Callback, Exit, Log, Message};
use crate::deployment::{Deployment, Finalized};
use crate::redaction::Redactor;
use crate::state;
use crate::storage::{Storage, storage_error};

const DEDUPE_TTL: i64 = 3600;
const LOCK_TTL: i64 = 30;
const LOCK_WAIT: Duration = Duration::from_secs(10);
const SECRET_REFRESH: Duration = Duration::from_secs(30);
const INTERNAL_ERROR: &str = "Internal server error. Please try again.";

#[derive(Debug, Clone)]
pub enum Completion {
    Applied,
    Skipped,
    Requeue,
    Permanent(String),
}

struct Redaction {
    expires: Instant,
    refreshed: Instant,
    redactor: Redactor,
}

#[derive(Default)]
struct LogGate {
    writer: Mutex<()>,
    pending: SyncMutex<Vec<PendingLog>>,
}

struct PendingLog {
    token: Arc<()>,
    marker: Option<String>,
    chunk: String,
    result: oneshot::Sender<std::result::Result<Completion, String>>,
}

struct PendingEntry<'a> {
    gate: &'a LogGate,
    token: Arc<()>,
}

impl Drop for PendingEntry<'_> {
    fn drop(&mut self) {
        self.gate
            .pending
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .retain(|entry| !Arc::ptr_eq(&entry.token, &self.token));
    }
}

#[async_trait::async_trait]
pub trait Effects: Send + Sync {
    fn prepare(&self, database: &Database, project: &Project) -> Result<()>;
    async fn limits(&self, platform: &Database, project: &Project) -> Result<Limits>;
    fn artifact_message(&self, deployment: &Document, artifact: &Artifact) -> Option<&'static str> {
        artifact.user_message(deployment.string_or_empty("type") == "vcs")
    }
    async fn before_ready(&self, job: &Job<'_>, row: &Document, span: &Span) -> Result<()>;
    async fn finalized(&self, job: &Job<'_>, finalized: &Finalized, span: &Span) -> Result<()>;
    async fn processing(&self, deployment: &Deployment<'_>, project: &Project, row: &Document);
    async fn realtime(&self, project: &Project, row: &Document) -> Result<()>;
    async fn terminal(&self, project: &Project, row: &Document) -> Result<()>;
    async fn usage(&self, project: &Project, resource: &Document, row: &Document, extension: Option<i64>)
    -> Result<()>;
}

pub struct Limits {
    pub timeout: i64,
    pub size: i64,
}

impl Limits {
    pub fn from_env() -> Self {
        Self {
            timeout: env_int("_APP_COMPUTE_BUILD_TIMEOUT", 900),
            size: env_int("_APP_COMPUTE_BUILD_SIZE_LIMIT", 2_000_000_000),
        }
    }
}

pub struct Runner<E> {
    state: Arc<State>,
    effects: E,
    redactors: Mutex<HashMap<String, Redaction>>,
    log_gates: SyncMutex<HashMap<String, Arc<LogGate>>>,
}

pub struct Job<'a> {
    pub deployment: Deployment<'a>,
    pub project: &'a Project,
    limits: Limits,
    storage: &'a Storage,
}

fn source_hint(project: &Project, row: &Document, artifact: &Artifact) -> Option<&'static str> {
    let error = artifact.error.as_ref()?;
    if artifact.artifact_id != "source"
        || artifact.artifact_type != "download"
        || error.code != "download_http_error"
        || !error.message.eq_ignore_ascii_case("Download failed with status 403")
        || row.string_or_empty("type") == "vcs"
        || !row.string_or_empty("providerRepositoryId").is_empty()
    {
        return None;
    }

    let service = row.string_or_empty("resourceType");
    if project.services.get(&service) != Some(&Value::Bool(false)) {
        return None;
    }
    match service.as_str() {
        "sites" => Some(
            "The download of the source was refused. The Sites service is switched off in this project, turn it on under Services and build again.",
        ),
        "functions" => Some(
            "The download of the source was refused. The Functions service is switched off in this project, turn it on under Services and build again.",
        ),
        _ => None,
    }
}

impl<E: Effects> Runner<E> {
    pub fn new(state: Arc<State>, effects: E) -> Self {
        Self { state, effects, redactors: Mutex::new(HashMap::new()), log_gates: SyncMutex::new(HashMap::new()) }
    }

    pub async fn handle(&self, payload: &Value, span: &Span) -> Result<Completion> {
        let message = Message::deserialize(payload).map_err(storage_error)?;
        let metadata = message.metadata().map_err(storage_error)?;
        let id = metadata.deployment_id;
        if id.is_empty() {
            return Ok(Completion::Skipped);
        }

        let authorization = Arc::new(Authorization::new(false));
        let platform = self.state.databases.platform(authorization.clone())?;
        let project = self.state.projects.get(&platform, &message.project.id).await?;
        let project = project
            .filter(|project| message.project.sequence.is_empty() || message.project.sequence == project.sequence);
        span.set("deployment.id", id.as_str());
        span.set("project.id", message.project.id.as_str());
        let Some(project) = project else {
            span.set("skipped", "deleted");
            return Ok(Completion::Skipped);
        };
        let database = if project.is_console() {
            platform.clone()
        } else {
            self.state.databases.project(&project, authorization)?
        };
        let scope = format!("worker.{}", span.get("queue.name").as_str().unwrap_or("v1-jobs"));
        Databases::scope(&database, &scope);
        Databases::scope(&platform, &scope);
        self.effects.prepare(&database, &project)?;
        let deployment = Deployment { database: &database, platform: &platform, id: &id };
        let key = format!("jobs-deployment:{}:{id}", project.sequence);
        let callback = message.callback().map_err(storage_error)?;
        let marker =
            if message.id.is_empty() { None } else { Some(format!("jobs-event-{}-{}", project.sequence, message.id)) };
        if let Callback::Log(log) = callback {
            let fingerprint = metadata.secrets.as_str().unwrap_or_default();
            return self.queue_log(&deployment, &project, &key, fingerprint, log, marker).await;
        }

        let mut waited = None;
        if matches!(callback, Callback::Complete) {
            let row = deployment.read().await?;
            if !row.is_empty() && !state::terminal(&row.string_or_empty("status")) {
                let storage = Storage::new(&project.id, &row)?;
                if storage.builds.kind() != DeviceType::Local {
                    waited = Some(storage.wait(&row.string_or_empty("buildPath")).await?);
                }
            }
        }

        let result = self
            .state
            .lock
            .with_key(&key, LOCK_TTL, LOCK_WAIT, async {
                if let Some(marker) = &marker
                    && self.state.cache.load(marker, DEDUPE_TTL, "").await.map_err(storage_error)?.is_some()
                {
                    return Ok(Completion::Skipped);
                }
                let row = deployment.read().await?;
                if row.is_empty() || row.string_or_empty("status") == "canceled" {
                    return Ok(Completion::Skipped);
                }
                let limits = self.effects.limits(&platform, &project).await?;
                let storage = Storage::new(&project.id, &row)?;
                let job = Job { deployment, project: &project, limits, storage: &storage };
                self.apply(&job, row, callback, &message.time, waited, marker.as_deref(), span).await
            })
            .await?;

        let Some(result) = result else {
            return Ok(Completion::Requeue);
        };
        let result = result?;
        if !matches!(result, Completion::Permanent(_)) {
            let missing = database.get_document("deployments", &id, Vec::new(), false).await?.is_empty();
            if missing {
                let builds = appwrite_core::device::code(appwrite_core::device::Code::Builds, &project.id)
                    .map_err(storage_error)?;
                Storage::delete_directory(builds.as_ref(), &id).await?;
            }
        }
        Ok(result)
    }

    async fn queue_log(
        &self,
        deployment: &Deployment<'_>,
        project: &Project,
        key: &str,
        fingerprint: &str,
        log: Log,
        marker: Option<String>,
    ) -> Result<Completion> {
        let gate = {
            let mut gates = self.log_gates.lock().unwrap_or_else(|error| error.into_inner());
            gates.retain(|_, gate| Arc::strong_count(gate) > 1);
            gates.entry(key.to_owned()).or_default().clone()
        };
        let token = Arc::new(());
        let (send, mut receive) = oneshot::channel();
        gate.pending.lock().unwrap_or_else(|error| error.into_inner()).push(PendingLog {
            token: token.clone(),
            marker,
            chunk: log.lines.join("\n"),
            result: send,
        });
        let _entry = PendingEntry { gate: &gate, token };
        let _writer = tokio::select! {
            result = &mut receive => return result.map_err(storage_error)?.map_err(Error::internal),
            writer = tokio::time::timeout(LOCK_WAIT + Duration::from_secs(LOCK_TTL as u64), gate.writer.lock()) => {
                match writer {
                    Ok(writer) => writer,
                    Err(_) => return Ok(Completion::Requeue),
                }
            }
        };
        if let Ok(result) = receive.try_recv() {
            return result.map_err(Error::internal);
        }

        let mut batch = Vec::new();
        let result = self
            .state
            .lock
            .with_key(key, LOCK_TTL, LOCK_WAIT, async {
                batch = std::mem::take(&mut *gate.pending.lock().unwrap_or_else(|error| error.into_inner()));
                self.flush_logs(deployment, project, key, fingerprint, &batch).await
            })
            .await;
        let result = result.map(|result| result.unwrap_or(Ok(Completion::Requeue))).and_then(|result| result);
        for pending in batch {
            let _ = pending.result.send(result.as_ref().cloned().map_err(ToString::to_string));
        }
        result
    }

    async fn flush_logs(
        &self,
        deployment: &Deployment<'_>,
        project: &Project,
        key: &str,
        fingerprint: &str,
        batch: &[PendingLog],
    ) -> Result<Completion> {
        let mut markers = Vec::new();
        let mut chunks = Vec::new();
        let mut seen = HashSet::new();
        for entry in batch {
            if let Some(marker) = &entry.marker {
                if !seen.insert(marker)
                    || self.state.cache.load(marker, DEDUPE_TTL, "").await.map_err(storage_error)?.is_some()
                {
                    continue;
                }
                markers.push(marker.as_str());
            }
            if !entry.chunk.is_empty() {
                chunks.push(entry.chunk.as_str());
            }
        }
        if chunks.is_empty() && markers.is_empty() {
            return Ok(Completion::Skipped);
        }
        let row = deployment.read().await?;
        if row.is_empty() || row.string_or_empty("status") == "canceled" {
            return Ok(Completion::Skipped);
        }
        let timeout = self.effects.limits(deployment.platform, project).await?.timeout;
        let mut logs = chunks.join("\n");
        if !logs.is_empty() {
            let now = Instant::now();
            let refresh = {
                let mut redactors = self.redactors.lock().await;
                redactors.retain(|_, entry| entry.expires > now);
                redactors.get(key).is_none_or(|entry| now.duration_since(entry.refreshed) >= SECRET_REFRESH)
            };
            let resource = if refresh { Some(deployment.resource(&row).await?) } else { None };
            let mut redactors = self.redactors.lock().await;
            let entry = redactors.entry(key.to_owned()).or_insert_with(|| Redaction {
                expires: now
                    .checked_add(Duration::from_secs(timeout.max(0).saturating_add(DEDUPE_TTL) as u64))
                    .unwrap_or(now),
                refreshed: now,
                redactor: Redactor::default(),
            });
            if let Some(resource) = resource {
                entry.redactor.observe(&resource, fingerprint);
                entry.refreshed = now;
            }
            logs = entry.redactor.redact(logs);
        }

        let fields = state::append_logs(&row, &logs, Timestamp::now());
        let started = fields.string_or_empty("status") == "building";
        let marked = SyncMutex::new(Vec::new());
        let result = deployment
            .database
            .with_transaction(|| {
                let fields = fields.clone();
                let row = row.clone();
                let marked = &marked;
                let markers = &markers;
                async move {
                    marked.lock().unwrap_or_else(|error| error.into_inner()).clear();
                    let row = if fields.is_empty() {
                        row
                    } else {
                        deployment.update(fields, Vec::new()).await?;
                        deployment.read().await?
                    };
                    for &marker in markers {
                        self.mark(marker).await.map_err(|error| utopia_database::Error::database(error.to_string()))?;
                        marked.lock().unwrap_or_else(|error| error.into_inner()).push(marker);
                    }
                    Ok(row)
                }
            })
            .await;
        if result.is_err() {
            for marker in marked.into_inner().unwrap_or_else(|error| error.into_inner()) {
                if let Err(error) = self.state.cache.purge(marker, "").await {
                    tracing::warn!(%error, "A rolled-back log marker could not be removed");
                }
            }
        }
        let row = result?;
        if started && row.string_or_empty("status") == "building" {
            self.effects.processing(deployment, project, &row).await;
        }
        self.effects.realtime(project, &row).await?;
        Ok(Completion::Applied)
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "The callback, storage wait, dedupe marker and trace are delivery-specific"
    )]
    async fn apply(
        &self,
        job: &Job<'_>,
        row: Document,
        callback: Callback,
        time: &str,
        waited: Option<bool>,
        marker: Option<&str>,
        span: &Span,
    ) -> Result<Completion> {
        let status_before = row.string_or_empty("status");
        let duration_before = state::duration(&row);
        let now = Timestamp::now();
        let artifact = match &callback {
            Callback::Artifact(artifact) => Some(artifact),
            _ => None,
        };
        let mut row = match &callback {
            Callback::Artifact(artifact) => self.artifact(job, row, artifact, span).await?,
            Callback::Exit(exit) => self.exit(job, row, exit, time, now, span).await?,
            Callback::Complete => self.complete(job, row, time, now, span).await?,
            _ => row,
        };
        if row.is_empty() {
            span.set("skipped", "deleted");
            return Ok(Completion::Skipped);
        }
        if waited == Some(false)
            && BuildArtifact::open(job.storage.builds.clone(), &row.string_or_empty("buildPath")).await?.is_none()
        {
            row = self.finish(job, Err("Build output artifact delivery did not complete."), span).await?;
        }

        let status = row.string_or_empty("status");
        let terminal = matches!(status.as_str(), "ready" | "failed");
        let duration = state::duration(&row);
        let became_terminal = status != status_before && terminal;
        let new_usage = terminal && duration.is_some() && (became_terminal || duration_before.is_none());
        let extension = match (duration_before, duration) {
            (Some(before), Some(after)) if status == "failed" && status_before == "failed" && after > before => {
                Some(after - before)
            }
            _ => None,
        };
        if new_usage || extension.is_some() {
            let resource = job.deployment.resource(&row).await?;
            if !resource.is_empty() {
                self.effects.usage(job.project, &resource, &row, extension).await?;
            }
        }
        self.effects.realtime(job.project, &row).await?;
        if became_terminal {
            self.effects.terminal(job.project, &row).await?;
        }
        let permanent = artifact.filter(|artifact| {
            artifact.status == "failed"
                && status_before != "failed"
                && !matches!(artifact.artifact_id.as_str(), "cache" | "manifest")
                && self.effects.artifact_message(&row, artifact).is_none()
        });
        if let Some(marker) = marker {
            self.mark(marker).await?;
        }
        Ok(if let Some(artifact) = permanent {
            span.set("artifact.id", artifact.artifact_id.as_str());
            span.set("artifact.type", artifact.artifact_type.as_str());
            if let Some(error) = &artifact.error {
                span.set("artifact.error.code", error.code.as_str());
            }
            let detail = artifact.error.as_ref().map_or("no error reported", |error| error.message.as_str());
            Completion::Permanent(format!("Build artifact '{}' failed: {detail}", artifact.artifact_id))
        } else {
            Completion::Applied
        })
    }

    async fn mark(&self, marker: &str) -> Result<()> {
        if !self.state.cache.save(marker, &php_std::Value::Bool(true), "", DEDUPE_TTL).await.map_err(storage_error)? {
            return Err(Error::internal("Failed to record processed build callback."));
        }
        Ok(())
    }

    async fn artifact(&self, job: &Job<'_>, mut row: Document, artifact: &Artifact, span: &Span) -> Result<Document> {
        let status = row.string_or_empty("status");
        let failed = artifact.status == "failed";
        match artifact.artifact_id.as_str() {
            "manifest" => {
                if !state::terminal(&status) && row.string_or_empty("adapter").is_empty() {
                    let files = if artifact.status == "success" {
                        artifact.content.get("files").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
                    } else {
                        &[]
                    };
                    if let Some(mismatch) = job.deployment.detect(&row, files).await? {
                        return self.finish(job, Err(mismatch), span).await;
                    }
                    row = job.deployment.read().await?;
                }
                return self.ready(job, row, span).await;
            }
            "output" if state::terminal(&status) => return Ok(row),
            "output" if artifact.status == "success" => return self.ready(job, row, span).await,
            "cache" => {}
            _ if failed => {
                let message = self
                    .effects
                    .artifact_message(&row, artifact)
                    .or_else(|| source_hint(job.project, &row, artifact))
                    .unwrap_or(INTERNAL_ERROR);
                return self.finish(job, Err(message), span).await;
            }
            "sourceUpload" if artifact.status == "success" => {
                let source = job.storage.source_path(job.deployment.id);
                let fields = Document::from_pairs([("sourcePath", source.as_str().into())])?;
                return self.unconditional(job, fields).await;
            }
            "sourceSize" if artifact.status == "success" => {
                let size =
                    artifact.content.as_i64().or_else(|| artifact.content.as_str()?.parse().ok()).unwrap_or_default();
                if size > 0 {
                    let fields = Document::from_pairs([
                        ("sourceSize", size.into()),
                        ("totalSize", size.saturating_add(state::size(&row, "buildSize")).into()),
                    ])?;
                    row = self.unconditional(job, fields).await?;
                    if !row.string_or_empty("buildEndedAt").is_empty() {
                        row = self.keep_source(job, row, span).await?;
                    }
                }
            }
            _ => {}
        }
        Ok(row)
    }

    async fn unconditional(&self, job: &Job<'_>, fields: Document) -> Result<Document> {
        Ok(job.deployment.database.update_document("deployments", job.deployment.id, fields).await?)
    }

    async fn exit(
        &self,
        job: &Job<'_>,
        mut row: Document,
        exit: &Exit,
        time: &str,
        now: Timestamp,
        span: &Span,
    ) -> Result<Document> {
        let status = row.string_or_empty("status");
        if status == "ready" || (status == "failed" && state::duration(&row).is_some()) {
            return Ok(row);
        }
        let emitted = state::emitted_at(time, now);
        let ended = if status == "failed" { emitted } else { row.datetime("buildEndedAt").unwrap_or(emitted) };
        if let Some(message) = exit.failure_message() {
            row = self.finish(job, Err(&message), span).await?;
        }
        let seconds = state::exit_duration(&row, exit, job.limits.timeout, ended);
        let fields = Document::from_pairs([("buildDuration", seconds.into())])?;
        job.deployment
            .update(fields, vec![Query::is_null("buildDuration"), Query::not_equal("status", "ready")])
            .await?;
        self.ready(job, job.deployment.read().await?, span).await
    }

    async fn complete(
        &self,
        job: &Job<'_>,
        row: Document,
        time: &str,
        now: Timestamp,
        span: &Span,
    ) -> Result<Document> {
        let fields = state::complete_update(&row, state::emitted_at(time, now), job.limits.timeout);
        let row = if fields.is_empty() {
            row
        } else {
            job.deployment.update(fields, Vec::new()).await?;
            job.deployment.read().await?
        };
        let row = self.keep_source(job, row, span).await?;
        self.ready(job, row, span).await
    }

    async fn keep_source(&self, job: &Job<'_>, row: Document, span: &Span) -> Result<Document> {
        if let Some(source) = job.storage.staged_source(&row, span).await {
            let fields = Document::from_pairs([("sourcePath", source.as_str().into())])?;
            match self.unconditional(job, fields).await {
                Ok(updated) => return Ok(updated),
                Err(error) => {
                    span.set("source.error", error.to_string());
                }
            }
        }
        Ok(row)
    }

    async fn ready(&self, job: &Job<'_>, row: Document, span: &Span) -> Result<Document> {
        if row.is_empty() || !state::ready_to_check(&row) {
            return Ok(row);
        }
        let path = row.string_or_empty("buildPath");
        let Some(artifact) = BuildArtifact::open(job.storage.builds.clone(), &path).await? else {
            return self.finish(job, Err("Build produced no output artifact."), span).await;
        };
        let size = i64::try_from(artifact.size()).unwrap_or(i64::MAX);
        if job.limits.size != 0 && size > job.limits.size {
            job.storage.builds.delete(&path, false).await.map_err(storage_error)?;
            let limit = php_std::format::number_format(
                php_std::value::Number::Float(job.limits.size as f64 / 1_000_000.0),
                2,
                b".",
                b",",
            );
            let message = format!("Build size should be less than {} MBs.", String::from_utf8_lossy(&limit));
            return self.finish(job, Err(&message), span).await;
        }
        self.effects.before_ready(job, &row, span).await?;
        self.finish(job, Ok(size), span).await
    }

    async fn finish(&self, job: &Job<'_>, outcome: std::result::Result<i64, &str>, span: &Span) -> Result<Document> {
        let finalized = job.deployment.finalize(outcome, Timestamp::now(), job.project).await?;
        self.effects.finalized(job, &finalized, span).await?;
        Ok(finalized.row)
    }
}
