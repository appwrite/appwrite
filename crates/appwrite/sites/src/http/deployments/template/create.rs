use appwrite_compute::deployment_sources::{
    self, Activate, ReferenceType, Resource, Template, TemplateDirectory, TemplateText,
};
use appwrite_compute::deployments;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    repository: param!("repository", TemplateText, "Repository name of the template."),
    owner: param!("owner", TemplateText, "The name of the owner of the template."),
    directory: param!("rootDirectory", TemplateDirectory, "Path to site code in the template repo."),
    reference_type: param!("type", ReferenceType("TemplateReferenceType", &["branch", "commit", "tag"]), "Type for the reference provided. Can be commit, branch, or tag"),
    reference: param!("reference", TemplateText, "Reference value, can be a commit hash, branch name, or release tag"),
    activate: param!("activate", Activate, "Automatically activate the deployment when it is finished building."),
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let timeout = deployments::budget(context).await?.timeout;
    let db = context.db()?;
    let resource = crate::http::site(&db, &params.site_id).await?;
    crate::http::check_jobs(context)?;
    let template = Template {
        owner: params.owner,
        repository: params.repository,
        directory: params.directory,
        kind: params.reference_type,
        reference: params.reference,
    };
    deployment_sources::template(context, Resource::Site, &resource, template, params.activate, timeout).await
}
