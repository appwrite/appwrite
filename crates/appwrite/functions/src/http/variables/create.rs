use appwrite_compute::variables::VariableField;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{Audit, Labels, Route};
use appwrite_core::{param, params};
use utopia_http::Method;

use crate::{GROUPS, LABELS};

params! { spec Params {
    param!("functionId", ProjectUid, "Function unique ID."),
    param!("variableId", VariableField::Id, "Variable ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("key", VariableField::Key, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    param!("value", VariableField::Value, "Variable value. Max length: 8192 chars."),
    param!("secret", VariableField::Secret, "Secret variables can be updated or deleted, but only functions can read them during build and runtime."),
    param!("description", VariableField::Description, "Optional description for the variable."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::POST, "/v1/functions/:functionId/variables",
    namespace: "functions",
    name: "createVariable",
    sdk: "createVariable",
    scopes: &["functions.write"],
    event: Some("variables.[variableId].create"),
    audit: Some(Audit { event: "variable.create", resource: "function/{request.functionId}" }),
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Create variable",
    description: "Create a new function environment variable. These variables can be accessed in the function at runtime as environment variables.",
    group: "variables",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "variable")],
    serve: Php,
);
