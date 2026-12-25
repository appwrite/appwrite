use appwrite_compute::variables::{Content, Description, Key, NewVariable, Owner, Secret};
use appwrite_core::platform::params::{ProjectCustomId, ProjectUid};
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::find_function;
use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function unique ID."),
    variable_id: param!("variableId", ProjectCustomId, "Variable ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    key: param!("key", Key, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    value: param!("value", Content, "Variable value. Max length: 8192 chars."),
    secret: param!("secret", Secret, "Secret variables can be updated or deleted, but only functions can read them during build and runtime."),
    description: param!("description", Description, "Optional description for the variable."),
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { function_id, variable_id, key, value, secret, description } = params;
    let function = find_function(&context.db()?, &function_id).await?;
    let variable = NewVariable { id: variable_id, key, value, secret, description };
    let owner = Owner { collection: "functions", kind: "function", resource: &function };

    owner.create(context, variable).await
}
