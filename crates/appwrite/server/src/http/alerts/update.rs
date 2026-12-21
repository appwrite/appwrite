use crate::http::alerts::*;

params! { spec Params {
    param!("alertId", Field::Id, "Alert ID."),
    param!("acknowledged", Field::Acknowledged, "Whether the alert is acknowledged. False undoes an acknowledgement."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/alerts/:alertId",
    namespace: "alerts", name: "updateAlert", sdk: "update",
    scopes: &["alerts.write"], groups: ALERTS, labels: Labels::NONE,
    summary: "Update alert",
    description: "Acknowledge a firing alert, or undo that. Everyone who can read the alert sees who acknowledged it and when. The alert keeps firing until its monitor recovers; a resolved alert keeps its acknowledgement and cannot be changed.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "alert")],
    serve: Php,
);
