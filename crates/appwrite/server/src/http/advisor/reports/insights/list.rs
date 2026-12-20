use crate::http::advisor::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reports/:reportId/insights",
    namespace: "advisor", name: "listInsights", sdk: "listInsights",
    scopes: &["insights.read"], groups: GROUPS, labels: INSIGHTS,
    summary: "List insights",
    description: "List the insights produced under a single analyzer report. You can use the query params to filter your results further.\n",
    group: "insights", auth: AUTH, params: Insights, responses: &[ok!("insightList")],
    serve: Php,
);
