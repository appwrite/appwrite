use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", ProjectUid, "Function ID."),
    param!("executionId", ProjectUid, "Execution ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/functions/:functionId/executions/:executionId",
    namespace: "functions",
    name: "deleteExecution",
    sdk: "deleteExecution",
    scopes: &["executions.write", "execution.write"],
    event: Some("functions.[functionId].executions.[executionId].delete"),
    audit: Some(Audit { event: "executions.delete", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Delete execution",
    description: "Delete a function execution by its unique ID.",
    group: "executions",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
