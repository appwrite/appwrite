//! `GET /v1/functions/:functionId/variables`: `Modules/Functions/Http/Variables/XList.php`.

use utopia_http::{Method, Response};

use appwrite_compute::model::{self, VARIABLE};
use appwrite_core::database::collections;
use appwrite_core::platform::params::{Bool, ProjectUid, QueryList};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Result, ok, params};

use crate::{GROUPS, LABELS, READ};

params! { Params {
    function_id: param!("functionId", ProjectUid, "Function unique ID."),
    queries: param!("queries", QueryList(&collections::VARIABLES, "Variables"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, resourceType, resourceId, secret"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    Method::GET, "/v1/functions/:functionId/variables",
    namespace: "functions",
    name: "listVariables",
    sdk: "listVariables",
    scopes: READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "List variables",
    description: "Get a list of all variables of a specific function.",
    group: "variables",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("variableList")],
    serve: Rust(action),
);

async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        function_id,
        queries,
        // Skip the count when only the page is requested.
        total,
    } = params;

    let db = context.db()?;
    let function = crate::http::find_function(&db, &function_id).await?;

    let (variables, total) = appwrite_compute::variables::list(&db, &function, "function", queries, total).await?;

    model::render_list(context.render(), &VARIABLE, total, &variables, &[], &[])
}
