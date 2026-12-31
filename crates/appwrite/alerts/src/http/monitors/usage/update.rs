use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::Audit;

use crate::http::monitors::{
    COLLECTION, NewCooldown, NewEnabled, NewEscalationId, NewLevel, NewName, NewNotify, NewRules, NewWindow, USAGE,
    check_escalation, resolve_resource, search, set_rules, texts,
};
use crate::http::*;
use crate::model::Monitor;
use crate::rules::Rules;
use crate::schedules;

params! { Params {
    id: param!("monitorId", ResourceId(Init::Project), "Monitor ID."),
    name: param!("name", NewName, "Monitor name. Max length: 128 chars."),
    rules: param!("rules", NewRules, "Rules that must all hold for the monitor to fire, as query strings generated with the Query class: one comparing a usage metric, named as the usage endpoints name it (such as `network.outbound` or `databases.operations.reads`), with a threshold in the metric's unit (bytes for storage and bandwidth, MB-seconds for GB-hours, a count otherwise), and optionally `equal` rules on `resourceType` and `resourceId` to watch one database, bucket, function or site instead of the whole project. Replaces the current rules."),
    window: param!("window", NewWindow, "Seconds a counter metric is summed over, between 60 and 2592000. Gauges compare their latest value."),
    cooldown: param!("cooldown", NewCooldown, "Minimum seconds between two team notifications of this monitor firing, between 300 and 2592000. Events fire on every change between firing and resolved regardless."),
    enabled: param!("enabled", NewEnabled, "Whether the monitor is evaluated."),
    notify: param!("notify", NewNotify, "Organization roles whose confirmed members get an email and a console notification when the monitor fires and resolves. Each must be an organization role, such as `owner` or `developer`. Pass an empty list to rely on the alert events alone; pass null or omit to keep the current roles."),
    severity: param!("severity", NewLevel, "How urgent the monitor's alerts are: `info`, `warning`, `error` or `critical`. Critical alerts may be delivered with higher urgency by the notification channels that support it, such as a push that rings through silent mode. Omit to keep the current one."),
    escalation_id: param!("escalationId", NewEscalationId, "ID of an escalation of the organization that notifies the team of this monitor's alerts step by step, until a member acknowledges the alert or it resolves. When set, `notify` is not used. Pass an empty string to go back to the `notify` roles; pass null or omit to keep the current one."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/monitors/usage/:monitorId",
    namespace: "monitors", name: "updateUsageMonitor", sdk: "updateUsageMonitor",
    scopes: &["monitors.write"],
    audit: Some(Audit { event: "monitor.update", resource: "monitor/{response.$id}" }),
    groups: ALERTS, labels: Labels::NONE,
    summary: "Update usage monitor",
    description: "Update a usage monitor by its unique ID. Only the parameters passed change; the monitor's state and its open alert are kept. Passing `rules` replaces all of them.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "monitor")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, name, rules, window, cooldown, enabled, notify, severity, escalation_id } = params;

    let extension = ctx.monitor_model()?;
    let project = ctx.project().sequence.clone();
    let db = ctx.platform_db()?;
    let mut monitor = stored(&db, COLLECTION, "projectInternalId", &project, &id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::MonitorNotFound))?;
    if let Some(escalation_id) = &escalation_id {
        check_escalation(&db, &ctx.project().team_internal_id, escalation_id).await?;
    }

    let kind = monitor.string_or_empty("type");
    if kind != USAGE {
        return Err(Error::with_message(
            ErrorType::MonitorTypeMismatch,
            format!("Monitor '{id}' is a {kind} monitor, not a {USAGE} monitor."),
        ));
    }

    // Only what is passed changes: the monitor's state and its open alert are kept.
    let mut changes = Document::default();
    if let Some(rules) = rules {
        let rules = Rules::parse(&rules, ctx.alert_registry())?;
        let (resource_id, resource_internal_id) = resolve_resource(ctx, &rules).await?;
        set_rules(&mut changes, &rules, &resource_id, &resource_internal_id);
    }
    if let Some(name) = name {
        changes.put("name", name.as_str().into());
    }
    if let Some(window) = window {
        changes.put("window", window.into());
    }
    if let Some(cooldown) = cooldown {
        changes.put("cooldown", cooldown.into());
    }
    if let Some(enabled) = enabled {
        changes.put("enabled", enabled.into());
    }
    if let Some(notify) = notify {
        changes.put("notify", texts(&notify));
    }
    if let Some(severity) = severity {
        changes.put("severity", severity.as_str().into());
    }
    if let Some(escalation_id) = escalation_id {
        changes.put("escalationId", escalation_id.as_str().into());
    }

    if !changes.is_empty() {
        let current = |key: &str| changes.string(key).unwrap_or_else(|| monitor.string_or_empty(key));
        let found = search([
            &monitor.string_or_empty("monitorId"),
            &current("name"),
            &current("metric"),
            &current("resourceType"),
            &current("resourceId"),
        ]);
        changes.put("search", found.as_str().into());

        ctx.commit();
        monitor = db.authorization().skip(db.update_document(COLLECTION, monitor.id(), changes)).await?;
        schedules::write(&db, &monitor).await?;
    }

    Ok(ctx.ok(&Monitor::answer(&monitor, ctx.render(), extension.as_ref())?))
}
