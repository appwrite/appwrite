use appwrite_compute::deployments::Field;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("siteId", ProjectUid, "Site ID."),
    param!("type", Field::ReferenceType("VCSReferenceType", &["branch", "commit", "tag"]), "Type of reference passed. Allowed values are: branch, commit"),
    param!("reference", Field::VcsReference, "VCS reference to create deployment from. Depending on type this can be: branch name, commit hash"),
    param!("activate", Field::Activate, "Automatically activate the deployment when it is finished building."),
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
    serve: Php,
);
