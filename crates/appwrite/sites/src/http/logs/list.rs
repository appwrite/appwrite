//! `GET /v1/sites/:siteId/logs`: `Modules/Sites/Http/Logs/XList.php`.

use php_std::datetime::{DateTime, TzInfo};
use utopia_database::Query;
use utopia_http::Response;
use utopia_query::Method;

use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::{LIMIT_COUNT, collections};
use appwrite_core::platform::{Context, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_functions::model::{self, EXECUTION};

use crate::LOG_READ;
use crate::http::logs::{fail_when_timed_out, site, timeout};
use appwrite_core::database::documents::{is_text, query_text, resource_internal_id};
use appwrite_core::validators::uid_for;

pub const ROUTE: Route = route!(
    GET "/v1/sites/:siteId/logs",
    name: "listLogs",
    sdk: "listLogs",
    scopes: LOG_READ,
    usage: "",
    action: action
);

/// `GET /v1/sites/:siteId/logs`: the site's logs. Logs that waited past the site's timeout are
/// `failed`: a filter on `failed` also selects them, and they are shown so unless the caller
/// asked for another status.
pub async fn action(context: &mut Context) -> Result<Response> {
    let db = context.db()?;
    let site_id = context.required_str("siteId", &uid_for(&db))?;
    let mut queries = context.queries(&collections::LOGS)?;
    let include_total = context.optional_bool("total", true)?;
    let site = site(&db, &site_id).await?;
    let project = context.project.id.clone();
    let store = &context.state.executions;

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
    model::list(context, &EXECUTION, total, &logs, &[], &[])
}
