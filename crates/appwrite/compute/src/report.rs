//! `Appwrite\Deployment\GitAction`: tells the Git provider how a deployment ended, by a check on its
//! commit, the deployed resource where the provider shows those, and the pull request's comment.
use std::sync::Arc;

use appwrite_core::Result;
use appwrite_core::config::Config;
use appwrite_core::database::Project;
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::{ActionContext, State};
use utopia_database::{Database, Document, Query, Value};
use utopia_vcs::Git;

use crate::comment::{Build, Comment};
use crate::locks::Lock;
use crate::vcs;

/// What became of a deployment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Processing,
    Ready,
    Failed,
    Canceled,
    Deleted,
}

impl Outcome {
    fn status(self) -> &'static str {
        match self {
            Self::Processing => "processing",
            Self::Ready => "ready",
            Self::Failed => "failed",
            Self::Canceled => "canceled",
            Self::Deleted => "deleted",
        }
    }

    fn state(self) -> &'static str {
        match self {
            Self::Processing => "pending",
            Self::Ready => "success",
            Self::Failed => "failure",
            Self::Canceled => "cancelled",
            Self::Deleted => "inactive",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Processing => "Building...",
            Self::Ready => "Build succeeded.",
            Self::Failed => "Build failed.",
            Self::Canceled => "Build canceled.",
            Self::Deleted => "deleted",
        }
    }
}

/// Whether the provider has a commit or a comment that shows the deployment.
pub fn is_shown(deployment: &Document) -> bool {
    ["providerCommitHash", "providerCommentId"].iter().any(|key| !deployment.string_or_empty(key).is_empty())
}

/// Reports `deployment` of `resource`, a document of `collection`, through the installation it is
/// linked to. Best effort: what a provider refuses is logged.
pub async fn send(
    context: &ActionContext<'_>,
    db: &Database,
    outcome: Outcome,
    collection: &'static str,
    resource: &Document,
    deployment: &Document,
    installation: &Document,
) {
    if !is_shown(deployment)
        || installation.string_or_empty("providerInstallationId").is_empty()
        || resource.boolean("providerSilentMode").unwrap_or(false)
    {
        return;
    }
    let platform = context.platform_db();
    let report = Report { config: context.config(), project: context.project(), collection, resource, deployment };
    let result = match platform {
        Ok(platform) => report.send(db, &platform, context.cache(), outcome, installation).await,
        Err(error) => Err(error.to_string()),
    };
    report.log(outcome, result);
}

/// A provider report of a background build. Reads its installation from the platform database.
pub async fn report_build(
    state: &State,
    platform: &Database,
    project: &Project,
    outcome: Outcome,
    collection: &'static str,
    resource: &Document,
    deployment: &Document,
) {
    if !is_shown(deployment) || resource.is_empty() || resource.boolean("providerSilentMode") == Some(true) {
        return;
    }
    let report = Report { config: &state.config, project, collection, resource, deployment };
    let result = async {
        let installation = platform
            .get_document("installations", &resource.string_or_empty("installationId"), Vec::new(), false)
            .await
            .map_err(|error| error.to_string())?;
        if installation.string_or_empty("providerInstallationId").is_empty() {
            return Ok(());
        }
        // Build outcomes do not require a query on the deployments collection.
        report.send(platform, platform, state.cache.clone(), outcome, &installation).await
    }
    .await;
    report.log(outcome, result);
}

struct Report<'a> {
    config: &'a Config,
    project: &'a Project,
    collection: &'static str,
    resource: &'a Document,
    deployment: &'a Document,
}

