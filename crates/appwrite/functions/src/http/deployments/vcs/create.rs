use appwrite_compute::deployment_sources::{self, Activate, Reference, ReferenceType, Resource, VcsReference};
use appwrite_compute::deployments;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function ID."),
    reference_type: param!("type", ReferenceType("VCSReferenceType", &["branch", "commit"]), "Type of reference passed. Allowed values are: branch, commit"),
    reference: param!("reference", VcsReference, "VCS reference to create deployment from. Depending on type this can be: branch name, commit hash"),
    activate: param!("activate", Activate, "Automatically activate the deployment when it is finished building."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/functions/:functionId/deployments/vcs",
    namespace: "functions",
    name: "createVcsDeployment",
    sdk: "createVcsDeployment",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].deployments.[deploymentId].create"),
    audit: Some(Audit { event: "deployment.create", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Create VCS deployment",
    description: "Create a deployment when a function is connected to VCS.\n\nThis endpoint lets you create deployment from a branch, commit, or a tag.",
    group: "deployments",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(202, "deployment")],
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let timeout = deployments::budget(context).await?.timeout;
    let db = context.db()?;
    let resource = crate::http::find_function(&db, &params.function_id).await?;
    deployments::check_build_access(context, crate::unported::Unported::DeploymentAccess)?;
    deployment_sources::connected(
        context,
        Resource::Function,
        &resource,
        Reference { kind: &params.reference_type, value: &params.reference },
        params.activate,
        None,
        timeout,
    )
    .await
}
