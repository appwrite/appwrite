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
    Method::PATCH, "/v1/functions/:functionId/deployments/:deploymentId/status",
    namespace: "functions",
    aliases: &["/v1/functions/:functionId/deployments/:deploymentId/build"],
    name: "updateDeploymentStatus",
    sdk: "updateDeploymentStatus",
    scopes: &["functions.write"],
    audit: Some(Audit { event: "deployment.update", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Update deployment status",
    description: "Cancel an ongoing function deployment build. If the build is already in progress, it will be stopped and marked as canceled. If the build hasn't started yet, it will be marked as canceled without executing. You cannot cancel builds that have already completed (status 'ready') or failed. The response includes the final build status and details.",
    group: "deployments",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "deployment")],
    serve: Php,
);
