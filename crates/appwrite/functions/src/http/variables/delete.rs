use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", ProjectUid, "Function unique ID."),
    param!("variableId", ProjectUid, "Variable unique ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::DELETE, "/v1/functions/:functionId/variables/:variableId",
    namespace: "functions",
    name: "deleteVariable",
    sdk: "deleteVariable",
    scopes: &["functions.write"],
    event: Some("variables.[variableId].delete"),
    audit: Some(Audit { event: "variable.delete", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Delete variable",
    description: "Delete a variable by its unique ID.",
    group: "variables",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    serve: Php,
);
