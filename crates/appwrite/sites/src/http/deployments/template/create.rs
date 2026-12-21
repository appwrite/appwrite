use appwrite_compute::deployments::Field;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("siteId", ProjectUid, "Site ID."),
    param!("repository", Field::TemplateText, "Repository name of the template."),
    param!("owner", Field::TemplateText, "The name of the owner of the template."),
    param!("rootDirectory", Field::RootDirectory, "Path to site code in the template repo."),
    param!("type", Field::ReferenceType("TemplateReferenceType", &["branch", "commit", "tag"]), "Type for the reference provided. Can be commit, branch, or tag"),
    param!("reference", Field::TemplateText, "Reference value, can be a commit hash, branch name, or release tag"),
    param!("activate", Field::Activate, "Automatically activate the deployment when it is finished building."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/sites/:siteId/deployments/template",
    namespace: "sites",
    name: "createTemplateDeployment",
    sdk: "createTemplateDeployment",
    scopes: &["sites.write"],
    event: Some("sites.[siteId].deployments.[deploymentId].create"),
    audit: Some(Audit { event: "deployment.create", resource: "site/{request.siteId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "site/{request.siteId}", ..LABELS },
    summary: "Create template deployment",
    description: "Create a deployment based on a template.\n\nUse this endpoint with combination of [listTemplates](https://appwrite.io/docs/products/sites/templates) to find the template details.",
    group: "deployments",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(202, "deployment")],
    serve: Php,
);
