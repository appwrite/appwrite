use appwrite_compute::deployment_sources::{self, Resource};
use appwrite_compute::deployments;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::{GROUPS, LABELS};

/// Older build URLs include this optional project-scoped ID.
struct BuildId;

impl appwrite_core::platform::params::Input for BuildId {
    type Output = String;

    fn read(&self, context: &mut appwrite_core::platform::Context, name: &str) -> Result<String> {
        let db = context.db()?;
        Ok(context.optional_str(name, "", &appwrite_core::validators::uid_for(&db))?.unwrap_or_default())
    }
}

impl appwrite_core::platform::params::Parameter for BuildId {
    fn metadata(&self) -> serde_json::Value {
        let mut field = ProjectUid.metadata();
        field["optional"] = true.into();
        field
    }
}

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function ID."),
    deployment_id: param!("deploymentId", ProjectUid, "Deployment ID."),
    _build_id: param!("buildId", BuildId, "Build unique ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/functions/:functionId/deployments/duplicate",
    namespace: "functions",
    aliases: &["/v1/functions/:functionId/deployments/:deploymentId/build", "/v1/functions/:functionId/deployments/:deploymentId/builds/:buildId"],
    name: "createDuplicateDeployment",
    sdk: "createDuplicateDeployment",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].deployments.[deploymentId].update"),
    audit: Some(Audit { event: "deployment.update", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Create duplicate deployment",
    description: "Create a new build for an existing function deployment. This endpoint allows you to rebuild a deployment with the updated function configuration, including its entrypoint and build commands if they have been modified. The build process will be queued and executed asynchronously. The original deployment's code will be preserved and used for the new build.",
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
    deployment_sources::duplicate(context, Resource::Function, &resource, &params.deployment_id, timeout).await
}
