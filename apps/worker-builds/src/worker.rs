//! Core `worker-builds` state machine (`Appwrite\Platform\Modules\Functions\Workers\Builds`).
//!
//! Handles the two flows that reach `v1-builds`:
//! 1. **Template-into-repo pushes**: pure-Rust download from `codeload.github.com` + pure-Rust
//!    Git Smart HTTP tree merge & packfile push, then submission to OpenRuntimes `jobs-service`.
//! 2. **Entire VCS builds**: pure-Rust HTTP tree/raw download into a flat `.tar.gz` uploaded to
//!    `utopia-storage`, then submission to OpenRuntimes `jobs-service`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use appwrite_core::database::Databases;
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::database::project::Project as CoreProject;
use appwrite_core::locking::Locking;
use appwrite_core::runtimes::Stages;
use appwrite_runtimes::RuntimeRegistry;
use serde_json::Value as JsonValue;
use utopia_cache::Cache;
use utopia_client::Client;
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Error as DbError, PermissionType, Query, Value as DbValue, datetime};
use utopia_queue::Publisher;
use utopia_span::Span;
use utopia_vcs::Error as VcsError;

use crate::config::Config;
use crate::entire;
use crate::git_action::{self, FailedDeployment};
use crate::jobs::{BuildJob, BuildSource, JobsClient};
use crate::payload::{
    self, BuildPayload, DeploymentPayload, ProjectPayload, ResourcePayload, RuntimeInfo, SpecInfo, TemplatePayload,
    Variables, document_json,
};
use crate::realtime::RealtimePublisher;
use crate::smart_http::{self, GitError};
use crate::storage::Storage;
use crate::usage;
use crate::vcs::{self, InstallationCredentials, ProviderAdapter};

const APP_VCS_GITHUB_USERNAME: &str = "Appwrite";
const APP_VCS_GITHUB_EMAIL: &str = "team@appwrite.io";
const APP_VCS_GITHUB_URL: &str = "https://github.com/TeamAppwrite";
const APP_LOG_LENGTH_LIMIT: usize = 1_000_000;
const DETECTION_SEP_START: &str = "{APPWRITE_DETECTION_SEPARATOR_START}";
const DETECTION_SEP_END: &str = "{APPWRITE_DETECTION_SEPARATOR_END}";

/// How long a change may hold the lock of a deployment's callbacks, and how long it waits for it.
const LOCK_TTL: i64 = 30;
const LOCK_WAIT: Duration = Duration::from_secs(10);
const CLAIM_CHANGED: &str = "Deployment claim changed.";

/// Classifies build failures into user-facing (acked on queue, shown in `buildLogs`) vs.
/// internal (masked in `buildLogs`, returned to queue for retry / dead-letter).
#[derive(Debug)]
pub enum BuildError {
    /// User-actionable failure (`BuildException` / `AppwriteException` code < 500).
    UserFacing { error_type: String, message: String },
    /// Internal failure masked from users and surfaced to the queue harness.
    Internal(String),
}

impl BuildError {
    fn user_facing(error_type: impl Into<String>, message: impl Into<String>) -> Self {
        Self::UserFacing { error_type: error_type.into(), message: message.into() }
    }

    fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }

    pub fn is_user_facing(&self) -> bool {
        matches!(self, Self::UserFacing { .. })
    }

    pub fn message(&self) -> &str {
        match self {
            Self::UserFacing { message, .. } | Self::Internal(message) => message,
        }
    }
}

/// Tail-truncates build logs to `APP_LOG_LENGTH_LIMIT`, matching `Builds::truncateBuildLogs()`.
pub fn truncate_build_logs(logs: &str) -> String {
    if logs.len() <= APP_LOG_LENGTH_LIMIT {
        return logs.to_owned();
    }
    let warning = format!("[WARNING] Logs truncated. The output exceeded {APP_LOG_LENGTH_LIMIT} characters.\n");
    let keep = APP_LOG_LENGTH_LIMIT.saturating_sub(warning.len());
    let mut start = logs.len().saturating_sub(keep);
    while start < logs.len() && !logs.is_char_boundary(start) {
        start += 1;
    }
    format!("{warning}{}", &logs[start..])
}

/// Formats an error message for `buildLogs` (ANSI red coloring + stripping detection separators +
/// appending to previous logs + tail truncation), matching `Builds.php`.
pub fn format_failure_logs(previous_logs: &str, raw_message: &str) -> String {
    let mut message =
        if raw_message.contains('\x1b') { raw_message.to_owned() } else { format!("\x1b[31m{raw_message}") };
    message = message.replace(DETECTION_SEP_START, "").replace(DETECTION_SEP_END, "");
    if !previous_logs.is_empty() {
        message = format!("{previous_logs}\n{message}");
    }
    truncate_build_logs(&message)
}

/// Where a message is in the broker's deliveries of it.
#[derive(Debug, Clone, Copy)]
pub struct Attempt {
    /// Deliveries before this one.
    pub earlier: u64,
    /// Whether the broker won't deliver it again when it fails.
    pub is_final: bool,
}

