//! `GET /v1/functions/:functionId/variables/:variableId`: `Modules/Functions/Http/Variables/Get.php`.

use utopia_http::{Method, Response};

use appwrite_compute::model::{self, VARIABLE};
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function unique ID."),
    variable_id: param!("variableId", ProjectUid, "Variable unique ID."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/:functionId/variables/:variableId",
    namespace: "functions",
    name: "getVariable",
    sdk: "getVariable",
    scopes: READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "Get variable",
    description: "Get a variable by its unique ID.",
    group: "variables",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("variable")],
    serve: Rust(action),
);

/// `GET /v1/functions/:functionId/variables/:variableId`: a variable of the function.
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        function_id,
        // The variable must belong to this function.
        variable_id,
    } = params;

    let db = context.db()?;
    let function = crate::http::find_function(&db, &function_id).await?;

    let variable = appwrite_compute::variables::get(&db, &function, "function", &variable_id).await?;

    model::render_one(context.render(), &VARIABLE, &variable, &[])
}