impl Report<'_> {
    fn log(&self, outcome: Outcome, result: Result<(), String>) {
        if let Err(error) = result {
            tracing::warn!(
                deployment = self.deployment.id(),
                ?outcome,
                error,
                "a deployment was not reported to its provider"
            );
        }
    }

    async fn send(
        &self,
        db: &Database,
        platform: &Database,
        cache: Arc<utopia_cache::Cache>,
        outcome: Outcome,
        installation: &Document,
    ) -> Result<(), String> {
        if outcome == Outcome::Deleted && self.is_deployed_again(db).await? {
            return Ok(());
        }
        let adapter = vcs::adapter_for(self.config, cache, installation).await.map_err(|error| error.to_string())?;
        if outcome == Outcome::Deleted {
            return self.deployment(adapter.as_ref(), outcome.state(), "").await;
        }
        let preview = self.preview(platform).await?;
        self.check(adapter.as_ref(), outcome, &preview).await?;
        self.deployment(adapter.as_ref(), outcome.state(), &preview).await?;
        self.comment(adapter.as_ref(), platform, outcome, preview).await
    }

    async fn is_deployed_again(&self, db: &Database) -> Result<bool, String> {
        let queries = vec![
            Query::equal("resourceInternalId", [self.text("resourceInternalId")]),
            Query::equal("resourceType", [self.text("resourceType")]),
            Query::equal("providerCommitHash", [self.text("providerCommitHash")]),
        ];
        Ok(!db.find_one("deployments", queries).await.map_err(|error| error.to_string())?.is_empty())
    }

    /// An attribute of the deployment.
    fn text(&self, key: &str) -> String {
        self.deployment.string_or_empty(key)
    }

    fn is_site(&self) -> bool {
        self.collection == "sites"
    }

    fn kind(&self) -> &'static str {
        if self.is_site() { "site" } else { "function" }
    }

    /// What a check or a deployment is known by: names can repeat.
    fn key(&self) -> String {
        format!("{}/{}/{}", self.project.id, self.collection, self.resource.id())
    }

    /// The deployment in the console.
    fn url(&self) -> String {
        let console = self.config.platform["consoleUrl"].as_str().unwrap_or_default();
        let (project, resource) = (&self.project.id, self.resource.id());
        format!("{console}/projects/{project}/{}/{resource}/deployments/{}", self.collection, self.deployment.id())
    }

    /// The address of the deployment itself, empty for one that has none.
    async fn preview(&self, platform: &Database) -> Result<String, String> {
        if !self.is_site() {
            return Ok(String::new());
        }
        let queries = vec![
            Query::equal("projectInternalId", [self.project.sequence.as_str()]),
            Query::equal("type", ["deployment"]),
            Query::equal("deploymentInternalId", [sequence_text(self.deployment)]),
        ];
        let rule = platform.find_one("rules", queries).await.map_err(|error| error.to_string())?;
        if rule.is_empty() {
            return Ok(String::new());
        }
        Ok(format!("{}://{}", self.config.preview_scheme, rule.string_or_empty("domain")))
    }

    /// Whether the commit shows the state of its deployments.
    fn has_status(&self) -> bool {
        !self.text("providerCommitHash").is_empty() && self.resource.boolean("providerStatuses").unwrap_or(true)
    }

    async fn check(&self, adapter: &dyn Git, outcome: Outcome, preview: &str) -> Result<(), String> {
        if !self.has_status() {
            return Ok(());
        }
        let (project, name) = (self.project, self.resource.string_or_empty("name"));
        let (commit, branch) = (self.text("providerCommitHash"), self.text("providerBranch"));
        let message = self.text("providerCommitMessage");
        let message = message.split('\n').next().unwrap_or_default().trim();
        let url = self.url();
        let title = if self.is_site() { "Site" } else { "Function" };

        let mut lines = vec![
            format!("{title} {name} in project {}", project.name),
            format!("Deployment {}: {url}", self.deployment.id()),
        ];
        let mut line = format!("Commit {}", commit.get(..7).unwrap_or(&commit));
        if !branch.is_empty() {
            line.push_str(&format!(" on {branch}"));
        }
        if !message.is_empty() {
            line.push_str(&format!(": {message}"));
        }
        lines.push(line);
        if let Some(Value::Int(duration @ 1..)) = self.deployment.get("buildDuration") {
            let phrase = match outcome {
                Outcome::Ready => "Built in",
                Outcome::Failed => "Failed after",
                Outcome::Canceled => "Canceled after",
                _ => "Running for",
            };
            lines.push(format!("{phrase} {duration}s"));
        }
        if !preview.is_empty() {
            lines.push(format!("Preview: {preview}"));
        }

        adapter
            .update_check(
                &self.text("providerRepositoryOwner"),
                &self.text("providerRepositoryName"),
                &commit,
                outcome.state(),
                &name,
                outcome.title(),
                &format!("- {}", lines.join("\n- ")),
                &url,
                &project.name,
                &self.key(),
                &project.id,
            )
            .await
            .map_err(|error| error.to_string())
    }

    async fn deployment(&self, adapter: &dyn Git, state: &str, preview: &str) -> Result<(), String> {
        if !self.has_status() {
            return Ok(());
        }
        let project = self.project;
        // The build of a production branch is the one that goes live.
        let is_production = self.deployment.boolean("activate").unwrap_or(false);
        adapter
            .update_deployment(
                &self.text("providerRepositoryOwner"),
                &self.text("providerRepositoryName"),
                &self.text("providerCommitHash"),
                &self.key(),
                &self.resource.string_or_empty("name"),
                state,
                if is_production { "production" } else { "preview" },
                preview,
                &self.url(),
                self.kind(),
                &project.id,
                &project.name,
            )
            .await
            .map_err(|error| error.to_string())
    }

    /// Rewrites the comment of the pull request, also when comments were switched off since. The
    /// builds of one pull request share it, so it is changed under a lock document.
    async fn comment(
        &self,
        adapter: &dyn Git,
        platform: &Database,
        outcome: Outcome,
        preview: String,
    ) -> Result<(), String> {
        let id = self.text("providerCommentId");
        if id.is_empty() {
            return Ok(());
        }
        let lock = Lock::acquire(platform, &id).await.map_err(|error| error.to_string())?;
        let updated = self.update_comment(adapter, platform, &lock, &id, outcome, preview).await;
        lock.release(platform).await;
        updated
    }

    async fn update_comment(
        &self,
        adapter: &dyn Git,
        platform: &Database,
        lock: &Lock,
        id: &str,
        outcome: Outcome,
        preview: String,
    ) -> Result<(), String> {
        let (owner, name) = (self.text("providerRepositoryOwner"), self.text("providerRepositoryName"));
        let project = self.project;
        let body = adapter.comment(&owner, &name, id).await.map_err(|error| error.to_string())?;
        let mut comment = Comment::parse(&body);
        comment.add(&Build {
            project_name: project.name.clone(),
            project_id: project.id.clone(),
            region: project.region.clone(),
            resource_name: self.resource.string_or_empty("name"),
            resource_id: self.resource.id().to_owned(),
            resource_type: self.kind().to_owned(),
            build_status: outcome.status().to_owned(),
            deployment_id: self.deployment.id().to_owned(),
            action: serde_json::json!({"type": "logs"}),
            preview_url: preview,
            commit_hash: self.text("providerCommitHash"),
        });
        let body = comment.render(self.config, adapter.supports_comment_images())?;
        if !lock.is_held(platform, id).await.map_err(|error| error.to_string())? {
            return Err("The pull request comment lock was taken over".to_owned());
        }
        adapter.update_comment(&owner, &name, id, &body).await.map(drop).map_err(|error| error.to_string())
    }
}
