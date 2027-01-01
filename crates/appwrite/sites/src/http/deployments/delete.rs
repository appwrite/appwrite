//! `DELETE /v1/sites/:siteId/deployments/:deploymentId`: `Modules/Sites/Http/Deployments/Delete.php`.

use std::sync::Mutex;

use appwrite_compute::deployments;
use appwrite_compute::report::{self, Outcome};
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params};
use utopia_database::{Database, Document, Query, Value};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/sites/:siteId/deployments/:deploymentId",
    namespace: "sites",
    name: "deleteDeployment",
    sdk: "deleteDeployment",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].deployments.[deploymentId].delete"),
    audit: Some(Audit { event: "deployment.delete", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Delete deployment",
    description: "Delete a site deployment by its unique ID.",
    group: "deployments",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Ready(action),
);

/// How often the delete runs when it is unknown whether it was stored.
const ATTEMPTS: usize = 3;

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { site_id, deployment_id } = params;

    let db = context.db()?;
    let site = crate::http::site(&db, &site_id).await?;
    let deployment = crate::http::deployment(&db, &site, &deployment_id).await?;
    let installation = crate::http::reporter(context, &site, &deployment).await?;
    if is_running(&deployment) {
        crate::http::check_jobs(context)?;
    }

    context.commit();
    let mut deployment = delete(&db, &deployment).await?.unwrap_or(deployment);

    // A build still running would write its output after the deletes worker has cleared it.
    if is_running(&deployment) {
        deployments::cancel(context, &deployment_id).await;
    }
    detach(&db, &site, &deployment_id).await?;
    db.authorization()
        .skip(report::send(context, &db, Outcome::Deleted, "sites", &site, &deployment, &installation))
        .await;

    context.event_param("siteId", site.id());
    context.event_param("deploymentId", deployment_id);
    // The deletes worker reads `$sequence` as a string (`DeleteMessage::toArray()`).
    let sequence = sequence_text(&deployment);
    deployment.put("$sequence", sequence.as_str().into());
    context.enqueue_delete_required("document", php_std::Value::Array(deployment.plain_copy()).to_json()).await?;

    Ok(context.no_content())
}

fn is_running(deployment: &Document) -> bool {
    !matches!(deployment.string_or_empty("status").as_str(), "ready" | "failed" | "canceled")
}

/// Deletes the deployment and returns it as it was. It is read under the row lock the screenshots
/// worker's update also takes: the screenshots it stored are either in what is returned, for the
/// deletes worker to remove, or the worker finds the deployment gone.
async fn delete(db: &Database, deployment: &Document) -> Result<Option<Document>> {
    let snapshot = Mutex::new(None);
    for attempt in 1.. {
        let deleted = Box::pin(db.with_transaction(|| {
            Box::pin(async {
                let current = db.get_document("deployments", deployment.id(), Vec::new(), true).await?;
                // The attempt before may have deleted it: what that one read is the deployment.
                if attempt > 1 && current.is_empty() {
                    return Ok(true);
                }
                *snapshot.lock().unwrap_or_else(|error| error.into_inner()) = Some(current);
                db.delete_document("deployments", deployment.id()).await
            })
        }))
        .await;
        match deleted {
            Ok(true) => break,
            Ok(false) => {
                let message = "Failed to remove deployment from DB";
                return Err(Error::with_message(ErrorType::GeneralServerError, message));
            }
            Err(error) if attempt < ATTEMPTS && crate::http::is_uncertain(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    let snapshot = snapshot.into_inner().unwrap_or_else(|error| error.into_inner());
    Ok(snapshot.filter(|deployment| !deployment.is_empty()))
}

/// Takes a deleted deployment off its site, as its latest and as its active one.
async fn detach(db: &Database, site: &Document, deployment_id: &str) -> Result<()> {
    let mut update = Vec::new();
    if site.string_or_empty("latestDeploymentId") == deployment_id {
        let queries = vec![
            Query::equal("resourceType", ["sites"]),
            Query::equal("resourceInternalId", [sequence_text(site)]),
            Query::order_desc("$createdAt", None),
        ];
        let latest = db.find_one("deployments", queries).await?;
        update.extend([
            ("latestDeploymentCreatedAt", latest.created_at().map_or(Value::Null, Value::from)),
            ("latestDeploymentInternalId", sequence_text(&latest).as_str().into()),
            ("latestDeploymentId", latest.id().into()),
            ("latestDeploymentStatus", latest.string_or_empty("status").as_str().into()),
        ]);
    }
    if site.string_or_empty("deploymentId") == deployment_id {
        update.extend([
            ("deploymentId", "".into()),
            ("deploymentInternalId", "".into()),
            ("deploymentScreenshotDark", "".into()),
            ("deploymentScreenshotLight", "".into()),
            ("deploymentCreatedAt", Value::Null),
        ]);
    }
    if !update.is_empty() {
        db.update_document("sites", site.id(), Document::from_pairs(update)?).await?;
    }
    Ok(())
}