/// Shared worker services across concurrent build tasks.
pub struct BuildsContext {
    pub config: Config,
    pub databases: Arc<Databases>,
    pub cache: Arc<Cache>,
    pub lock: Locking,
    pub storage: Storage,
    pub jobs: JobsClient,
    pub realtime: RealtimePublisher,
    pub usage_publisher: Publisher,
    pub http_client: Client,
    /// `SigningKey::current()`: signs the source token and the build's API key.
    pub signing_key: String,
    /// Resolves the runtime of messages queued before the API did.
    pub runtimes: RuntimeRegistry,
    /// Refuses frozen runtimes and warns of deprecated ones.
    pub stages: Stages,
}

impl BuildsContext {
    /// Processes one `v1-builds` message.
    ///
    /// Returns `Ok(())` when the build was handed off to `jobs-service`, canceled, or failed with
    /// a user-facing error (nothing to retry). Returns `Err(msg)` on internal failures so
    /// `utopia-queue` records the span failure and retries/dead-letters the delivery.
    pub async fn process(&self, payload: BuildPayload, attempt: Attempt, span: &Span) -> Result<(), String> {
        if payload.r#type != "deployment" && payload.r#type != "retry" {
            return Err(format!("Invalid build type \"{}\"", payload.r#type));
        }
        Build::open(self, &payload, attempt, span).await?.run().await
    }

    /// The runtime the API resolved when it queued the message, or, for one queued before it did,
    /// the runtime from the shared catalog.
    fn runtime(&self, payload: &BuildPayload, resource: &ResourcePayload) -> Option<RuntimeInfo> {
        if let Some(runtime) = payload.runtime.as_ref().filter(|r| !r.image.is_empty()) {
            return Some(runtime.clone());
        }
        let runtime = self.runtimes.get(resource.version(), resource.runtime_key())?;
        Some(RuntimeInfo {
            image: runtime.image.clone(),
            name: runtime.name.to_owned(),
            version: runtime.version.to_owned(),
        })
    }
}

/// The commit being built, and where failures are reported.
struct Commit<'a> {
    provider: &'a ProviderAdapter,
    hash: String,
    /// The repository as the provider names it now, which failures are reported to; the deployment
    /// keeps the one it was created from.
    current_owner: String,
    current_name: String,
}

/// The deployment this worker holds.
struct Claim {
    deployment: DeploymentPayload,
    /// The row as this worker last wrote it: a change applies only while it is still like this.
    row: Document,
    /// Whether the source is ready and the build is being handed to `jobs-service`.
    is_submitting: bool,
}

/// One message being handled.
struct Build<'a> {
    ctx: &'a BuildsContext,
    payload: &'a BuildPayload,
    project: &'a ProjectPayload,
    /// The function or site as it is now, since the message may have waited.
    resource: ResourcePayload,
    resource_doc: Document,
    db_for_platform: Database,
    db_for_project: Database,
    attempt: Attempt,
    span: &'a Span,
    timeout: i64,
    started_at: String,
    started: Instant,
}

