//! Ports `Appwrite\Deployment\GitAction::run()` for failure reporting back to VCS providers:
//! commit check, VCS deployment status, and locked PR comment table update.

use appwrite_compute::comment::{Build, Comment};
use appwrite_compute::locks::Lock;
use appwrite_core::config::Config as CoreConfig;
use appwrite_core::database::documents::Attributes;
use serde_json::json;
use utopia_database::{Database, Query};

use crate::config::Config;
use crate::payload::{DeploymentPayload, PlatformPayload, ProjectPayload, ResourcePayload};
use crate::vcs::ProviderAdapter;

/// A failed deployment, and the commit and repository it is reported on.
pub struct FailedDeployment<'a> {
    pub vcs: &'a ProviderAdapter,
    pub db_for_platform: &'a Database,
    pub config: &'a Config,
    pub platform: &'a PlatformPayload,
    pub project: &'a ProjectPayload,
    pub resource: &'a ResourcePayload,
    pub deployment: &'a DeploymentPayload,
    pub commit_hash: &'a str,
    pub owner: &'a str,
    pub repository_name: &'a str,
    pub build_duration: i64,
}

/// Reports a failed deployment to the VCS provider.
pub async fn report_failure(failed: FailedDeployment<'_>) -> Result<(), String> {
    let FailedDeployment {
        vcs,
        db_for_platform,
        config,
        platform,
        project,
        resource,
        deployment,
        commit_hash,
        owner,
        repository_name,
        build_duration,
    } = failed;
    if resource.provider_silent_mode {
        return Ok(());
    }

    let is_site = resource.is_site();
    let collection = if is_site { "sites" } else { "functions" };
    let console_url = format!(
        "{}/projects/{}/{collection}/{}/deployments/{}",
        platform.console_url, project.id, resource.id, deployment.id
    );
    let reports = !commit_hash.is_empty() && resource.provider_statuses;
    let preview_url = if is_site && (reports || !deployment.provider_comment_id.is_empty()) {
        let domain = preview_domain(db_for_platform, project, deployment).await?;
        if domain.is_empty() { domain } else { format!("{}://{domain}", config.preview_protocol()) }
    } else {
        String::new()
    };

    // 1. Commit check
    if reports {
        let mut lines = vec![
            format!("{} {} in project {}", if is_site { "Site" } else { "Function" }, resource.name, project.name),
            format!("Deployment {}: {console_url}", deployment.id),
        ];
        let short_sha: String = commit_hash.chars().take(7).collect();
        let first_line = deployment.provider_commit_message.split('\n').next().unwrap_or("").trim();
        let mut commit_line = format!("Commit {short_sha}");
        if !deployment.provider_branch.is_empty() {
            commit_line.push_str(&format!(" on {}", deployment.provider_branch));
        }
        if !first_line.is_empty() {
            commit_line.push_str(&format!(": {first_line}"));
        }
        lines.push(commit_line);
        if build_duration > 0 {
            lines.push(format!("Failed after {build_duration}s"));
        }
        if !preview_url.is_empty() {
            lines.push(format!("Preview: {preview_url}"));
        }
        let summary = format!("- {}", lines.join("\n- "));
        let key = format!("{}/{collection}/{}", project.id, resource.id);
        vcs.update_check(
            owner,
            repository_name,
            commit_hash,
            "failure",
            &resource.name,
            "Build failed.",
            &summary,
            &console_url,
            &project.name,
            &key,
            &project.id,
        )
        .await
        .map_err(|e| e.to_string())?;
    }

    // 2. VCS deployment status
    if reports {
        let env_name = if deployment.activate { "production" } else { "preview" };
        let key = format!("{}/{collection}/{}", project.id, resource.id);
        vcs.update_deployment(
            owner,
            repository_name,
            commit_hash,
            &key,
            &resource.name,
            "failure",
            env_name,
            &preview_url,
            &console_url,
            if is_site { "site" } else { "function" },
            &project.id,
            &project.name,
        )
        .await
        .map_err(|e| e.to_string())?;
    }

    // 3. PR comment. The builds of one pull request share it, so it is changed under a lock.
    let comment_id = &deployment.provider_comment_id;
    if comment_id.is_empty() {
        return Ok(());
    }
    // The console the comment links to is the one the build's message names.
    let mut links = CoreConfig::from_env();
    links.platform = json!({ "consoleUrl": platform.console_url, "consoleHostname": platform.console_hostname });
    let lock = Lock::acquire(db_for_platform, comment_id)
        .await
        .map_err(|e| format!("Failed acquiring vcsCommentLocks/{comment_id}: {e}"))?;
    let result = async {
        let existing = vcs.comment(owner, repository_name, comment_id).await.map_err(|e| e.to_string())?;
        let mut comment = Comment::parse(&existing);
        comment.add(&Build {
            project_name: project.name.clone(),
            project_id: project.id.clone(),
            region: if project.region.is_empty() { "default".to_owned() } else { project.region.clone() },
            resource_name: resource.name.clone(),
            resource_id: resource.id.clone(),
            resource_type: if is_site { "site" } else { "function" }.to_owned(),
            build_status: "failed".to_owned(),
            deployment_id: deployment.id.clone(),
            action: json!({ "type": "logs" }),
            preview_url: preview_url.clone(),
            commit_hash: commit_hash.to_owned(),
        });
        let body = comment.render(&links, vcs.supports_comment_images())?;
        if !lock.is_held(db_for_platform, comment_id).await.map_err(|e| e.to_string())? {
            return Err("The pull request comment lock was taken over".to_owned());
        }
        vcs.update_comment(owner, repository_name, comment_id, &body).await.map_err(|e| e.to_string())?;
        Ok(())
    }
    .await;
    lock.release(db_for_platform).await;
    result
}

/// The domain of the deployment's own preview rule, empty without one (`GitAction::rule()`).
async fn preview_domain(
    db_for_platform: &Database,
    project: &ProjectPayload,
    deployment: &DeploymentPayload,
) -> Result<String, String> {
    let rule = db_for_platform
        .find_one(
            "rules",
            vec![
                Query::equal("projectInternalId", [project.sequence.as_str()]),
                Query::equal("type", ["deployment"]),
                Query::equal("deploymentInternalId", [deployment.sequence.as_str()]),
            ],
        )
        .await
        .map_err(|e| format!("Failed reading the deployment's preview rule: {e}"))?;
    Ok(rule.string_or_empty("domain"))
}
