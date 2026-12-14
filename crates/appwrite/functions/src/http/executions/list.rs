//! `GET /v1/functions/:functionId/executions`: `Modules/Functions/Http/Executions/XList.php`.

use php_std::datetime::{DateTime, TzInfo};
use utopia_database::Query;
use utopia_http::Response;
use utopia_query::Method;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::EXECUTIONS_READ;
use crate::http::executions::{fail_when_timed_out, function, timeout};
use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::database::documents::resource_internal_id;

pub const ROUTE: Route = route!(
    GET "/v1/functions/:functionId/executions",
    name: "listExecutions",
    sdk: "listExecutions",
    scopes: EXECUTIONS_READ,
    usage: "function/{request.functionId}",
    action: action
);

/// `GET /v1/functions/:functionId/executions`: the function's executions the caller may read.
/// Executions that waited past the function's timeout and the queue allowance are `failed`: a
/// filter on `failed` also selects them, and they are shown so unless the caller asked for
/// another status.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut queries = context.queries(&collections::EXECUTIONS)?;
    let include_total = context.optional_bool("total", true)?;
    let (function, roles) = function(context).await?;
    let project = context.project.id.clone();
    let store = &context.state.executions;
    let observe = |stage: &'static str, error: Option<&Error>| {
        let Some(counter) = &context.state.execution_list_reads else { return };
        if context.request.method() != "GET" {
            return;
        }
        // Classify only the existing ClickHouse HTTP error. Never export its contents.
        let outcome = match error {
            None => "ok",
            Some(e)
                if e.message.starts_with("ClickHouse execution query failed: HTTP ")
                    && e.message.contains("MEMORY_LIMIT_EXCEEDED") =>
            {
                "memory_signature"
            }
            Some(_) => "other_error",
        };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            counter.add(1, &[("stage", stage.into()), ("outcome", outcome.into())]);
        }));
    };

    queries.push(resource_internal_id(&function));
    queries.push(Query::equal("resourceType", ["functions"]));

    let cursor = match cursor_id(&queries)? {
        None => None,
        Some(id) => {
            let result = store.get(&project, &id, roles.as_deref()).await;
            observe("cursor", result.as_ref().err());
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
    observe("page", page.as_ref().err());
    let mut executions = page?;
    let total = if include_total {
        let count = store.count(&project, &filters, LIMIT_COUNT, roles.as_deref()).await;
        observe("count", count.as_ref().err());
        count?
    } else {
        0
    };

    if requested.iter().all(|status| status == "failed") {
        for execution in &mut executions {
            fail_when_timed_out(execution, timeout);
        }
    }
    model::list(context, &EXECUTION, total, &executions, &[], &[])
}
