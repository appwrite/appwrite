use appwrite_compute::deployment_sources::{self, Activate, Reference, ReferenceType, Resource, VcsReference};
use appwrite_compute::deployments;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    reference_type: param!("type", ReferenceType("VCSReferenceType", &["branch", "commit", "tag"]), "Type of reference passed. Allowed values are: branch, commit"),
    reference: param!("reference", VcsReference, "VCS reference to create deployment from. Depending on type this can be: branch name, commit hash"),
    activate: param!("activate", Activate, "Automatically activate the deployment when it is finished building."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/sites/:siteId/deployments/vcs",
    namespace: "sites",
    name: "createVcsDeployment",
    sdk: "createVcsDeployment",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].deployments.[deploymentId].create"),
    audit: Some(Audit { event: "deployment.create", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Create VCS deployment",
    description: "Create a deployment when a site is connected to VCS.\n\nThis endpoint lets you create deployment from a branch, commit, or a tag.",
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
    deployment_sources::connected(
        context,
        Resource::Site,
        &resource,
        Reference { kind: &params.reference_type, value: &params.reference },
        params.activate,
        None,
        timeout,
    )
    .await
}
