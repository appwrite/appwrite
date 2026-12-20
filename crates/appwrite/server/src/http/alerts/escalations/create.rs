use crate::http::alerts::*;

params! { spec Params {
    param!("escalationId", Field::CustomId, "Escalation ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::Name, "Escalation name. Max length: 128 chars."),
    param!("steps", Field::Steps, "Steps notified in order while nobody acknowledges the alert. Each step is an object with `delay` (seconds to wait before the step, 0 to 2592000, default 0), `roles` (organization roles such as `owner` or `developer`) and `userIds` (organization members who accepted their invitation). A step names each role and member at most once and needs at least one of `roles` or `userIds`. Maximum of 100 steps."),
    param!("repeat", Field::Repeat, "How many more times the steps run from the first while nobody acknowledges the alert, between 0 and 9. Each round starts a monitor's cooldown after the last step."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/organization/escalations",
    namespace: "organization", name: "createEscalation", sdk: "createEscalation",
    scopes: &["escalations.write", "monitors.write"], groups: ESCALATIONS, labels: Labels::NONE,
    summary: "Create escalation",
    description: "Create an escalation for your organization. A monitor using it notifies the escalation's steps one after another while its alert fires, each by email, push and in the console, until a member acknowledges the alert or it resolves. Each step waits its `delay` in seconds, after the alert fires for the first step and after the previous step for the others, then notifies the members holding its `roles` and those named in `userIds`. With `repeat`, the steps run again from the first, a monitor's cooldown after the last step.",
    group: "escalations", auth: &["Admin", "Key", "Organization"],
    params: Params, responses: &[(201, "escalation")],
    serve: Php,
);
