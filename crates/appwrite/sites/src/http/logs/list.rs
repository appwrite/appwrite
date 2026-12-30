//! `GET /v1/sites/:siteId/logs`: `Modules/Sites/Http/Logs/XList.php`.

use php_std::datetime::{DateTime, TzInfo};
use utopia_database::Query;
use utopia_http::{Method as HttpMethod, Response};
use utopia_query::Method;

use appwrite_compute::executions::store::Store;
use appwrite_compute::model::{self, EXECUTION};
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::params::{Bool, ProjectUid, QueryList};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params};

use crate::http::logs::{fail_when_timed_out, site, timeout};
use crate::{GROUPS, LABELS, LOG_READ};
use appwrite_core::database::documents::{is_text, query_text, resource_internal_id};

params! { Params {
    site_id: param!("siteId", ProjectUid, "Site ID."),
    queries: param!("queries", QueryList(&collections::LOGS, "Logs"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: trigger, status, responseStatusCode, duration, requestMethod, requestPath, deploymentId"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = appwrite_core::route!(
    HttpMethod::GET, "/v1/sites/:siteId/logs",
    namespace: "sites",
    name: "listLogs",
    sdk: "listLogs",
    scopes: LOG_READ,
    groups: GROUPS,
    labels: LABELS,
    summary: "List logs",
    description: "Get a list of all site logs. You can use the query params to filter your results.",
    group: "logs",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("executionList")],
    serve: Rust(action),
);

/// `GET /v1/sites/:siteId/logs`: the site's logs. Logs that waited past the site's timeout are
/// `failed`: a filter on `failed` also selects them, and they are shown so unless the caller
/// asked for another status.
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params {
        site_id,
        queries,
        // Skip the count when only the page is requested.
        total: include_total,
    } = params;

    let db = context.db()?;
    let site = site(&db, &site_id).await?;

    let project = context.project().id.clone();
    let store = Store::new(context);
    let mut queries = queries.into_inner();

    queries.push(resource_internal_id(&site));
    queries.push(Query::equal("resourceType", ["sites"]));

    let cursor = match cursor_id(&queries)? {
        None => None,
        Some(id) => {
            let cursor = store.get(&project, &id, None).await?;
            if cursor.is_empty() || !is_text(&cursor, "resourceType", "sites") {
                return Err(Error::with_message(
                    ErrorType::GeneralCursorNotFound,
                    format!("Log '{id}' for the 'cursor' value not found."),
                ));
            }
            set_cursor(&mut queries, cursor.clone());
            Some(cursor)
        }
    };

    let timeout = timeout(&site);
    let threshold = DateTime::new(format!("-{timeout} seconds").as_bytes(), None, &TzInfo::utc())
        .map(|date| utopia_database::datetime::format(&date))
        .map_err(|e| Error::internal(e.message().to_string()))?;

    let is_status = |query: &Query| query.method() == Method::Equal && query.attribute() == "status";
    let requested: Vec<String> = queries
        .iter()
        .filter(|query| is_status(query))
        .flat_map(|query| query.values().values().map(query_text))
        .collect();
    if let Some(index) =
        queries.iter().position(|query| is_status(query) && query.values().values().any(|v| query_text(v) == "failed"))
    {
        let query = queries[index].clone();
        queries[index] = Query::or([
            query,
            Query::and([Query::equal("status", ["waiting", "processing"]), Query::created_before(threshold.as_str())]),
        ]);
    }

    let filters = Query::group_by_type(&queries)?.filters;
    let mut logs = store.find(&project, &queries, cursor.as_ref(), None).await?;
    let total = if include_total { store.count(&project, &filters, LIMIT_COUNT, None).await? } else { 0 };

    if requested.iter().all(|status| status == "failed") {
        for log in &mut logs {
            fail_when_timed_out(log, timeout);
        }
    }

    model::render_list(context.render(), &EXECUTION, total, &logs, &[], &[])
}
