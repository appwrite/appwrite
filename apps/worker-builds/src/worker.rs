//! Core `worker-builds` state machine (`Appwrite\Platform\Modules\Functions\Workers\Builds`).
//!
//! Handles the two flows that reach `v1-builds`:
//! 1. **Template-into-repo pushes**: pure-Rust download from `codeload.github.com` + pure-Rust
//!    Git Smart HTTP tree merge & packfile push, then submission to OpenRuntimes `jobs-service`.
//! 2. **Entire VCS builds**: pure-Rust HTTP tree/raw download into a flat `.tar.gz` uploaded to
//!    `utopia-storage`, then submission to OpenRuntimes `jobs-service`.

use std::sync::Arc;
use std::time::Instant;

use appwrite_core::database::Databases;
use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project::Project as CoreProject;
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
use crate::git_action;
use crate::jobs::{self, BuildSource, JobsClient};
use crate::payload::{
    self, BuildPayload, DeploymentPayload, ProjectPayload, ResourcePayload, RuntimeInfo, SpecInfo, Variables,
    document_json,
};
use crate::realtime::RealtimePublisher;
use crate::smart_http::{self, GitError};
use crate::storage;
use crate::usage;
use crate::vcs::{self, InstallationCredentials, ProviderAdapter};

const APP_VCS_GITHUB_USERNAME: &str = "Appwrite";
const APP_VCS_GITHUB_EMAIL: &str = "team@appwrite.io";
const APP_VCS_GITHUB_URL: &str = "https://github.com/TeamAppwrite";
const APP_LOG_LENGTH_LIMIT: usize = 1_000_000;
const DETECTION_SEP_START: &str = "{APPWRITE_DETECTION_SEPARATOR_START}";
const DETECTION_SEP_END: &str = "{APPWRITE_DETECTION_SEPARATOR_END}";

