use crate::http::alerts::*;

params! { spec Params {
    param!("escalationId", Field::Id, "Escalation ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/organization/escalations/:escalationId",
    namespace: "organization", name: "deleteEscalation", sdk: "deleteEscalation",
    scopes: &["escalations.write", "monitors.write"], groups: ESCALATIONS, labels: Labels::NONE,
    summary: "Delete escalation",
    description: "Delete an escalation. An escalation that a monitor uses cannot be deleted: move the monitor to another escalation or to `notify` roles first. Open alerts keep the steps they started with.",
    group: "escalations", auth: &["Admin", "Key", "Organization"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
