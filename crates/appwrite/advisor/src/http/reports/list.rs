use std::collections::HashMap;

use crate::http::*;

params! { Params {
    queries: param!("queries", ListQueries(&collections::REPORTS, "Reports"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: appId, type, targetType, target, analyzedAt"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reports",
    namespace: "advisor", name: "listReports", sdk: "listReports",
    scopes: &["reports.read"], groups: GROUPS, labels: REPORTS,
    summary: "List reports",
    description: "Get a list of all the project's analyzer reports. You can use the query params to filter your results.\n",
    group: "reports", auth: AUTH, params: Params, responses: &[ok!("reportList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        mut queries,
        total,
    } = params;

    let project = ctx.project().sequence.as_str();
    let db = ctx.platform_db()?;

    queries.push(Query::equal("projectInternalId", [project]));
    let cursor =
        queries.resolve_cursor::<Report>(&db, REPORTS_COLLECTION, "Report", |report| report.belongs_to(project));
    db.skip_filters(Some(INSIGHTS_FILTER), cursor).await?;

    let page = queries.find_page::<Report>(&db, REPORTS_COLLECTION, total);
    let (mut reports, total) = db.skip_filters(Some(INSIGHTS_FILTER), page).await?;

    if !reports.is_empty() {
        // One read for the whole page: its limit is shared by the page's reports.
        let sequences: Vec<&str> = reports.iter().map(|report| report.sequence.as_str()).collect();
        let found: Vec<Insight> = documents::find(
            &db,
            INSIGHTS_COLLECTION,
            vec![
                Query::equal("projectInternalId", [project]),
                Query::equal("reportInternalId", sequences),
                Query::limit(LIMIT_SUBQUERY),
            ],
        )
        .await?;

        let mut insights: HashMap<String, Vec<Insight>> = HashMap::new();
        for insight in found {
            insights.entry(insight.report.clone()).or_default().push(insight);
        }
        for report in &mut reports {
            report.insights = insights.remove(&report.sequence).unwrap_or_default();
        }
    }

    Ok(ctx.ok(&ReportList { total, reports }))
}
