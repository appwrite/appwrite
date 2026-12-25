use appwrite_compute::variables::{Changes, Owner, UpdatedKey, UpdatedSecret, UpdatedText};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Route};
use appwrite_core::{Result, params};
use utopia_http::{Method, Response};

use crate::http::find_function;
use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function unique ID."),
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
    key: param!("key", UpdatedKey, "Variable key. Letters, digits and underscores only, must not start with a digit. Max length: 255 chars."),
    value: param!("value", UpdatedText(8192), "Variable value. Max length: 8192 chars."),
    secret: param!("secret", UpdatedSecret, "Secret variables can be updated or deleted, but only functions can read them during build and runtime."),
    description: param!("description", UpdatedText(1024), "Optional description for the variable."),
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { function_id, variable_id, key, value, secret, description } = params;
    let function = find_function(&context.db()?, &function_id).await?;
    let changes = Changes { key, value, secret, description };
    let owner = Owner { collection: "functions", kind: "function", resource: &function };

    owner.update(context, &variable_id, changes).await
}
