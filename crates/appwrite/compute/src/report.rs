//! `Appwrite\Deployment\GitAction`: tells the Git provider how a deployment ended, by a check on its
//! commit, the deployed resource where the provider shows those, and the pull request's comment.
use std::time::Duration;

use appwrite_core::Result;
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::ActionContext;
use utopia_database::{Database, Document, Query, Value};
use utopia_vcs::Git;

use crate::comment::{Build, Comment};
use crate::vcs;

/// How often the lock on a comment is tried, a second apart.
const LOCK_ATTEMPTS: usize = 9;

/// What became of a deployment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Canceled,
    Deleted,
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
    let report = Report { context, collection, resource, deployment };
    if let Err(error) = report.send(db, outcome, installation).await {
        tracing::warn!(deployment = deployment.id(), ?outcome, error, "a deployment was not reported to its provider");
    }
}

struct Report<'a> {
    context: &'a ActionContext<'a>,
    collection: &'static str,
    resource: &'a Document,
    deployment: &'a Document,
}

impl Report<'_> {
    async fn send(&self, db: &Database, outcome: Outcome, installation: &Document) -> Result<(), String> {
        // Another deployment of the same commit keeps the resource running it.
        if outcome == Outcome::Deleted && self.is_deployed_again(db).await? {
            return Ok(());
        }
        let adapter = vcs::adapter(self.context, installation).await.map_err(|error| error.to_string())?;
        // A deleted deployment leaves its check and its comment as they were.
        if outcome == Outcome::Deleted {
            return self.deployment(adapter.as_ref(), "inactive", "").await;
        }
        let platform = self.context.platform_db().map_err(|error| error.to_string())?;
        let preview = self.preview(&platform).await?;
        self.check(adapter.as_ref(), &preview).await?;
        self.deployment(adapter.as_ref(), "cancelled", &preview).await?;
        self.comment(adapter.as_ref(), &platform, preview).await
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
        format!("{}/{}/{}", self.context.project().id, self.collection, self.resource.id())
    }

    /// The deployment in the console.
    fn url(&self) -> String {
        let console = self.context.config().platform["consoleUrl"].as_str().unwrap_or_default();
        let (project, resource) = (&self.context.project().id, self.resource.id());
        format!("{console}/projects/{project}/{}/{resource}/deployments/{}", self.collection, self.deployment.id())
    }

    /// The address of the deployment itself, empty for one that has none.
    async fn preview(&self, platform: &Database) -> Result<String, String> {
        if !self.is_site() {
            return Ok(String::new());
        }
        let queries = vec![
            Query::equal("projectInternalId", [self.context.project().sequence.as_str()]),
            Query::equal("type", ["deployment"]),
            Query::equal("deploymentInternalId", [sequence_text(self.deployment)]),
        ];
        let rule = platform.find_one("rules", queries).await.map_err(|error| error.to_string())?;
        if rule.is_empty() {
            return Ok(String::new());
        }
        Ok(format!("{}://{}", self.context.config().preview_scheme, rule.string_or_empty("domain")))
    }

    /// Whether the commit shows the state of its deployments.
    fn has_status(&self) -> bool {
        !self.text("providerCommitHash").is_empty() && self.resource.boolean("providerStatuses").unwrap_or(true)
    }

    async fn check(&self, adapter: &dyn Git, preview: &str) -> Result<(), String> {
        if !self.has_status() {
            return Ok(());
        }
        let (project, name) = (self.context.project(), self.resource.string_or_empty("name"));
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
            lines.push(format!("Canceled after {duration}s"));
        }
        if !preview.is_empty() {
            lines.push(format!("Preview: {preview}"));
        }

        adapter
            .update_check(
                &self.text("providerRepositoryOwner"),
                &self.text("providerRepositoryName"),
                &commit,
                "cancelled",
                &name,
                "Build canceled.",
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
        let project = self.context.project();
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
    async fn comment(&self, adapter: &dyn Git, platform: &Database, preview: String) -> Result<(), String> {
        let id = self.text("providerCommentId");
        if id.is_empty() {
            return Ok(());
        }
        lock(platform, &id).await?;
        let updated = self.update_comment(adapter, &id, preview).await;
        let unlocked = platform.delete_document("vcsCommentLocks", &id).await;
        updated?;
        unlocked.map(drop).map_err(|error| error.to_string())
    }

    async fn update_comment(&self, adapter: &dyn Git, id: &str, preview: String) -> Result<(), String> {
        let (owner, name) = (self.text("providerRepositoryOwner"), self.text("providerRepositoryName"));
        let project = self.context.project();
        let body = adapter.comment(&owner, &name, id).await.map_err(|error| error.to_string())?;
        let mut comment = Comment::parse(&body);
        comment.add(&Build {
            project_name: project.name.clone(),
            project_id: project.id.clone(),
            region: project.region.clone(),
            resource_name: self.resource.string_or_empty("name"),
            resource_id: self.resource.id().to_owned(),
            resource_type: self.kind().to_owned(),
            build_status: "canceled".to_owned(),
            deployment_id: self.deployment.id().to_owned(),
            action: serde_json::json!({"type": "logs"}),
            preview_url: preview,
            commit_hash: self.text("providerCommitHash"),
        });
        let body = comment.render(self.context.config(), adapter.supports_comment_images())?;
        adapter.update_comment(&owner, &name, id, &body).await.map(drop).map_err(|error| error.to_string())
    }
}

async fn lock(platform: &Database, comment_id: &str) -> Result<(), String> {
    for attempt in 1.. {
        let lock = Document::from_pairs([("$id", comment_id.into())]).map_err(|error| error.to_string())?;
        match platform.create_document("vcsCommentLocks", lock).await {
            Ok(_) => break,
            Err(error) if attempt == LOCK_ATTEMPTS => return Err(error.to_string()),
            Err(_) => utopia_async::sleep(Duration::from_secs(1)).await,
        }
    }
    Ok(())
}
