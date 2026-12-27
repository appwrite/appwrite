use appwrite_compute::deployments::Field;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", ProjectUid, "Function ID."),
    param!("type", Field::ReferenceType("VCSReferenceType", &["branch", "commit"]), "Type of reference passed. Allowed values are: branch, commit"),
    param!("reference", Field::VcsReference, "VCS reference to create deployment from. Depending on type this can be: branch name, commit hash"),
    param!("activate", Field::Activate, "Automatically activate the deployment when it is finished building."),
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
    serve: Php,
);