impl<'a> Build<'a> {
    async fn open(
        ctx: &'a BuildsContext,
        payload: &'a BuildPayload,
        attempt: Attempt,
        span: &'a Span,
    ) -> Result<Self, String> {
        let project = &payload.project;
        let queued = &payload.resource;
        let timeout = payload.timeout.unwrap_or(ctx.config.build_timeout);

        let resource_key = queued.resource_key()?;
        span.set("build.type", payload.r#type.as_str());
        span.set("project.id", project.id.as_str());
        span.set("resource.id", queued.id.as_str());
        span.set("resource.type", queued.collection.as_str());
        span.set(resource_key, queued.id.as_str());
        span.set("deployment.id", payload.deployment.id.as_str());
        span.set("build.timeout", timeout);

        let db_for_platform = ctx
            .databases
            .platform(Databases::unchecked())
            .map_err(|e| format!("Failed opening platform database: {e}"))?;
        let db_for_project = ctx
            .databases
            .project(&to_core_project(project), Databases::unchecked())
            .map_err(|e| format!("Failed opening project database: {e}"))?;

        let resource_doc = db_for_project
            .get_document(&queued.collection, &queued.id, Vec::new(), false)
            .await
            .map_err(|e| format!("Failed reading resource '{}': {e}", queued.id))?;
        if resource_doc.is_empty() {
            return Err("Resource not found".to_owned());
        }
        let resource =
            ResourcePayload { collection: queued.collection.clone(), ..payload::from_document(&resource_doc)? };

        Ok(Self {
            ctx,
            payload,
            project,
            resource,
            resource_doc,
            db_for_platform,
            db_for_project,
            attempt,
            span,
            timeout,
            started_at: now_iso(),
            started: Instant::now(),
        })
    }

    async fn run(&self) -> Result<(), String> {
        let row = self.read_deployment().await.map_err(|e| format!("Failed reading deployment: {e}"))?;
        let queued = &self.payload.deployment.sequence;
        // Another deployment may have been created under the ID of one that was deleted.
        if row.is_empty() || (!queued.is_empty() && *queued != sequence_text(&row)) {
            return Err("Deployment not found".to_owned());
        }
        match row.string("status").unwrap_or_default().as_str() {
            "ready" | "building" => return Ok(()),
            "canceled" => return self.cancel().await.map(|_| ()),
            // Jobs records an end for a build it fails. Only the unfinished failure of an earlier delivery is tried
            // again.
            "failed"
                if self.attempt.earlier == 0
                    || queued.is_empty()
                    || ["buildEndedAt", "buildDuration"].iter().any(|key| recorded(&row, key).is_some()) =>
            {
                return Ok(());
            }
            "waiting" | "processing" | "failed" => {}
            status => return Err(format!("Unexpected deployment status \"{status}\"")),
        }

        let mut claim = Claim { deployment: payload::from_document(&row)?, row, is_submitting: false };
        if !self.resource.is_site() && claim.deployment.entrypoint.is_empty() {
            let error = BuildError::user_facing(
                "build_failed",
                "Entrypoint for your Appwrite Function is missing. Please specify it when making deployment or update the entrypoint under your function's \"Settings\" > \"Configuration\" > \"Entrypoint\".",
            );
            return self.fail(error, &claim, None).await;
        }

        let spec = self.spec();
        self.span.set("build.runtime", self.resource.runtime_key());
        self.span.set("build.version", self.resource.version());
        self.span.set("build.cpus", spec.cpus);
        self.span.set("build.memory", spec.memory);

        if !self.claim(&mut claim).await? {
            return self.cancel().await.map(|_| ());
        }
        if claim.deployment.provider_repository_id.is_empty() {
            return Err("Only repository deployments build through this worker".to_owned());
        }

        let credentials = match self.credentials(&claim.deployment.installation_id).await {
            Ok(credentials) => credentials,
            Err(error) => return self.fail(error, &claim, None).await,
        };
        let provider = match vcs::build_adapter(&self.ctx.config, self.ctx.cache.clone(), &credentials).await {
            Ok(provider) => provider,
            Err(err) => {
                if is_vcs_404(&err) && self.resource.installation_id == claim.deployment.installation_id {
                    let _ = self.disconnect_vcs().await;
                }
                return Err(format!("Failed initializing VCS adapter: {err}"));
            }
        };
        self.span.set("timings.setup", (self.started.elapsed().as_secs_f64() * 1000.0).round() / 1000.0);

        let mut commit = Commit {
            provider: &provider,
            hash: claim.deployment.provider_commit_hash.clone(),
            current_owner: String::new(),
            current_name: String::new(),
        };
        if let Err(error) = self.submit(&credentials, &mut commit, &mut claim).await {
            return self.fail(error, &claim, Some(&commit)).await;
        }
        if let Ok(row) = self.read_deployment().await
            && !row.is_empty()
            && sequence_text(&row) == sequence_text(&claim.row)
        {
            self.publish(&row).await;
        }
        Ok(())
    }

    /// Prepares the source and hands the build to `jobs-service`.
    async fn submit(
        &self,
        credentials: &InstallationCredentials,
        commit: &mut Commit<'_>,
        claim: &mut Claim,
    ) -> Result<(), BuildError> {
        // Before a template is pushed into the repository.
        let stages = &self.ctx.stages;
        if let Some(reason) = stages.refusal(self.resource.runtime_key(), Timestamp::now(), &self.resource.collection) {
            return Err(BuildError::user_facing("function_runtime_frozen", reason));
        }

        let root_dir = smart_http::normalize_root_directory(&self.resource.provider_root_directory)
            .map_err(|e| BuildError::user_facing("build_failed", e.to_string()))?;

        (commit.current_owner, commit.current_name) = commit
            .provider
            .owner_and_name(&credentials.provider_installation_id, &claim.deployment.provider_repository_id)
            .await
            .map_err(|e| map_vcs_error(e, &self.resource))?;
        let deployment = &mut claim.deployment;
        if deployment.provider_repository_owner.is_empty() {
            deployment.provider_repository_owner.clone_from(&commit.current_owner);
        }
        if deployment.provider_repository_name.is_empty() {
            deployment.provider_repository_name.clone_from(&commit.current_name);
        }

        // Re-check cancellation right before network/git work.
        if self.is_canceled().await? {
            return Err(BuildError::internal("Deployment canceled."));
        }
        if let Some(template) = self.payload.template.as_ref().filter(|t| t.is_present()) {
            self.push_template(template, &root_dir, commit, claim).await?;
        }
        claim.is_submitting = true;
        let source = self.source(&root_dir, commit, claim).await?;

        // Never carried on the queue: read with the resource.
        let variables = Variables::from_resource(&self.resource_doc).map_err(BuildError::internal)?;
        let runtime = self.ctx.runtime(self.payload, &self.resource).ok_or_else(|| {
            BuildError::user_facing(
                "function_runtime_unsupported",
                format!("Runtime \"{}\" is not supported", self.resource.runtime_key()),
            )
        })?;
        let (build_path, storage) = self
            .ctx
            .storage
            .plan(
                &self.ctx.config,
                &self.project.id,
                &self.resource,
                &claim.deployment.id,
                &runtime.image,
                !matches!(source, BuildSource::Uploaded),
            )
            .await
            .map_err(BuildError::internal)?;

        self.queue(&build_path, claim).await?;
        let deployment = &claim.deployment;

        let build_command = match &self.payload.build_command {
            Some(command) => command.clone(),
            None => payload::build_command(&self.resource, deployment),
        };
        let notice = stages.build_notice(self.resource.runtime_key(), Timestamp::now(), &self.resource.collection);
        let request = BuildJob {
            config: &self.ctx.config,
            signing_key: &self.ctx.signing_key,
            project: self.project,
            resource: &self.resource,
            deployment,
            platform: &self.payload.platform,
            runtime: &runtime,
            spec: self.spec(),
            build_command: &build_command,
            notice: notice.as_deref(),
            scopes: self.payload.scopes.as_deref().unwrap_or(&self.resource.scopes),
            variables: &variables,
            timeout_secs: self.timeout,
            source: &source,
            storage: &storage,
        }
        .request()
        .map_err(|message| BuildError::user_facing("variable_invalid_key", message))?;
        self.ctx.jobs.create(&request).await.map_err(BuildError::internal)
    }

    /// Commits a template to the repository, which is then built from that commit.
    async fn push_template(
        &self,
        template: &TemplatePayload,
        root_dir: &str,
        commit: &mut Commit<'_>,
        claim: &mut Claim,
    ) -> Result<(), BuildError> {
        let deployment = &mut claim.deployment;
        let owner = &deployment.provider_repository_owner;
        let name = &deployment.provider_repository_name;
        let reference = vcs::resolve_template_ref(
            self.ctx.cache.clone(),
            &template.owner_name,
            &template.repository_name,
            &template.reference_type,
            &template.reference_value,
        )
        .await
        .map_err(BuildError::internal)?;
        let files = smart_http::fetch_template_tarball(
            &self.ctx.http_client,
            &template.owner_name,
            &template.repository_name,
            &reference,
            &template.root_directory,
        )
        .await
        .map_err(map_git_error)?;
        let remote =
            commit.provider.smart_http_remote(owner, name).await.map_err(|e| map_vcs_error(e, &self.resource))?;

        let kind = if self.resource.is_site() { "site" } else { "function" };
        let message = format!("Create {} {kind}", self.resource.name);
        commit.hash = smart_http::push_files(
            &self.ctx.http_client,
            &remote,
            &deployment.provider_branch,
            None,
            root_dir,
            &files,
            &message,
            APP_VCS_GITHUB_USERNAME,
            APP_VCS_GITHUB_EMAIL,
        )
        .await
        .map_err(map_git_error)?;
        let url = commit.provider.commit_url(owner, name, &commit.hash);

        let mut updates = Document::empty();
        let _ = updates.set("providerCommitHash", DbValue::from(commit.hash.as_str()));
        let _ = updates.set("providerCommitAuthorUrl", DbValue::from(APP_VCS_GITHUB_URL));
        let _ = updates.set("providerCommitAuthor", DbValue::from(APP_VCS_GITHUB_USERNAME));
        let _ = updates.set("providerCommitMessage", DbValue::from(message.as_str()));
        let _ = updates.set("providerCommitUrl", DbValue::from(url.as_str()));

        deployment.provider_commit_hash.clone_from(&commit.hash);
        deployment.provider_commit_author = APP_VCS_GITHUB_USERNAME.to_owned();
        deployment.provider_commit_author_url = APP_VCS_GITHUB_URL.to_owned();
        deployment.provider_commit_message = message;
        deployment.provider_commit_url = url;

        self.advance(claim, updates).await?;
        self.publish(&claim.row).await;
        Ok(())
    }

    /// Where `jobs-service` gets the source. A provider without archives or clone URLs (Entire) has
    /// its files packed and uploaded from here.
    async fn source(&self, root_dir: &str, commit: &Commit<'_>, claim: &mut Claim) -> Result<BuildSource, BuildError> {
        let deployment = &claim.deployment;
        let provider = commit.provider;
        let owner = &deployment.provider_repository_owner;
        let name = &deployment.provider_repository_name;
        let reference = if commit.hash.is_empty() { &deployment.provider_branch } else { &commit.hash };
        let subdir = self.resource.provider_root_directory.clone();

        if provider.supports_repository_archives() {
            let url = provider
                .repository_presigned_url(owner, name, reference, "tarball")
                .await
                .map_err(|e| map_vcs_error(e, &self.resource))?;
            let headers = provider.repository_presigned_url_headers().into_iter().collect();
            return Ok(BuildSource::ArchiveUrl { url, subdir, headers });
        }
        if provider.supports_repository_clone_url() {
            let url = provider.repository_clone_url(owner, name).await.map_err(|e| map_vcs_error(e, &self.resource))?;
            let headers = provider.repository_clone_headers().into_iter().collect();
            return Ok(BuildSource::GitClone { url, reference: reference.clone(), subdir, headers });
        }

        let ProviderAdapter::Entire(entire) = provider else {
            return Err(BuildError::internal("Unexpected provider without archive or clone URL"));
        };
        let archive =
            entire::pack_repository_tar_gz(entire, owner, name, reference, root_dir).await.map_err(|e| match e {
                // As when a clone of the owner's repository fails.
                GitError::Remote(message) => BuildError::user_facing("build_failed", message),
                e => map_git_error(e),
            })?;
        let (path, size) = self
            .ctx
            .storage
            .upload_source(&self.project.id, &self.resource, &deployment.id, archive)
            .await
            .map_err(BuildError::internal)?;

        let mut updates = Document::empty();
        let _ = updates.set("sourcePath", DbValue::from(path.as_str()));
        let _ = updates.set("sourceSize", DbValue::from(size as i64));
        let _ = updates.set("totalSize", DbValue::from(size as i64));
        let _ = updates.set("sourceChunksTotal", DbValue::from(1i64));
        let _ = updates.set("sourceChunksUploaded", DbValue::from(1i64));
        self.advance(claim, updates).await?;
        Ok(BuildSource::Uploaded)
    }

    /// `Deployments::submit()`: processing -> waiting, while this worker holds it, with this build's
    /// results cleared and its path declared for the build's callbacks.
    async fn queue(&self, build_path: &str, claim: &mut Claim) -> Result<(), BuildError> {
        claim.deployment.provider_root_directory.clone_from(&self.resource.provider_root_directory);
        let mut updates = Document::empty();
        let _ = updates.set("status", DbValue::from("waiting"));
        let _ = updates.set("buildPath", DbValue::from(build_path));
        let _ = updates.set("providerRootDirectory", DbValue::from(self.resource.provider_root_directory.as_str()));
        // Build time is billed from here, so setup and source download count.
        let _ = updates.set("buildStartedAt", DbValue::from(now_iso().as_str()));
        let _ = updates.set("buildDuration", DbValue::Null);
        let _ = updates.set("buildEndedAt", DbValue::Null);
        let _ = updates.set("adapter", DbValue::from(""));
        self.advance(claim, updates).await?;

        // Claiming activation takes it away from the other pending deployments, so a cancel landing
        // meanwhile would leave nothing able to go live: hand the claim back to exactly the
        // deployments it was taken from. With or without a claim, submit nothing: the cancel had no
        // job to delete yet.
        let deactivated = self.deactivate_others(&claim.deployment).await?;
        if self.is_canceled().await? {
            for id in &deactivated {
                self.set_activate(id, true).await?;
            }
            return Err(BuildError::internal("Deployment canceled."));
        }
        Ok(())
    }

    /// Marks the deployment failed, tells the provider when there is a commit to report on, and
    /// meters the build. A failure its owner cannot act on is returned, for the queue to retry; its end, its
    /// duration and its usage are left to the last delivery.
    async fn fail(&self, error: BuildError, claim: &Claim, commit: Option<&Commit<'_>>) -> Result<(), String> {
        let is_user_facing = error.is_user_facing();
        let is_final = is_user_facing || self.attempt.is_final;
        let build_duration = self.started.elapsed().as_secs_f64().ceil() as i64;
        let held = &claim.row;

        let existing = self
            .read_deployment()
            .await
            .map_err(|e| format!("Failed reading the deployment to fail for \"{}\": {e}", error.message()))?;
        if existing.is_empty() || sequence_text(&existing) != sequence_text(held) {
            return Err(error.message().to_owned());
        }
        if existing.string("status").as_deref() == Some("canceled") {
            // Only the worker that held this attempt accounts for its duration.
            if ["buildStartedAt", "buildPath"].iter().all(|key| recorded(&existing, key) == recorded(held, key)) {
                let canceled = self.cancel().await?;
                self.meter(&canceled).await;
            }
            return Ok(());
        }

        if let BuildError::UserFacing { error_type, message } = &error {
            self.span.set("build.exception.type", error_type.as_str());
            self.span.set("build.exception.message", message.as_str());
        }
        let message = if is_user_facing {
            error.message()
        } else {
            "An internal error occurred while building. Please try again, and contact support if the problem persists."
        };
        let logs = if claim.is_submitting {
            format!("\n{message}\n")
        } else {
            format_failure_logs(&existing.string("buildLogs").unwrap_or_default(), message)
        };
        let mut updates = Document::empty();
        let _ = updates.set("status", DbValue::from("failed"));
        let _ = updates.set("buildLogs", DbValue::from(logs.as_str()));
        let ended_at = if is_final { DbValue::from(now_iso().as_str()) } else { DbValue::Null };
        let _ = updates.set("buildEndedAt", ended_at);
        let duration = if is_final { DbValue::from(build_duration) } else { DbValue::Null };
        let _ = updates.set("buildDuration", duration);

        // Jobs may be finishing the same build. Without the lock the row still decides who was first, and a
        // refused build must not be left waiting.
        let changed = match self.locked(self.transition(held, updates.clone())).await {
            Ok(changed) => changed,
            Err(_) => self.transition(held, updates).await,
        };
        let Some(updated) = changed.map_err(|e| format!("Failed recording \"{}\": {e}", error.message()))? else {
            return Ok(());
        };

        self.span.set("deployment.status", "failed");
        if is_final {
            self.span.set("build.duration", build_duration);
        }
        let _ = self.update_latest_deployment().await;
        self.publish(&updated).await;

        if let Some(commit) = commit
            && let Err(error) = self.report(commit, &updated, build_duration).await
        {
            self.span.set("build.error.secondary.stage", "git_action");
            self.span.set("build.error.secondary.status", "failed");
            self.span.set("build.error.secondary.message", error.as_str());

            let logs = truncate_build_logs(&format!(
                "{}\x1b[90m[{}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[33m Git action failed. Deployment will continue. \x1b[0m\n",
                updated.string("buildLogs").unwrap_or_default(),
                now_hms(),
            ));
            let mut updates = Document::empty();
            let _ = updates.set("buildLogs", DbValue::from(logs.as_str()));
            if let Ok(updated) = self.update_deployment(updates).await {
                self.publish(&updated).await;
            }
        }

        if is_final {
            self.meter(&updated).await;
        }
        if is_user_facing { Ok(()) } else { Err(error.message().to_owned()) }
    }

    /// Meters a build that ended here. The Jobs worker meters every build it finishes.
    async fn meter(&self, deployment: &Document) {
        let integer = |key: &str| match deployment.get(key) {
            Some(DbValue::Int(n)) => *n,
            _ => 0,
        };
        let usage = usage::build_usage_payload(
            self.project,
            &self.resource,
            self.spec(),
            deployment.string("status").as_deref() == Some("failed"),
            &deployment.string("buildStartedAt").unwrap_or_default(),
            integer("buildDuration"),
            integer("buildSize"),
        );
        let _ = self.ctx.usage_publisher.publish(&self.ctx.config.queue.usage_name, &usage).await;
    }

    /// Reports the failure to the provider (`GitAction`).
    async fn report(&self, commit: &Commit<'_>, deployment: &Document, build_duration: i64) -> Result<(), String> {
        git_action::report_failure(FailedDeployment {
            vcs: commit.provider,
            db_for_platform: &self.db_for_platform,
            config: &self.ctx.config,
            platform: &self.payload.platform,
            project: self.project,
            resource: &self.resource,
            deployment: &payload::from_document(deployment)?,
            commit_hash: &commit.hash,
            owner: &commit.current_owner,
            repository_name: &commit.current_name,
            build_duration,
        })
        .await
    }

    /// Ends a deployment its owner canceled.
    async fn cancel(&self) -> Result<Document, String> {
        let _ = self.update_latest_deployment().await;
        self.span.set("deployment.status", "canceled");
        let mut attempts = 0;
        let line = format!(
            "\x1b[90m[{}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[33m Build has been canceled. \x1b[0m\n",
            now_hms()
        );
        let updated = loop {
            let deployment =
                self.read_deployment().await.map_err(|e| format!("Failed reading canceled deployment: {e}"))?;
            let mut logs = deployment.string("buildLogs").unwrap_or_default();
            // An attempt whose commit result is unknown may have added the line already.
            if attempts == 0 || !logs.contains(&line) {
                logs.push_str(&line);
            }
            let mut updates = Document::empty();
            let _ = updates.set("buildLogs", DbValue::from(truncate_build_logs(&logs).as_str()));
            match self.update_deployment(updates).await {
                Ok(updated) => break updated,
                Err(err) => {
                    attempts += 1;
                    if attempts >= 5 {
                        return Err(format!("Failed finalizing canceled deployment: {err}"));
                    }
                }
            }
        };
        self.publish(&updated).await;
        Ok(updated)
    }

    /// Takes the deployment for this worker, as `processing`. False when it was canceled.
    async fn claim(&self, claim: &mut Claim) -> Result<bool, String> {
        let mut updates = Document::empty();
        let _ = updates.set("buildStartedAt", DbValue::from(self.started_at.as_str()));
        let _ = updates.set("status", DbValue::from("processing"));
        let take = self.transition(&claim.row, updates);
        let taken = if claim.row.string("status").as_deref() == Some("failed") {
            // A callback of the failed attempt's job may be finishing it.
            match self.locked(take).await {
                Ok(taken) => taken,
                Err(error) => {
                    if self.attempt.is_final {
                        self.close(&claim.row).await?;
                    }
                    return Err(error);
                }
            }
        } else {
            take.await
        };
        let taken = taken.map_err(|e| format!("Failed transitioning deployment to processing: {e}"))?;
        let Some(row) = taken else {
            return if self.is_canceled().await.map_err(|e| e.message().to_owned())? {
                Ok(false)
            } else {
                Err(CLAIM_CHANGED.to_owned())
            };
        };

        claim.deployment = payload::from_document(&row)?;
        claim.row = row;
        let _ = self.update_latest_deployment().await;
        self.span.set("deployment.status", "processing");
        self.publish(&claim.row).await;
        Ok(true)
    }

    /// Ends a failure that no further delivery will try again. Nothing was built during this one.
    async fn close(&self, failed: &Document) -> Result<(), String> {
        let mut updates = Document::empty();
        let _ = updates.set("buildEndedAt", DbValue::from(now_iso().as_str()));
        let _ = updates.set("buildDuration", DbValue::from(0i64));
        let closed = self.transition(failed, updates).await.map_err(|e| format!("Failed ending deployment: {e}"))?;
        if let Some(closed) = closed {
            self.span.set("deployment.status", "failed");
            self.span.set("build.duration", 0);
            self.publish(&closed).await;
            self.meter(&closed).await;
        }
        Ok(())
    }

    /// Runs `section` under the lock the Jobs worker takes for the deployment's callbacks. An error means that
    /// it did not run: a lock that could not be given back expires by itself.
    async fn locked<T: Send>(&self, section: impl Future<Output = T> + Send) -> Result<T, String> {
        let key = format!("jobs-deployment:{}:{}", self.project.sequence, self.payload.deployment.id);
        let mut result = None;
        let held = self.ctx.lock.with_key(&key, LOCK_TTL, LOCK_WAIT, async { result = Some(section.await) }).await;
        if let Err(error) = &held {
            self.span.set("build.lock.error", error.to_string());
        }
        result.ok_or_else(|| match held {
            Err(error) => format!("Failed locking deployment: {error}"),
            Ok(_) => "The deployment is still locked by another worker".to_owned(),
        })
    }

    /// `Deployments::transitionBuild()`: applies `changes` while the row is still the one in `held`, and returns
    /// it changed, or `None` when another worker, a callback or a cancellation got there first.
    async fn transition(&self, held: &Document, changes: Document) -> Result<Option<Document>, DbError> {
        let (db, id) = (&self.db_for_project, self.payload.deployment.id.as_str());
        db.with_transaction(|| {
            let changes = changes.clone();
            async move {
                let row = db.get_document("deployments", id, Vec::new(), true).await?;
                let is_held = !row.is_empty()
                    && sequence_text(&row) == sequence_text(held)
                    && ["status", "buildStartedAt", "buildPath", "buildEndedAt", "buildDuration"]
                        .iter()
                        .all(|key| recorded(&row, key) == recorded(held, key));
                if !is_held {
                    return Ok(None);
                }
                db.update_document("deployments", id, changes).await.map(Some)
            }
        })
        .await
    }

    /// Writes `changes` to the deployment this worker holds.
    async fn advance(&self, claim: &mut Claim, changes: Document) -> Result<(), BuildError> {
        let row = self
            .transition(&claim.row, changes)
            .await
            .map_err(|e| BuildError::internal(format!("Failed updating deployment: {e}")))?;
        claim.row = row.ok_or_else(|| BuildError::internal(CLAIM_CHANGED))?;
        Ok(())
    }

    async fn credentials(&self, installation_id: &str) -> Result<InstallationCredentials, BuildError> {
        // App-auth providers (GitHub, Origin, Entire) need no read when the message carries the
        // installation.
        if let Some(installation) = &self.payload.installation
            && InstallationCredentials::is_app_auth_provider(&installation.provider)
            && !installation.provider_installation_id.is_empty()
        {
            return Ok(InstallationCredentials {
                provider: installation.provider.clone(),
                provider_installation_id: installation.provider_installation_id.clone(),
                personal_access_token: String::new(),
                personal_refresh_token: String::new(),
            });
        }

        // OAuth providers (GitLab, Bitbucket, Gitea) read theirs, so that their tokens never travel
        // over the queue.
        let document = self
            .db_for_platform
            .get_document("installations", installation_id, Vec::new(), false)
            .await
            .map_err(|e| BuildError::internal(format!("Failed loading installation '{installation_id}': {e}")))?;
        if document.is_empty() {
            return Err(BuildError::user_facing("installation_not_found", "Installation not found"));
        }
        Ok(InstallationCredentials {
            provider: document.string("provider").unwrap_or_default(),
            provider_installation_id: document.string("providerInstallationId").unwrap_or_default(),
            personal_access_token: document.string("personalAccessToken").unwrap_or_default(),
            personal_refresh_token: document.string("personalRefreshToken").unwrap_or_default(),
        })
    }

    fn spec(&self) -> SpecInfo {
        self.payload.spec.unwrap_or_else(|| SpecInfo::from_slug(&self.resource.build_specification))
    }

    async fn publish(&self, deployment: &Document) {
        let id = &self.payload.deployment.id;
        let deployment = document_json(deployment);
        self.ctx.realtime.publish_deployment_update(self.project, &self.resource, id, &deployment).await;
    }

    async fn read_deployment(&self) -> Result<Document, DbError> {
        self.db_for_project.get_document("deployments", &self.payload.deployment.id, Vec::new(), false).await
    }

    async fn update_deployment(&self, updates: Document) -> Result<Document, DbError> {
        self.db_for_project.update_document("deployments", &self.payload.deployment.id, updates).await
    }

    async fn is_canceled(&self) -> Result<bool, BuildError> {
        let document = self
            .read_deployment()
            .await
            .map_err(|e| BuildError::internal(format!("Failed checking deployment status: {e}")))?;
        Ok(document.string("status").as_deref() == Some("canceled"))
    }

    /// `Deployments::deactivateOthers()`: takes activation from the resource's other deployments
    /// and returns the ids it took it from.
    async fn deactivate_others(&self, deployment: &DeploymentPayload) -> Result<Vec<String>, BuildError> {
        if !deployment.activate {
            return Ok(Vec::new());
        }
        let queries = vec![
            Query::equal("activate", [true]),
            Query::equal("resourceId", [self.resource.id.as_str()]),
            Query::equal("resourceType", [self.resource.collection.as_str()]),
            Query::not_equal("$id", deployment.id.as_str()),
        ];
        let others = self
            .db_for_project
            .find("deployments", queries, PermissionType::Read)
            .await
            .map_err(|e| BuildError::internal(format!("Failed finding active deployments: {e}")))?;
        let mut deactivated = Vec::with_capacity(others.len());
        for other in others {
            self.set_activate(other.id(), false).await?;
            deactivated.push(other.id().to_owned());
        }
        Ok(deactivated)
    }

    async fn set_activate(&self, deployment_id: &str, activate: bool) -> Result<(), BuildError> {
        let mut updates = Document::empty();
        let _ = updates.set("activate", DbValue::from(activate));
        self.db_for_project
            .update_document("deployments", deployment_id, updates)
            .await
            .map(|_| ())
            .map_err(|e| BuildError::internal(format!("Failed updating deployment '{deployment_id}': {e}")))
    }

    /// Detaches the resource from a repository its installation no longer reaches.
    async fn disconnect_vcs(&self) -> Result<(), DbError> {
        let resource = &self.resource;
        if !resource.repository_id.is_empty() {
            let _ = self.db_for_platform.delete_document("repositories", &resource.repository_id).await;
        }
        let mut updates = Document::empty();
        let _ = updates.set("installationId", DbValue::from(""));
        let _ = updates.set("installationInternalId", DbValue::from(""));
        let _ = updates.set("providerRepositoryId", DbValue::from(""));
        let _ = updates.set("providerBranch", DbValue::from(""));
        let _ = updates.set("providerSilentMode", DbValue::from(false));
        let _ = updates.set("providerRootDirectory", DbValue::from(""));
        let _ = updates.set("repositoryId", DbValue::from(""));
        let _ = updates.set("repositoryInternalId", DbValue::from(""));
        let _ = self.db_for_project.update_document(&resource.collection, &resource.id, updates).await?;
        Ok(())
    }

    /// Copies the newest deployment's status onto the resource, for lists.
    async fn update_latest_deployment(&self) -> Result<(), DbError> {
        let resource = &self.resource;
        let latest = self
            .db_for_project
            .find_one(
                "deployments",
                vec![
                    Query::equal("resourceType", [resource.collection.as_str()]),
                    Query::equal("resourceInternalId", [resource.sequence.as_str()]),
                    Query::order_desc("$createdAt", None),
                ],
            )
            .await?;

        let mut updates = Document::empty();
        if latest.is_empty() {
            let _ = updates.set("latestDeploymentCreatedAt", DbValue::from(""));
            let _ = updates.set("latestDeploymentInternalId", DbValue::from(""));
            let _ = updates.set("latestDeploymentId", DbValue::from(""));
            let _ = updates.set("latestDeploymentStatus", DbValue::from(""));
        } else {
            let _ = updates.set(
                "latestDeploymentCreatedAt",
                DbValue::from(latest.string("$createdAt").unwrap_or_default().as_str()),
            );
            let seq = match latest.sequence() {
                Some(DbValue::Int(n)) => n.to_string(),
                Some(DbValue::Str(s)) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                _ => String::new(),
            };
            let _ = updates.set("latestDeploymentInternalId", DbValue::from(seq.as_str()));
            let _ = updates.set("latestDeploymentId", DbValue::from(latest.id()));
            let _ = updates
                .set("latestDeploymentStatus", DbValue::from(latest.string("status").unwrap_or_default().as_str()));
        }
        let _ = self.db_for_project.update_document(&resource.collection, &resource.id, updates).await?;
        Ok(())
    }
}

/// An attribute that has a value.
fn recorded<'a>(row: &'a Document, key: &str) -> Option<&'a DbValue> {
    row.get(key).filter(|value| !matches!(value, DbValue::Null))
}

