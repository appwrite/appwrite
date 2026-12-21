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
    Method::DELETE, "/v1/functions/:functionId/deployments/:deploymentId",
    namespace: "functions",
    name: "deleteDeployment",
    sdk: "deleteDeployment",
    scopes: &["functions.write"],
    event: Some("functions.[functionId].deployments.[deploymentId].delete"),
    audit: Some(Audit { event: "deployment.delete", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Delete deployment",
    description: "Delete a code deployment by its unique ID.",
    group: "deployments",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
