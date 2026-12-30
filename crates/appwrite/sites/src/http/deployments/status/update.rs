//! `PATCH /v1/sites/:siteId/deployments/:deploymentId/status`:
//! `Modules/Sites/Http/Deployments/Status/Update.php`.

use std::time::Duration;

use appwrite_compute::deployments;
use appwrite_compute::model::{self, DEPLOYMENT};
use appwrite_compute::report::{self, Outcome};
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::datetime::{self, Timestamp};
use utopia_database::{Database, Document};
use utopia_http::{Method, Response};

use crate::GROUPS;

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/sites/:siteId/deployments/:deploymentId/status",
    namespace: "sites",
    name: "updateDeploymentStatus",
    sdk: "updateDeploymentStatus",
    scopes: &["sites.write"],
    audit: Some(Audit { event: "deployment.update", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..Labels::NONE },
    summary: "Update deployment status",
    description: "Cancel an ongoing site deployment build. If the build is already in progress, it will be stopped and marked as canceled. If the build hasn't started yet, it will be marked as canceled without executing. You cannot cancel builds that have already completed (status 'ready') or failed. The response includes the final build status and details.",
    group: "deployments",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "deployment")],
    serve: Ready(action),
);

/// `APP_LOG_LENGTH_LIMIT`, in bytes.
const LOG_LIMIT: usize = 1_000_000;

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { site_id, deployment_id } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;
    let deployment = crate::http::deployment(&db, &site, &deployment_id).await?;
    check_running(&deployment)?;
    let installation = crate::http::reporter(context, &site, &deployment).await?;
    crate::http::check_jobs(context)?;

    // The jobs worker reads and writes the build's log and status under this lock
    // (`Deployments::lock()`). Either would lose the other's change to a write it did not wait for.
    context.commit();
    let lock = format!("jobs-deployment:{}:{deployment_id}", context.project().sequence);
    let canceled = context.locks().with_key(&lock, 30, Duration::from_secs(10), cancel(&db, &deployment_id));
    let deployment = match canceled.await? {
        Some(canceled) => canceled?,
        None => cancel(&db, &deployment_id).await?,
    };
    deployments::cancel(context, &deployment_id).await;
    // The provider's check would otherwise wait on a build that never finishes.
    db.authorization()
        .skip(report::send(context, &db, Outcome::Canceled, "sites", &site, &deployment, &installation))
        .await;

    context.event_param("siteId", site.id());
    context.event_param("deploymentId", deployment.id());

    model::render_one(context.render(), &DEPLOYMENT, &deployment, &[])
}

fn check_running(deployment: &Document) -> Result<()> {
    match deployment.string_or_empty("status").as_str() {
        "ready" | "failed" => Err(Error::new(ErrorType::BuildAlreadyCompleted)),
        _ => Ok(()),
    }
}

/// Marks the deployment canceled as it is now: the worker that held the lock may have added to its
/// log, or completed it. When it is unknown whether that was stored, the deployment is read again.
async fn cancel(db: &Database, deployment_id: &str) -> Result<Document> {
    let mut is_retry = false;
    loop {
        let deployment = db.get_document("deployments", deployment_id, Vec::new(), false).await?;
        if deployment.is_empty() {
            return Err(Error::new(ErrorType::DeploymentNotFound));
        }
        check_running(&deployment)?;
        if is_retry && deployment.string_or_empty("status") == "canceled" {
            return Ok(deployment);
        }
        match db.update_document("deployments", deployment_id, canceled(&deployment)?).await {
            Err(error) if !is_retry && crate::http::is_uncertain(&error) => is_retry = true,
            result => return Ok(result?),
        }
    }
}

/// What marks a build canceled. No worker writes the closing line of its log, so it is added here.
fn canceled(deployment: &Document) -> Result<Document> {
    let ended = Timestamp::now();
    let started = Timestamp::of(deployment.get("buildStartedAt")).unwrap_or(ended);
    let duration = ended.unix() - started.unix();
    let now = datetime::now();
    let time = now.get(11..19).unwrap_or_default();
    let logs = format!(
        "{}\x1b[90m[{time}] \x1b[90m[\x1b[0mappwrite\x1b[90m]\x1b[33m Build has been canceled. \x1b[0m\n",
        deployment.string_or_empty("buildLogs")
    );
    Ok(Document::from_pairs([
        ("buildEndedAt", now.as_str().into()),
        ("buildDuration", duration.into()),
        ("status", "canceled".into()),
        ("buildLogs", tail(&logs).as_str().into()),
    ])?)
}

/// The last [`LOG_LIMIT`] bytes of a log, each byte of a character cut in half as `?`
/// (`mb_scrub()`).
fn tail(logs: &str) -> String {
    let start = logs.len().saturating_sub(LOG_LIMIT);
    let whole = logs.ceil_char_boundary(start);
    format!("{}{}", "?".repeat(whole - start), &logs[whole..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_log_keeps_its_end() {
        assert_eq!(tail("built"), "built");
        let logs = format!("é{}", "x".repeat(LOG_LIMIT - 1));
        let kept = tail(&logs);
        assert_eq!((kept.len(), kept.starts_with("?x")), (LOG_LIMIT, true));
    }
}