fn to_core_project(p: &ProjectPayload) -> CoreProject {
    CoreProject {
        id: p.id.clone(),
        sequence: p.sequence.clone(),
        name: p.name.clone(),
        database: p.database.clone(),
        region: p.region.clone(),
        team_id: (!p.team_id.is_empty()).then(|| p.team_id.clone()),
        team_internal_id: p.team_internal_id.clone(),
        parent_internal_id: None,
        permissions: Vec::new(),
        created_at: None,
        accessed_at: None,
        services: JsonValue::Null,
        apis: JsonValue::Null,
        auths: JsonValue::Null,
        onboarding: None,
        keys: Vec::new(),
        platforms: Vec::new(),
        webhooks: Vec::new(),
        oauth_providers: JsonValue::Null,
        url: String::new(),
        auth_whitelist_emails: Vec::new(),
        auth_whitelist_ips: Vec::new(),
        smtp: JsonValue::Null,
        templates: JsonValue::Null,
        smtp_base_template: None,
        document: Document::empty(),
    }
}

fn now_iso() -> String {
    datetime::format_tz(Some(&datetime::now())).unwrap_or_default()
}

fn now_hms() -> String {
    let now = datetime::now();
    now.get(11..19).unwrap_or(&now).to_owned()
}

fn is_vcs_404(err: &VcsError) -> bool {
    matches!(err, VcsError::OwnerNotFound(_) | VcsError::RepositoryNotFound(_)) || err.to_string().contains("404")
}

