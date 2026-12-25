use appwrite_compute::variables::Owner;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, params};
use utopia_http::Method;

use crate::http::find_function;
use crate::{GROUPS, LABELS};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function unique ID."),
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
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
    serve: Ready(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { function_id, variable_id } = params;
    let function = find_function(&context.db()?, &function_id).await?;
    let owner = Owner { collection: "functions", kind: "function", resource: &function };

    owner.delete(context, &variable_id).await
}
