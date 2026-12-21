use crate::http::alerts::*;

params! { spec Params {
    param!("escalationId", Field::Id, "Escalation ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/escalations/:escalationId",
    namespace: "organization", name: "getEscalation", sdk: "getEscalation",
    scopes: &["escalations.read", "monitors.read"], groups: ESCALATIONS, labels: Labels::NONE,
    summary: "Get escalation",
    description: "Get one of your organization's escalations by its ID.",
    group: "escalations", auth: &["Admin", "Key", "Organization"],
    params: Params, responses: &[(200, "escalation")],
    serve: Php,
);