fn map_git_error(err: GitError) -> BuildError {
    match err {
        GitError::InvalidPath(msg) => BuildError::user_facing("build_failed", msg),
        GitError::Remote(msg) | GitError::Corrupt(msg) => BuildError::internal(msg),
    }
}

fn map_vcs_error(err: VcsError, resource: &ResourcePayload) -> BuildError {
    let kind = if resource.is_site() { "site" } else { "function" };
    match err {
        VcsError::RepositoryNotFound(_) => BuildError::user_facing(
            "build_failed",
            format!(
                "The repository is no longer available to the Git installation this {kind} deploys from. Reconnect the repository in the {kind}'s Git settings."
            ),
        ),
        other => BuildError::internal(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_log_formatting_adds_red_strips_separators_and_truncates() {
        let formatted =
            format_failure_logs("step 1", "{APPWRITE_DETECTION_SEPARATOR_START}boom{APPWRITE_DETECTION_SEPARATOR_END}");
        assert_eq!(formatted, "step 1\n\x1b[31mboom");

        let already_colored = format_failure_logs("", "\x1b[33mwarn");
        assert_eq!(already_colored, "\x1b[33mwarn");

        let huge = "a".repeat(APP_LOG_LENGTH_LIMIT + 500);
        let truncated = truncate_build_logs(&huge);
        assert!(truncated.starts_with("[WARNING] Logs truncated."));
        assert!(truncated.len() <= APP_LOG_LENGTH_LIMIT);
    }
}
