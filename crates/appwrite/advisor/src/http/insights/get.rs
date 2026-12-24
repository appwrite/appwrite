use crate::http::*;

params! { Params {
    report_id: param!("reportId", PlatformUid, "Parent report ID."),
    id: param!("insightId", PlatformUid, "Insight ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reports/:reportId/insights/:insightId",
    namespace: "advisor", name: "getInsight", sdk: "getInsight",
    scopes: &["insights.read"], groups: GROUPS, labels: INSIGHTS,
    summary: "Get insight", description: "Get an insight by its unique ID, scoped to its parent report.\n",
    group: "insights", auth: AUTH, params: Params, responses: &[ok!("insight")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { report_id, id } = params;

    let db = ctx.platform_db()?;
    let report = report(ctx, &db, &report_id).await?;

    let project = ctx.project().sequence.as_str();
    let insight = documents::get::<Insight>(&db, INSIGHTS_COLLECTION, &id)
        .await?
        .filter(|insight| insight.belongs_to(project, &report))
        .ok_or_else(|| Error::new(ErrorType::InsightNotFound))?;

    Ok(ctx.ok(&insight))
}
