use crate::http::*;

params! { Params {
    id: param!("reportId", PlatformUid, "Report ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reports/:reportId",
    namespace: "advisor", name: "getReport", sdk: "getReport",
    scopes: &["reports.read"], groups: GROUPS, labels: REPORTS,
    summary: "Get report",
    description: "Get an analyzer report by its unique ID. The response includes the report's metadata and the nested insights it produced.\n",
    group: "reports", auth: AUTH, params: Params, responses: &[ok!("report")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let db = ctx.platform_db()?;
    let mut report = report(ctx, &db, &id).await?;

    let queries = vec![
        Query::equal("projectInternalId", [ctx.project().sequence.as_str()]),
        Query::equal("reportInternalId", [report.sequence.as_str()]),
        Query::limit(LIMIT_SUBQUERY),
    ];
    report.insights = documents::find(&db, INSIGHTS_COLLECTION, queries).await?;

    Ok(ctx.ok(&report))
}
