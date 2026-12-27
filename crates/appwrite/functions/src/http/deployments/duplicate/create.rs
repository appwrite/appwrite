use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

/// Older build URLs include this optional project-scoped ID.
struct BuildId;

impl appwrite_core::platform::params::Parameter for BuildId {
    fn metadata(&self) -> serde_json::Value {
        let mut field = ProjectUid.metadata();
        field["optional"] = true.into();
        field
    }
}

params! { spec Params {
    param!("functionId", ProjectUid, "Function ID."),
    param!("deploymentId", ProjectUid, "Deployment ID."),
    param!("buildId", BuildId, "Build unique ID."),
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
    serve: Php,
);
