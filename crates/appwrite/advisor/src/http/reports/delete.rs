use crate::http::*;

params! { spec Params {
    param!("reportId", PlatformUid, "Report ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/reports/:reportId",
    namespace: "advisor", name: "deleteReport", sdk: "deleteReport",
    scopes: &["reports.write"], event: Some("reports.[reportId].delete"),
    audit: Some(Audit { event: "report.delete", resource: "report/{request.reportId}" }),
    groups: GROUPS, labels: DELETE,
    summary: "Delete report",
    description: "Delete an analyzer report by its unique ID. Nested insights and CTA metadata are removed asynchronously by the deletes worker.\n",
    group: "reports", auth: AUTH, content_type: "", params: Params, responses: &[(204, "none")],
    serve: Php,
);
