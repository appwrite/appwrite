use appwrite_core::database::unique_id;
use appwrite_core::platform::Audit;
use utopia_database::Kind;

use crate::http::monitors::{
    COLLECTION, Cooldown, Enabled, EscalationId, Level, Name, NewId, Notify, RuleList, USAGE, Window, check_escalation,
    resolve_resource, search, set_rules, texts,
};
use crate::http::*;
use crate::model::Monitor;
use crate::rules::Rules;
use crate::schedules;

params! { Params {
    id: param!("monitorId", NewId, "Monitor ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", Name, "Monitor name. Max length: 128 chars."),
    rules: param!("rules", RuleList, "Rules that must all hold for the monitor to fire, as query strings generated with the Query class: one comparing a usage metric, named as the usage endpoints name it (such as `network.outbound` or `databases.operations.reads`), with a threshold in the metric's unit (bytes for storage and bandwidth, MB-seconds for GB-hours, a count otherwise), and optionally `equal` rules on `resourceType` and `resourceId` to watch one database, bucket, function or site instead of the whole project."),
    window: param!("window", Window, "Seconds a counter metric is summed over, between 60 and 2592000. Gauges compare their latest value."),
    cooldown: param!("cooldown", Cooldown, "Minimum seconds between two team notifications of this monitor firing, between 300 and 2592000. Events fire on every change between firing and resolved regardless."),
    enabled: param!("enabled", Enabled, "Set to false to create the monitor without evaluating it."),
    notify: param!("notify", Notify, "Organization roles whose confirmed members get an email and a console notification when the monitor fires and resolves. Each must be an organization role, such as `owner` or `developer`. Defaults to owners; pass an empty list to rely on the alert events alone."),
    severity: param!("severity", Level, "How urgent the monitor's alerts are: `info`, `warning`, `error` or `critical`. Critical alerts may be delivered with higher urgency by the notification channels that support it, such as a push that rings through silent mode."),
    escalation_id: param!("escalationId", EscalationId, "ID of an escalation of the organization that notifies the team of this monitor's alerts step by step, until a member acknowledges the alert or it resolves. When set, `notify` is not used. Leave empty to notify the `notify` roles once."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/monitors/usage",
    namespace: "monitors", name: "createUsageMonitor", sdk: "createUsageMonitor",
    scopes: &["monitors.write"],
    audit: Some(Audit { event: "monitor.create", resource: "monitor/{response.$id}" }),
    groups: ALERTS, labels: Labels::NONE,
    summary: "Create usage monitor",
    description: "Create a usage monitor. It reads a usage metric of the project, or of one of its databases, buckets, functions or sites, on a schedule, and opens an alert when all its rules hold. Each alert fires the `monitors.[monitorId].alerts.[alertId].create` event when it opens and `.update` when usage recovers, for project webhooks, functions and realtime, and notifies the confirmed members of the `notify` roles by email and in the console, or the steps of the escalation set by `escalationId`.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(201, "monitor")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, name, rules, window, cooldown, enabled, notify, severity, escalation_id } = params;

    let extension = ctx.monitor_model()?;
    let rules = Rules::parse(&rules, ctx.alert_registry())?;
    let db = ctx.platform_db()?;
    check_escalation(&db, &ctx.project().team_internal_id, &escalation_id).await?;
    let (resource_id, resource_internal_id) = resolve_resource(ctx, &rules).await?;

    let id = if id == "unique()" { unique_id() } else { id };
    let project = ctx.project();

    let mut monitor = Document::default();
    // A chosen ID is unique within its project.
    monitor.put("$id", stored_id(&project.sequence, &id).as_str().into());
    monitor.put("$permissions", texts(&[]));
    monitor.put("monitorId", id.as_str().into());
    monitor.put("name", name.as_str().into());
    monitor.put("teamId", project.team_id.as_deref().unwrap_or_default().into());
    monitor.put("teamInternalId", project.team_internal_id.as_str().into());
    monitor.put("projectId", project.id.as_str().into());
    monitor.put("projectInternalId", project.sequence.as_str().into());
    monitor.put("region", project.region.as_str().into());
    monitor.put("type", USAGE.into());
    set_rules(&mut monitor, &rules, &resource_id, &resource_internal_id);
    monitor.put("window", window.into());
    monitor.put("cooldown", cooldown.into());
    monitor.put("notify", texts(&notify));
    monitor.put("escalationId", escalation_id.as_str().into());
    monitor.put("severity", severity.as_str().into());
    monitor.put("enabled", enabled.into());
    monitor.put("status", "ok".into());
    let found = search([&id, &name, &rules.metric, &rules.resource_type, &resource_id]);
    monitor.put("search", found.as_str().into());

    ctx.commit();
    let monitor = match db.authorization().skip(db.create_document(COLLECTION, monitor)).await {
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::MonitorAlreadyExists)),
        created => created?,
    };
    schedules::write(&db, &monitor).await?;

    Ok(ctx.created(&Monitor::answer(&monitor, ctx.render(), extension.as_ref())?))
}
