use crate::http::advisor::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reports/:reportId/insights/:insightId",
    namespace: "advisor", name: "getInsight", sdk: "getInsight",
    scopes: &["insights.read"], groups: GROUPS, labels: INSIGHTS,
    summary: "Get insight", description: "Get an insight by its unique ID, scoped to its parent report.\n",
    group: "insights", auth: AUTH, params: Insight, responses: &[ok!("insight")],
    serve: Php,
);
