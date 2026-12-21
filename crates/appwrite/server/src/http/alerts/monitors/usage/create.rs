use crate::http::alerts::*;

params! { spec Params {
    param!("monitorId", Field::CustomId, "Monitor ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::Name, "Monitor name. Max length: 128 chars."),
    param!("rules", Field::Rules, "Rules that must all hold for the monitor to fire, as query strings generated with the Query class: one comparing a usage metric, named as the usage endpoints name it (such as `network.outbound` or `databases.operations.reads`), with a threshold in the metric's unit (bytes for storage and bandwidth, MB-seconds for GB-hours, a count otherwise), and optionally `equal` rules on `resourceType` and `resourceId` to watch one database, bucket, function or site instead of the whole project."),
    param!("window", Field::Window, "Seconds a counter metric is summed over, between 60 and 2592000. Gauges compare their latest value."),
    param!("cooldown", Field::Cooldown, "Minimum seconds between two team notifications of this monitor firing, between 300 and 2592000. Events fire on every change between firing and resolved regardless."),
    param!("enabled", Field::Enabled, "Set to false to create the monitor without evaluating it."),
    param!("notify", Field::Notify, "Organization roles whose confirmed members get an email and a console notification when the monitor fires and resolves. Each must be an organization role, such as `owner` or `developer`. Defaults to owners; pass an empty list to rely on the alert events alone."),
    param!("severity", Field::Severity, "How urgent the monitor's alerts are: `info`, `warning`, `error` or `critical`. Critical alerts may be delivered with higher urgency by the notification channels that support it, such as a push that rings through silent mode."),
    param!("escalationId", Field::EscalationId, "ID of an escalation of the organization that notifies the team of this monitor's alerts step by step, until a member acknowledges the alert or it resolves. When set, `notify` is not used. Leave empty to notify the `notify` roles once."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/monitors/usage",
    namespace: "monitors", name: "createUsageMonitor", sdk: "createUsageMonitor",
    scopes: &["monitors.write"], groups: ALERTS, labels: Labels::NONE,
    summary: "Create usage monitor",
    description: "Create a usage monitor. It reads a usage metric of the project, or of one of its databases, buckets, functions or sites, on a schedule, and opens an alert when all its rules hold. Each alert fires the `monitors.[monitorId].alerts.[alertId].create` event when it opens and `.update` when usage recovers, for project webhooks, functions and realtime, and notifies the confirmed members of the `notify` roles by email and in the console, or the steps of the escalation set by `escalationId`.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(201, "monitor")],
    serve: Php,
);
