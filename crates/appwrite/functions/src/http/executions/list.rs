//! `GET /v1/functions/:functionId/executions`: `Modules/Functions/Http/Executions/XList.php`.

use php_std::datetime::{DateTime, TzInfo};
use utopia_database::Query;
use utopia_http::{Method as HttpMethod, Response};
use utopia_query::Method;

use appwrite_compute::executions::store::Store;
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::params::{Bool, QueryList};
use appwrite_core::platform::{ActionContext, Labels, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use super::ExecutionFunctionId;
use crate::http::executions::{fail_when_timed_out, function, timeout};
use crate::{EXECUTIONS_READ, GROUPS, LABELS};
use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::database::documents::resource_internal_id;

params! { Params {
    function_id: param!("functionId", ExecutionFunctionId, "Function ID."),
    queries: param!("queries", QueryList(&collections::EXECUTIONS, "Executions"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: trigger, status, responseStatusCode, duration, requestMethod, requestPath, deploymentId"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    HttpMethod::GET, "/v1/functions/:functionId/executions",
    namespace: "functions",
    name: "listExecutions",
    sdk: "listExecutions",
    scopes: EXECUTIONS_READ,
    groups: GROUPS,
    labels: Labels { usage_resource: "function/{request.functionId}", ..LABELS },
    summary: "List executions",
    description: "Get a list of all the current user function execution logs. You can use the query params to filter your results.",
    group: "executions",
    auth: &["Admin", "Session", "Key", "JWT"],
    params: Params,
    responses: &[ok!("executionList")],
    serve: Rust(action),
);

/// `GET /v1/functions/:functionId/executions`: the function's executions the caller may read.
/// Executions that waited past the function's timeout and the queue allowance are `failed`: a
/// filter on `failed` also selects them, and they are shown so unless the caller asked for
/// another status.
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        function_id,
        queries,
        // Skip the count when only the page is requested.
        total: include_total,
    } = params;

    let function_id = function_id?;
    let db = context.db()?;
    let list = context.observe_compute_list(&db);
    let (function, roles) = function(context, &function_id).await?;
    drop(list);

    let project = context.project().id.clone();
    let store = Store::new(context);
    let mut queries = queries.into_inner();

    queries.push(resource_internal_id(&function));
    queries.push(Query::equal("resourceType", ["functions"]));

    let cursor = match cursor_id(&queries)? {
        None => None,
        Some(id) => {
            let result = store.get(&project, &id, roles.as_deref()).await;
            context.observe_execution_read("cursor", result.as_ref().err());
            let cursor = result?;
            if cursor.is_empty() {
                return Err(Error::with_message(
                    ErrorType::GeneralCursorNotFound,
                    format!("Execution '{id}' for the 'cursor' value not found."),
                ));
            }
            set_cursor(&mut queries, cursor.clone());
            Some(cursor)
        }
    };

    let timeout = timeout(&function);
    let threshold = DateTime::new(format!("-{timeout} seconds").as_bytes(), None, &TzInfo::utc())
        .map(|date| utopia_database::datetime::format(&date))
        .map_err(|e| Error::internal(e.message().to_string()))?;

    let is_status = |query: &Query| query.method() == Method::Equal && query.attribute() == "status";
    let requested: Vec<String> = queries
        .iter()
        .filter(|query| is_status(query))
        .flat_map(|query| query.values().values().map(appwrite_core::database::documents::query_text))
        .collect();
    if let Some(index) = queries.iter().position(|query| {
        is_status(query)
            && query.values().values().any(|v| appwrite_core::database::documents::query_text(v) == "failed")
    }) {
        let query = queries[index].clone();
        queries[index] = Query::or([
            query,
            Query::and([Query::equal("status", ["waiting", "processing"]), Query::created_before(threshold.as_str())]),
        ]);
    }

    let filters = Query::group_by_type(&queries)?.filters;
    let page = store.find(&project, &queries, cursor.as_ref(), roles.as_deref()).await;
    context.observe_execution_read("page", page.as_ref().err());
    let mut executions = page?;
    let total = if include_total {
        let count = store.count(&project, &filters, LIMIT_COUNT, roles.as_deref()).await;
        context.observe_execution_read("count", count.as_ref().err());
        count?
    } else {
        0
    };

    if requested.iter().all(|status| status == "failed") {
        for execution in &mut executions {
            fail_when_timed_out(execution, timeout);
        }
    }

    model::render_list(context.render(), &EXECUTION, total, &executions, &[], &[])
}
