use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", ProjectUid, "Function ID."),
    param!("deploymentId", ProjectUid, "Deployment ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PATCH, "/v1/functions/:functionId/deployment",
    namespace: "functions",
    aliases: &["/v1/functions/:functionId/deployments/:deploymentId"],
    name: "updateFunctionDeployment",
    sdk: "updateFunctionDeployment",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].deployments.[deploymentId].update"),
    audit: Some(Audit { event: "deployment.update", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Update function's deployment",
    description: "Update the function active deployment. Use this endpoint to switch the code deployment that should be used when visitor opens your function.",
    group: "functions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "function")],
    serve: Php,
);
