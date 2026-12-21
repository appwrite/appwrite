use crate::http::alerts::*;

params! { spec Params {
    param!("monitorId", Field::Id, "Monitor ID."),
    param!("name", Field::UpdateName, "Monitor name. Max length: 128 chars."),
    param!("rules", Field::UpdateRules, "Rules that must all hold for the monitor to fire, as query strings generated with the Query class: one comparing a usage metric, named as the usage endpoints name it (such as `network.outbound` or `databases.operations.reads`), with a threshold in the metric's unit (bytes for storage and bandwidth, MB-seconds for GB-hours, a count otherwise), and optionally `equal` rules on `resourceType` and `resourceId` to watch one database, bucket, function or site instead of the whole project. Replaces the current rules."),
    param!("window", Field::UpdateWindow, "Seconds a counter metric is summed over, between 60 and 2592000. Gauges compare their latest value."),
    param!("cooldown", Field::UpdateCooldown, "Minimum seconds between two team notifications of this monitor firing, between 300 and 2592000. Events fire on every change between firing and resolved regardless."),
    param!("enabled", Field::UpdateEnabled, "Whether the monitor is evaluated."),
    param!("notify", Field::UpdateNotify, "Organization roles whose confirmed members get an email and a console notification when the monitor fires and resolves. Each must be an organization role, such as `owner` or `developer`. Pass an empty list to rely on the alert events alone; pass null or omit to keep the current roles."),
    param!("severity", Field::UpdateSeverity, "How urgent the monitor's alerts are: `info`, `warning`, `error` or `critical`. Critical alerts may be delivered with higher urgency by the notification channels that support it, such as a push that rings through silent mode. Omit to keep the current one."),
    param!("escalationId", Field::UpdateEscalationId, "ID of an escalation of the organization that notifies the team of this monitor's alerts step by step, until a member acknowledges the alert or it resolves. When set, `notify` is not used. Pass an empty string to go back to the `notify` roles; pass null or omit to keep the current one."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/monitors/usage/:monitorId",
    namespace: "monitors", name: "updateUsageMonitor", sdk: "updateUsageMonitor",
    scopes: &["monitors.write"], groups: ALERTS, labels: Labels::NONE,
    summary: "Update usage monitor",
    description: "Update a usage monitor by its unique ID. Only the parameters passed change; the monitor's state and its open alert are kept. Passing `rules` replaces all of them.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "monitor")],
    serve: Php,
);
