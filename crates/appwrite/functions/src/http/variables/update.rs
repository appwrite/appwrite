use appwrite_compute::variables::VariableField;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", ProjectUid, "Function unique ID."),
    param!("variableId", ProjectUid, "Variable unique ID."),
    param!("key", VariableField::UpdatedKey, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    param!("value", VariableField::UpdatedValue, "Variable value. Max length: 8192 chars."),
    param!("secret", VariableField::UpdatedSecret, "Secret variables can be updated or deleted, but only functions can read them during build and runtime."),
    param!("description", VariableField::UpdatedDescription, "Optional description for the variable."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::PUT, "/v1/functions/:functionId/variables/:variableId",
    namespace: "functions",
    name: "updateVariable",
    sdk: "updateVariable",
    scopes: &["functions.write"],
    event: Some("variables.[variableId].update"),
    audit: Some(Audit { event: "variable.update", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Update variable",
    description: "Update variable by its unique ID.",
    group: "variables",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(200, "variable")],
    serve: Php,
);
