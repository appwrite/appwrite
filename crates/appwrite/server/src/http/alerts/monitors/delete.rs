use crate::http::alerts::*;

params! { spec Params {
    param!("monitorId", Field::Id, "Monitor ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/monitors/:monitorId",
    namespace: "monitors", name: "deleteMonitor", sdk: "delete",
    scopes: &["monitors.write"], groups: ALERTS, labels: Labels::NONE,
    summary: "Delete monitor",
    description: "Delete a monitor by its unique ID. It stops being evaluated; an alert it is firing is resolved and kept with the rest of its alert history.",
    auth: &["Admin", "Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
