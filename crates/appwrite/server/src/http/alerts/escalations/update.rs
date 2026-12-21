use crate::http::alerts::*;

params! { spec Params {
    param!("escalationId", Field::Id, "Escalation ID."),
    param!("name", Field::UpdateName, "Escalation name. Max length: 128 chars."),
    param!("steps", Field::UpdateSteps, "Steps notified in order while nobody acknowledges the alert. Each step is an object with `delay` (seconds to wait before the step, 0 to 2592000, default 0), `roles` (organization roles such as `owner` or `developer`) and `userIds` (organization members who accepted their invitation). A step names each role and member at most once and needs at least one of `roles` or `userIds`. Maximum of 100 steps."),
    param!("repeat", Field::UpdateRepeat, "How many more times the steps run from the first while nobody acknowledges the alert, between 0 and 9. Each round starts a monitor's cooldown after the last step."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/organization/escalations/:escalationId",
    namespace: "organization", name: "updateEscalation", sdk: "updateEscalation",
    scopes: &["escalations.write", "monitors.write"], groups: ESCALATIONS, labels: Labels::NONE,
    summary: "Update escalation",
    description: "Update an escalation's name, steps or repeats; what you leave out stays as it is. Alerts already escalating keep the steps they started with; the next alert uses the new ones.",
    group: "escalations", auth: &["Admin", "Key", "Organization"],
    params: Params, responses: &[(200, "escalation")],
    serve: Php,
);
