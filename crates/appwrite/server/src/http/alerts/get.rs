use crate::http::alerts::*;

params! { spec Params {
    param!("alertId", Field::Id, "Alert ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/alerts/:alertId",
    namespace: "alerts", name: "getAlert", sdk: "get",
    scopes: &["alerts.read"], groups: ALERTS, labels: Labels::NONE,
    summary: "Get alert",
    description: "Get an alert by its unique ID: the monitor that raised it, when it fired and resolved, and the readings while it fired.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "alert")],
    serve: Php,
);
