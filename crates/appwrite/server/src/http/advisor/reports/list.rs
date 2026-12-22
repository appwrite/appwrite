use crate::http::advisor::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reports",
    namespace: "advisor", name: "listReports", sdk: "listReports",
    scopes: &["reports.read"], groups: GROUPS, labels: REPORTS,
    summary: "List reports",
    description: "Get a list of all the project's analyzer reports. You can use the query params to filter your results.\n",
    group: "reports", auth: AUTH, params: Reports, responses: &[ok!("reportList")],
    serve: Php,
);