/// Classifies build failures into user-facing (acked on queue, shown in `buildLogs`) vs.
/// internal (masked in `buildLogs`, returned to queue for retry / dead-letter).
#[derive(Debug)]
pub enum BuildError {
    /// User-actionable failure (`BuildException` / `AppwriteException` code < 500).
    UserFacing { error_type: String, message: String },
    /// The deployment was canceled while it was being worked on: nothing more to do.
    Canceled,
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
            Self::Canceled => "Build has been canceled.",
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

/// Shared worker services across concurrent build tasks.
pub struct BuildsContext {
    pub config: Config,
    pub databases: Arc<Databases>,
    pub cache: Arc<Cache>,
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
    pub async fn process(&self, payload: BuildPayload, span: &Span) -> Result<(), String> {
        if payload.r#type != "deployment" && payload.r#type != "retry" {
            return Err(format!("Invalid build type \"{}\"", payload.r#type));
        }

        let project = &payload.project;
        let deployment_id = payload.deployment.id.as_str();
        let timeout = payload.timeout.unwrap_or(self.config.build_timeout);

        let resource_key = payload.resource.resource_key()?;
        span.set("build.type", payload.r#type.as_str());
        span.set("project.id", project.id.as_str());
        span.set("resource.id", payload.resource.id.as_str());
        span.set("resource.type", payload.resource.collection.as_str());
        span.set(resource_key, payload.resource.id.as_str());
        span.set("deployment.id", deployment_id);
        span.set("build.timeout", timeout);

        let db_for_platform = self
            .databases
            .platform(Databases::unchecked())
            .map_err(|e| format!("Failed opening platform database: {e}"))?;
        let db_for_project = self
            .databases
            .project(&to_core_project(project), Databases::unchecked())
            .map_err(|e| format!("Failed opening project database: {e}"))?;

        // The message may have waited: build the function or site, its variables and the deployment
        // as they are now.
        let resource_doc = db_for_project
            .get_document(&payload.resource.collection, &payload.resource.id, Vec::new(), false)
            .await
            .map_err(|e| format!("Failed reading resource '{}': {e}", payload.resource.id))?;
        if resource_doc.is_empty() {
            return Err("Resource not found".to_owned());
        }
        let resource = &ResourcePayload {
            collection: payload.resource.collection.clone(),
            ..payload::from_document(&resource_doc)?
        };
        let deployment = self.load_deployment(&db_for_project, deployment_id).await?;

        let start_time = now_iso();
        let duration_start = Instant::now();
        let phase_start = duration_start;

        if !resource.is_site() && deployment.entrypoint.is_empty() {
            return self
                .handle_early_user_error(
                    &db_for_project,
                    project,
                    resource,
                    &deployment.id,
                    BuildError::user_facing(
                        "build_failed",
                        "Entrypoint for your Appwrite Function is missing. Please specify it when making deployment or update the entrypoint under your function's \"Settings\" > \"Configuration\" > \"Entrypoint\".",
                    ),
                    span,
                    &start_time,
                    duration_start,
                    None,
                    &payload,
                )
                .await;
        }

        let spec = payload.spec.unwrap_or_else(|| SpecInfo::from_slug(&resource.build_specification));
        span.set("build.runtime", resource.runtime_key());
        span.set("build.version", resource.version());
        span.set("build.cpus", spec.cpus);
        span.set("build.memory", spec.memory);

        // Atomic waiting -> processing transition guarded against concurrent cancellation.
        let mut proc_updates = Document::empty();
        let _ = proc_updates.set("buildStartedAt", DbValue::from(start_time.as_str()));
        let _ = proc_updates.set("status", DbValue::from("processing"));

        let updated = update_unless_canceled(&db_for_project, &deployment.id, proc_updates)
            .await
            .map_err(|e| format!("Failed transitioning deployment to processing: {e}"))?;

        if updated == 0 {
            let _ = self.update_latest_deployment(&db_for_project, resource).await;
            self.finalize_canceled_deployment(&db_for_project, project, resource, &deployment.id, span).await?;
            return Ok(());
        }

        let current_doc = db_for_project
            .get_document("deployments", &deployment.id, Vec::new(), false)
            .await
            .map_err(|e| format!("Failed reading deployment '{}': {e}", deployment.id))?;
        let mut deployment: DeploymentPayload = payload::from_document(&current_doc)?;

        let _ = self.update_latest_deployment(&db_for_project, resource).await;
        span.set("deployment.status", "processing");
        self.realtime.publish_deployment_update(project, resource, &deployment.id, &document_json(&current_doc)).await;

        if deployment.provider_repository_id.is_empty() {
            return Err("Only repository deployments build through this worker".to_owned());
        }

        // Load VCS installation: zero DB reads for App-auth providers (GitHub, Origin, Entire)
        // when installation metadata arrived on the enriched BuildMessage!
        let creds = match self
            .resolve_installation_credentials(&db_for_platform, &payload, &deployment.installation_id)
            .await
        {
            Ok(c) => c,
            Err(err) => {
                return self
                    .handle_early_user_error(
                        &db_for_project,
                        project,
                        resource,
                        &deployment.id,
                        err,
                        span,
                        &start_time,
                        duration_start,
                        None,
                        &payload,
                    )
                    .await;
            }
        };

        let provider_adapter = match vcs::build_adapter(&self.config, self.cache.clone(), &creds).await {
            Ok(adapter) => adapter,
            Err(err) => {
                if is_vcs_404(&err) && resource.installation_id == deployment.installation_id {
                    let _ = self.disconnect_vcs(&db_for_project, &db_for_platform, resource).await;
                }
                return Err(format!("Failed initializing VCS adapter: {err}"));
            }
        };

        span.set("timings.setup", (phase_start.elapsed().as_secs_f64() * 1000.0).round() / 1000.0);

        // The repository as the provider names it now, which failures are reported to; the
        // deployment keeps the one it was created from.
        let mut current_repository = (String::new(), String::new());
        let branch_name = deployment.provider_branch.clone();
        let mut commit_hash = deployment.provider_commit_hash.clone();

        // Execute the core git/source work + jobs-service handoff.
        let run_result: Result<(), BuildError> = async {
            // Before a template is pushed into the repository.
            if let Some(reason) = self.stages.refusal(resource.runtime_key(), Timestamp::now(), &resource.collection) {
                return Err(BuildError::user_facing("function_runtime_frozen", reason));
            }

            let root_dir = smart_http::normalize_root_directory(&resource.provider_root_directory)
                .map_err(|e| BuildError::user_facing("build_failed", e.to_string()))?;

            current_repository = provider_adapter
                .repository(&creds.provider_installation_id, &deployment.provider_repository_id)
                .await
                .map_err(|e| map_vcs_error(e, resource))?;
            let or_current = |own: &String, current: &String| if own.is_empty() { current } else { own }.clone();
            let owner = or_current(&deployment.provider_repository_owner, &current_repository.0);
            let repository_name = or_current(&deployment.provider_repository_name, &current_repository.1);

            // Re-check cancellation right before network/git work.
            if self.is_deployment_canceled(&db_for_project, &deployment.id).await? {
                return Err(BuildError::Canceled);
            }

            // Flow 1: Template-into-repository push (pure Rust Smart HTTP, zero `git`/`rsync`!)
            if let Some(template) = payload.template.as_ref().filter(|t| t.is_present()) {
                let resolved_ref = vcs::resolve_template_ref(
                    self.cache.clone(),
                    &template.owner_name,
                    &template.repository_name,
                    &template.reference_type,
                    &template.reference_value,
                )
                .await
                .map_err(BuildError::internal)?;

                let template_files = smart_http::fetch_template_tarball(
                    &self.http_client,
                    &template.owner_name,
                    &template.repository_name,
                    &resolved_ref,
                    &template.root_directory,
                )
                .await
                .map_err(map_git_error)?;

                let remote = provider_adapter
                    .smart_http_remote(&owner, &repository_name)
                    .await
                    .map_err(|e| map_vcs_error(e, resource))?;

                let commit_message =
                    format!("Create {} {}", resource.name, if resource.is_site() { "site" } else { "function" });
                let new_sha = smart_http::push_template_commit(
                    &self.http_client,
                    &remote,
                    &branch_name,
                    &root_dir,
                    &template_files,
                    &commit_message,
                    APP_VCS_GITHUB_USERNAME,
                    APP_VCS_GITHUB_EMAIL,
                )
                .await
                .map_err(map_git_error)?;

                let commit_url = provider_adapter.commit_url(&owner, &repository_name, &new_sha);
                commit_hash = new_sha.clone();
                deployment.provider_commit_hash = new_sha.clone();
                deployment.provider_commit_author = APP_VCS_GITHUB_USERNAME.to_owned();
                deployment.provider_commit_author_url = APP_VCS_GITHUB_URL.to_owned();
                deployment.provider_commit_message = commit_message.clone();
                deployment.provider_commit_url = commit_url.clone();

                let mut commit_doc = Document::empty();
                let _ = commit_doc.set("providerCommitHash", DbValue::from(new_sha.as_str()));
                let _ = commit_doc.set("providerCommitAuthorUrl", DbValue::from(APP_VCS_GITHUB_URL));
                let _ = commit_doc.set("providerCommitAuthor", DbValue::from(APP_VCS_GITHUB_USERNAME));
                let _ = commit_doc.set("providerCommitMessage", DbValue::from(commit_message.as_str()));
                let _ = commit_doc.set("providerCommitUrl", DbValue::from(commit_url.as_str()));

                let updated_dep = db_for_project
                    .update_document("deployments", &deployment.id, commit_doc)
                    .await
                    .map_err(|e| BuildError::internal(format!("Failed saving pushed commit metadata: {e}")))?;

                self.realtime
                    .publish_deployment_update(project, resource, &deployment.id, &document_json(&updated_dep))
                    .await;
            }

            // Determine source handoff to jobs-service.
            let ref_to_build = if !commit_hash.is_empty() { commit_hash.as_str() } else { branch_name.as_str() };

            let source = if provider_adapter.supports_repository_archives() {
                let url = provider_adapter
                    .presigned_archive_url(&owner, &repository_name, ref_to_build)
                    .await
                    .map_err(|e| map_vcs_error(e, resource))?;
                let headers = provider_adapter.presigned_archive_headers();
                BuildSource::ArchiveUrl { url, subdir: resource.provider_root_directory.clone(), headers }
            } else if provider_adapter.supports_repository_clone_url() {
                let url = provider_adapter
                    .clone_url(&owner, &repository_name)
                    .await
                    .map_err(|e| map_vcs_error(e, resource))?;
                let headers = provider_adapter.clone_headers();
                BuildSource::GitClone {
                    url,
                    reference: ref_to_build.to_owned(),
                    subdir: resource.provider_root_directory.clone(),
                    headers,
                }
            } else {
                // Flow 2: Entire — fetch files via HTTP tree/raw API, pack flat .tar.gz, upload.
                let ProviderAdapter::Entire(entire_adapter) = &provider_adapter else {
                    return Err(BuildError::internal("Unexpected provider without archive or clone URL"));
                };
                let tar_gz = entire::pack_repository_tar_gz(
                    entire_adapter.as_ref(),
                    &owner,
                    &repository_name,
                    ref_to_build,
                    &root_dir,
                )
                .await
                .map_err(map_git_error)?;

                let (source_path, source_size) = storage::upload_source_archive(
                    &self.config,
                    &project.id,
                    &resource.collection,
                    &deployment.id,
                    tar_gz,
                )
                .await
                .map_err(BuildError::internal)?;

                let mut src_doc = Document::empty();
                let _ = src_doc.set("sourcePath", DbValue::from(source_path.as_str()));
                let _ = src_doc.set("sourceSize", DbValue::from(source_size as i64));
                let _ = src_doc.set("totalSize", DbValue::from(source_size as i64));
                let _ = src_doc.set("sourceChunksTotal", DbValue::from(1i64));
                let _ = src_doc.set("sourceChunksUploaded", DbValue::from(1i64));
                db_for_project
                    .update_document("deployments", &deployment.id, src_doc)
                    .await
                    .map_err(|e| BuildError::internal(format!("Failed updating uploaded source metadata: {e}")))?;

                BuildSource::Uploaded
            };

            // Never carried on the queue: read with the resource.
            let variables = Variables::from_resource(&resource_doc).map_err(BuildError::internal)?;

            let runtime = self.runtime(&payload, resource).ok_or_else(|| {
                BuildError::user_facing(
                    "function_runtime_unsupported",
                    format!("Runtime \"{}\" is not supported", resource.runtime_key()),
                )
            })?;

            let (build_path, storage_plan) = storage::plan_build_storage(
                &self.config,
                &project.id,
                &resource.collection,
                &resource.id,
                &deployment.id,
                &runtime.image,
                !matches!(source, BuildSource::Uploaded),
            )
            .await
            .map_err(BuildError::internal)?;

            // `Deployments::submit()`: processing -> waiting, unless it was canceled, with this
            // build's results cleared and its path declared for the build's callbacks.
            deployment.provider_root_directory = resource.provider_root_directory.clone();
            let mut queue_doc = Document::empty();
            let _ = queue_doc.set("status", DbValue::from("waiting"));
            let _ = queue_doc.set("buildPath", DbValue::from(build_path.as_str()));
            let _ = queue_doc.set("providerRootDirectory", DbValue::from(deployment.provider_root_directory.as_str()));
            // Build time is billed from here, so setup and source download count.
            let _ = queue_doc.set("buildStartedAt", DbValue::from(now_iso().as_str()));
            let _ = queue_doc.set("buildDuration", DbValue::Null);
            let _ = queue_doc.set("buildEndedAt", DbValue::Null);
            let _ = queue_doc.set("adapter", DbValue::from(""));

            let queued = update_unless_canceled(&db_for_project, &deployment.id, queue_doc)
                .await
                .map_err(|e| BuildError::internal(format!("Failed queuing deployment: {e}")))?;
            if queued == 0 {
                return Err(BuildError::Canceled);
            }

            // Claiming activation takes it away from the other pending deployments, so a cancel
            // landing meanwhile would leave nothing able to go live: hand the claim back to exactly
            // the deployments it was taken from. With or without a claim, submit nothing: the
            // cancel had no job to delete yet.
            let deactivated = self.deactivate_others(&db_for_project, resource, &deployment).await?;
            if self.is_deployment_canceled(&db_for_project, &deployment.id).await? {
                for id in &deactivated {
                    set_activate(&db_for_project, id, true).await?;
                }
                return Err(BuildError::Canceled);
            }

            let build_command =
                payload.build_command.clone().unwrap_or_else(|| payload::build_command(resource, &deployment));
            let scopes = payload.scopes.as_deref().unwrap_or(&resource.scopes);

            let notice = self.stages.build_notice(resource.runtime_key(), Timestamp::now(), &resource.collection);

            let job_req = jobs::build_job_request(
                &self.config,
                &self.signing_key,
                project,
                resource,
                &deployment,
                &payload.platform,
                &runtime,
                spec,
                &build_command,
                notice.as_deref(),
                scopes,
                &variables,
                timeout,
                &source,
                &storage_plan,
            )
            .map_err(|msg| BuildError::user_facing("variable_invalid_key", msg))?;

            self.jobs.create(&job_req).await.map_err(BuildError::internal)?;

            Ok(())
        }
        .await;

        match run_result {
            Ok(()) => Ok(()),
            Err(BuildError::Canceled) => {
                let _ = self.update_latest_deployment(&db_for_project, resource).await;
                self.finalize_canceled_deployment(&db_for_project, project, resource, &deployment.id, span).await?;
                Ok(())
            }
            Err(err) => {
                // Re-check cancellation before writing failure state.
                if self.is_deployment_canceled(&db_for_project, &deployment.id).await.unwrap_or(false) {
                    self.finalize_canceled_deployment(&db_for_project, project, resource, &deployment.id, span).await?;
                    return Ok(());
                }

                self.handle_early_user_error(
                    &db_for_project,
                    project,
                    resource,
                    &deployment.id,
                    err,
                    span,
                    &start_time,
                    duration_start,
                    Some((
                        &provider_adapter,
                        &db_for_platform,
                        &commit_hash,
                        &current_repository.0,
                        &current_repository.1,
                    )),
                    &payload,
                )
                .await
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn handle_early_user_error(
        &self,
        db_for_project: &Database,
        project: &ProjectPayload,
        resource: &ResourcePayload,
        deployment_id: &str,
        error: BuildError,
        span: &Span,
        build_started_at: &str,
        duration_start: Instant,
        git_ctx: Option<(&ProviderAdapter, &Database, &str, &str, &str)>,
        payload: &BuildPayload,
    ) -> Result<(), String> {
        let is_user_facing = error.is_user_facing();
        if let BuildError::UserFacing { ref error_type, ref message } = error {
            span.set("build.exception.type", error_type.as_str());
            span.set("build.exception.message", message.as_str());
        }

        let build_duration = duration_start.elapsed().as_secs_f64().ceil() as i64;
        let existing = db_for_project
            .get_document("deployments", deployment_id, Vec::new(), false)
            .await
            .unwrap_or_else(|_| Document::empty());

        let mut updates = Document::empty();
        let _ = updates.set("buildDuration", DbValue::from(build_duration));

        if existing.string("status").as_deref() != Some("failed") {
            let raw_msg = if is_user_facing {
                error.message()
            } else {
                "An internal error occurred while building. Please try again, and contact support if the problem persists."
            };
            let prev_logs = existing.string("buildLogs").unwrap_or_default();
            let logs = format_failure_logs(&prev_logs, raw_msg);
            let _ = updates.set("buildEndedAt", DbValue::from(now_iso().as_str()));
            let _ = updates.set("status", DbValue::from("failed"));
            let _ = updates.set("buildLogs", DbValue::from(logs.as_str()));
        }

        span.set("deployment.status", "failed");
        span.set("build.duration", build_duration);

        let updated_doc =
            db_for_project.update_document("deployments", deployment_id, updates).await.unwrap_or(existing);

        let _ = self.update_latest_deployment(db_for_project, resource).await;
        self.realtime.publish_deployment_update(project, resource, deployment_id, &document_json(&updated_doc)).await;

        // Best-effort VCS failure reporting (GitAction).
        if let Some((vcs, db_for_platform, commit_hash, owner, repo)) = git_ctx
            && let Err(ga_err) = match payload::from_document(&updated_doc) {
                Ok(deployment) => {
                    git_action::report_failure(
                        vcs,
                        db_for_platform,
                        &self.config,
                        &payload.platform,
                        project,
                        resource,
                        &deployment,
                        commit_hash,
                        owner,
                        repo,
                        build_duration,
                    )
                    .await
                }
                Err(error) => Err(error),
            }
        {
            span.set("build.error.secondary.stage", "git_action");
            span.set("build.error.secondary.status", "failed");
            span.set("build.error.secondary.message", ga_err.as_str());

            let prev_logs = updated_doc.string("buildLogs").unwrap_or_default();
            let date = now_hms();
            let appended = truncate_build_logs(&format!(
                "{prev_logs}\x1b[90m[{date}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[33m Git action failed. Deployment will continue. \x1b[0m\n"
            ));
            let mut log_update = Document::empty();
            let _ = log_update.set("buildLogs", DbValue::from(appended.as_str()));
            if let Ok(doc) = db_for_project.update_document("deployments", deployment_id, log_update).await {
                self.realtime.publish_deployment_update(project, resource, deployment_id, &document_json(&doc)).await;
            }
        }

        // Publish failed build usage ONLY when worker-builds itself marks the build failed.
        let spec = payload.spec.unwrap_or_else(|| SpecInfo::from_slug(&resource.build_specification));
        let build_size = match updated_doc.get("buildSize") {
            Some(DbValue::Int(n)) => *n,
            _ => 0,
        };
        let _ = usage::publish_failed_usage(
            &self.usage_publisher,
            &self.config.queue.usage_name,
            project,
            resource,
            spec,
            build_started_at,
            build_duration,
            build_size,
        )
        .await;

        if is_user_facing { Ok(()) } else { Err(error.message().to_owned()) }
    }

    async fn resolve_installation_credentials(
        &self,
        db_for_platform: &Database,
        payload: &BuildPayload,
        installation_id: &str,
    ) -> Result<InstallationCredentials, BuildError> {
        // Fast path: App-auth providers (GitHub, Origin, Entire) need zero DB reads when
        // installation metadata arrived on the enriched BuildMessage!
        if let Some(inst) = &payload.installation
            && InstallationCredentials::is_app_auth_provider(&inst.provider)
            && !inst.provider_installation_id.is_empty()
        {
            return Ok(InstallationCredentials {
                provider: inst.provider.clone(),
                provider_installation_id: inst.provider_installation_id.clone(),
                personal_access_token: String::new(),
                personal_refresh_token: String::new(),
            });
        }

        // OAuth providers (GitLab, Bitbucket, Gitea) or unenriched payloads fetch from DB so
        // encrypted OAuth tokens never travel over the queue broker.
        let doc = db_for_platform
            .get_document("installations", installation_id, Vec::new(), false)
            .await
            .map_err(|e| BuildError::internal(format!("Failed loading installation '{installation_id}': {e}")))?;
        if doc.is_empty() {
            return Err(BuildError::user_facing("installation_not_found", "Installation not found"));
        }
        Ok(InstallationCredentials {
            provider: doc.string("provider").unwrap_or_default(),
            provider_installation_id: doc.string("providerInstallationId").unwrap_or_default(),
            personal_access_token: doc.string("personalAccessToken").unwrap_or_default(),
            personal_refresh_token: doc.string("personalRefreshToken").unwrap_or_default(),
        })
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

    async fn load_deployment(&self, db: &Database, deployment_id: &str) -> Result<DeploymentPayload, String> {
        let document = db
            .get_document("deployments", deployment_id, Vec::new(), false)
            .await
            .map_err(|e| format!("Failed reading deployment '{deployment_id}': {e}"))?;
        if document.is_empty() {
            return Err("Deployment not found".to_owned());
        }
        payload::from_document(&document)
    }

    /// `Deployments::deactivateOthers()`: takes activation from the resource's other deployments
    /// and returns the ids it took it from.
    async fn deactivate_others(
        &self,
        db: &Database,
        resource: &ResourcePayload,
        deployment: &DeploymentPayload,
    ) -> Result<Vec<String>, BuildError> {
        if !deployment.activate {
            return Ok(Vec::new());
        }
        let others = db
            .find(
                "deployments",
                vec![
                    Query::equal("activate", [true]),
                    Query::equal("resourceId", [resource.id.as_str()]),
                    Query::equal("resourceType", [resource.collection.as_str()]),
                    Query::not_equal("$id", deployment.id.as_str()),
                ],
                PermissionType::Read,
            )
            .await
            .map_err(|e| BuildError::internal(format!("Failed finding active deployments: {e}")))?;
        let mut deactivated = Vec::with_capacity(others.len());
        for other in others {
            set_activate(db, other.id(), false).await?;
            deactivated.push(other.id().to_owned());
        }
        Ok(deactivated)
    }

    async fn is_deployment_canceled(&self, db: &Database, deployment_id: &str) -> Result<bool, BuildError> {
        let doc = db
            .get_document("deployments", deployment_id, Vec::new(), false)
            .await
            .map_err(|e| BuildError::internal(format!("Failed checking deployment status: {e}")))?;
        Ok(doc.string("status").as_deref() == Some("canceled"))
    }

    async fn disconnect_vcs(
        &self,
        db_for_project: &Database,
        db_for_platform: &Database,
        resource: &ResourcePayload,
    ) -> Result<(), DbError> {
        if !resource.repository_id.is_empty() {
            let _ = db_for_platform.delete_document("repositories", &resource.repository_id).await;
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
        let _ = db_for_project.update_document(&resource.collection, &resource.id, updates).await?;
        Ok(())
    }

    async fn update_latest_deployment(
        &self,
        db_for_project: &Database,
        resource: &ResourcePayload,
    ) -> Result<(), DbError> {
        let latest = db_for_project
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
        let _ = db_for_project.update_document(&resource.collection, &resource.id, updates).await?;
        Ok(())
    }

    async fn finalize_canceled_deployment(
        &self,
        db_for_project: &Database,
        project: &ProjectPayload,
        resource: &ResourcePayload,
        deployment_id: &str,
        span: &Span,
    ) -> Result<(), String> {
        span.set("deployment.status", "canceled");
        let mut attempts = 0;
        let line = format!(
            "\x1b[90m[{}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[33m Build has been canceled. \x1b[0m\n",
            now_hms()
        );
        let updated = loop {
            let deployment = db_for_project
                .get_document("deployments", deployment_id, Vec::new(), false)
                .await
                .map_err(|e| format!("Failed reading canceled deployment: {e}"))?;
            let mut logs = deployment.string("buildLogs").unwrap_or_default();
            // An attempt whose commit result is unknown may have added the line already.
            if attempts == 0 || !logs.contains(&line) {
                logs.push_str(&line);
            }
            let logs = truncate_build_logs(&logs);
            let mut updates = Document::empty();
            let _ = updates.set("buildLogs", DbValue::from(logs.as_str()));
            match db_for_project.update_document("deployments", deployment_id, updates).await {
                Ok(doc) => break doc,
                Err(err) => {
                    attempts += 1;
                    if attempts >= 5 {
                        return Err(format!("Failed finalizing canceled deployment: {err}"));
                    }
                }
            }
        };
        self.realtime.publish_deployment_update(project, resource, deployment_id, &document_json(&updated)).await;
        Ok(())
    }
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

/// Updates a deployment unless it was canceled; 0 when it was.
async fn update_unless_canceled(db: &Database, deployment_id: &str, updates: Document) -> Result<i64, DbError> {
    let queries = vec![Query::equal("$id", [deployment_id]), Query::not_equal("status", "canceled")];
    db.update_documents("deployments", updates, queries, 100, None).await
}

async fn set_activate(db: &Database, deployment_id: &str, activate: bool) -> Result<(), BuildError> {
    let mut updates = Document::empty();
    let _ = updates.set("activate", DbValue::from(activate));
    db.update_document("deployments", deployment_id, updates)
        .await
        .map(|_| ())
        .map_err(|e| BuildError::internal(format!("Failed updating deployment '{deployment_id}': {e}")))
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
        GitError::Remote(msg) => BuildError::user_facing("build_failed", msg),
        GitError::Corrupt(msg) => BuildError::internal(msg),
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
