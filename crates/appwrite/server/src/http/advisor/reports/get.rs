use crate::http::advisor::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reports/:reportId",
    namespace: "advisor", name: "getReport", sdk: "getReport",
    scopes: &["reports.read"], groups: GROUPS, labels: REPORTS,
    summary: "Get report",
    description: "Get an analyzer report by its unique ID. The response includes the report's metadata and the nested insights it produced.\n",
    group: "reports", auth: AUTH, params: Report, responses: &[ok!("report")],
    serve: Php,
);
