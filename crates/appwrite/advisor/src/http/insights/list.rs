use crate::http::*;

params! { Params {
    report_id: param!("reportId", PlatformUid, "Parent report ID."),
    queries: param!("queries", ListQueries(&collections::INSIGHTS, "Insights"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: type, severity, status, resourceType, resourceId, parentResourceType, parentResourceId, analyzedAt, dismissedAt, dismissedBy"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reports/:reportId/insights",
    namespace: "advisor", name: "listInsights", sdk: "listInsights",
    scopes: &["insights.read"], groups: GROUPS, labels: INSIGHTS,
    summary: "List insights",
    description: "List the insights produced under a single analyzer report. You can use the query params to filter your results further.\n",
    group: "insights", auth: AUTH, params: Params, responses: &[ok!("insightList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        report_id,
        mut queries,
        total,
    } = params;

    let db = ctx.platform_db()?;
    let report = report(ctx, &db, &report_id).await?;

    let project = ctx.project().sequence.as_str();
    queries.push(Query::equal("projectInternalId", [project]));
    queries.push(Query::equal("reportInternalId", [report.sequence.as_str()]));
    queries
        .resolve_cursor::<Insight>(&db, INSIGHTS_COLLECTION, "Insight", |insight| insight.belongs_to(project, &report))
        .await?;

    let (insights, total) = queries.find_page::<Insight>(&db, INSIGHTS_COLLECTION, total).await?;

    Ok(ctx.ok(&InsightList { total, insights }))
}
