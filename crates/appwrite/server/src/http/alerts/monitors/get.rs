use crate::http::alerts::*;

params! { spec Params {
    param!("monitorId", Field::Id, "Monitor ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/monitors/:monitorId",
    namespace: "monitors", name: "getMonitor", sdk: "get",
    scopes: &["monitors.read"], groups: ALERTS, labels: Labels::NONE,
    summary: "Get monitor",
    description: "Get a monitor by its unique ID, with its state as of its last evaluation.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "monitor")],
    serve: Php,
);
