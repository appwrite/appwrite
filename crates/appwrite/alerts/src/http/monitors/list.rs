use super::COLLECTION;
use crate::http::*;
use crate::model::{Monitor, MonitorList};

params! { Params {
    queries: param!("queries", ListQueries(Init::Project, QueryList(&collections::MONITORS, "MonitorsQueries")), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, type, resourceType, resourceId, enabled, severity, escalationId, status, evaluatedAt, triggeredAt, search"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/monitors",
    namespace: "monitors", name: "listMonitors", sdk: "list",
    scopes: &["monitors.read"], groups: ALERTS, labels: Labels::NONE,
    summary: "List monitors",
    description: "Get a list of the project's monitors of every type. Use queries to filter by type, resource, severity or status, and `Query.search('search', term)` to search monitor IDs, names, metrics and resources.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "monitorList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { queries, total } = params;

    let project = ctx.project().sequence.clone();
    let db = ctx.platform_db()?;
    let mut queries = queries.into_inner();
    queries.iter_mut().for_each(|query| chosen_ids(query, "monitorId"));
    queries.push(Query::equal("projectInternalId", [project.as_str()]));

    // The cursor carries the chosen ID.
    if let Some(id) = cursor_id(&queries)? {
        let cursor = stored(&db, COLLECTION, "projectInternalId", &project, &id)
            .await?
            .ok_or_else(|| cursor_not_found("Monitor", &id))?;
        set_cursor(&mut queries, cursor);
    }

    let (page, total) = db.authorization().skip(ctx.search(&db, COLLECTION, queries, total)).await?;
    let extension = ctx.monitor_model()?;
    let render = ctx.render();
    let monitors =
        page.iter().map(|monitor| Monitor::answer(monitor, render, extension.as_ref())).collect::<Result<_>>()?;

    Ok(ctx.ok(&MonitorList { total, monitors }))
}
