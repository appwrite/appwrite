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
    function_id: param!("functionId", ProjectUid, "Function ID."),
    repository: param!("repository", TemplateText, "Repository name of the template."),
    owner: param!("owner", TemplateText, "The name of the owner of the template."),
    directory: param!("rootDirectory", TemplateDirectory, "Path to function code in the template repo."),
    reference_type: param!("type", ReferenceType("TemplateReferenceType", &["commit", "branch", "tag"]), "Type for the reference provided. Can be commit, branch, or tag"),
    reference: param!("reference", TemplateText, "Reference value, can be a commit hash, branch name, or release tag"),
    activate: param!("activate", Activate, "Automatically activate the deployment when it is finished building."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/functions/:functionId/deployments/template",
    namespace: "functions",
    name: "createTemplateDeployment",
    sdk: "createTemplateDeployment",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].deployments.[deploymentId].create"),
    audit: Some(Audit { event: "deployment.create", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Create template deployment",
    description: "Create a deployment based on a template.\n\nUse this endpoint with combination of [listTemplates](https://appwrite.io/docs/products/functions/templates) to find the template details.",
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
    let template = Template {
        owner: params.owner,
        repository: params.repository,
        directory: params.directory,
        kind: params.reference_type,
        reference: params.reference,
    };
    deployment_sources::template(context, Resource::Function, &resource, template, params.activate, timeout).await
}
