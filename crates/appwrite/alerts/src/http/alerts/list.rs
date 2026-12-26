use super::COLLECTION;
use crate::http::*;
use crate::model::{Alert, AlertList};

params! { Params {
    queries: param!("queries", ListQueries(Init::Project, QueryList(&collections::MONITOR_ALERTS, "AlertsQueries")), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: monitorId, name, status, type, resourceType, resourceId, metric, resolvedAt, severity, acknowledgedAt, escalationId, search"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/alerts",
    namespace: "alerts", name: "listAlerts", sdk: "list",
    scopes: &["alerts.read"], groups: ALERTS, labels: Labels::NONE,
    summary: "List alerts",
    description: "Get a list of the alerts the project's monitors raised, open and resolved. An alert is created when a monitor starts firing and resolved when it recovers. Use queries to filter by monitor, status, type or resource, order by `$createdAt` for the latest first, and `Query.search('search', term)` to search alert and monitor IDs, names and metrics.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "alertList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { queries, total } = params;

    let project = ctx.project().sequence.clone();
    let db = ctx.platform_db()?;
    let authorization = db.authorization();
    let mut queries = queries.into_inner();
    queries.push(Query::equal("projectInternalId", [project.as_str()]));

    if let Some(id) = cursor_id(&queries)? {
        let lookup = vec![Query::equal("$id", [id.as_str()]), Query::equal("projectInternalId", [project.as_str()])];
        let cursor = authorization.skip(db.find_one(COLLECTION, lookup)).await?;
        if cursor.is_empty() {
            return Err(cursor_not_found("Alert", &id));
        }
        set_cursor(&mut queries, cursor);
    }

    let (page, total) = authorization.skip(ctx.search(&db, COLLECTION, queries, total)).await?;
    let extension = ctx.alert_model()?;
    let render = ctx.render();
    let alerts = page.iter().map(|alert| Alert::answer(alert, render, extension.as_ref())).collect::<Result<_>>()?;

    Ok(ctx.ok(&AlertList { total, alerts }))
}
