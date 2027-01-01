use appwrite_compute::deployment_sources::{self, Resource};
use appwrite_compute::deployments;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::GROUPS;

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/sites/:siteId/deployments/duplicate",
    namespace: "sites",
    name: "createDuplicateDeployment",
    sdk: "createDuplicateDeployment",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].deployments.[deploymentId].update"),
    audit: Some(Audit { event: "deployment.update", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..Labels::NONE },
    summary: "Create duplicate deployment",
    description: "Create a new build for an existing site deployment. This endpoint allows you to rebuild a deployment with the updated site configuration, including its commands and output directory if they have been modified. The build process will be queued and executed asynchronously. The original deployment's code will be preserved and used for the new build.",
    group: "deployments",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(202, "deployment")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let timeout = deployments::budget(context).await?.timeout;
    let db = context.db()?;
    let resource = crate::http::site(&db, &params.site_id).await?;
    crate::http::check_jobs(context)?;
    deployment_sources::duplicate(context, Resource::Site, &resource, &params.deployment_id, timeout).await
}
