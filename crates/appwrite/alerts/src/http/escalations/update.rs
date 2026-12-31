use appwrite_core::platform::Audit;

use super::{COLLECTION, NewName, NewRepeat, NewSteps, named_organization, parse_steps, search, steps};
use crate::http::*;
use crate::model::Escalation;

params! { Params {
    id: param!("escalationId", ResourceId(Init::Console), "Escalation ID."),
    name: param!("name", NewName, "Escalation name. Max length: 128 chars."),
    steps: param!("steps", NewSteps, "Steps notified in order while nobody acknowledges the alert. Each step is an object with `delay` (seconds to wait before the step, 0 to 2592000, default 0), `roles` (organization roles such as `owner` or `developer`) and `userIds` (organization members who accepted their invitation). A step names each role and member at most once and needs at least one of `roles` or `userIds`. Maximum of 100 steps."),
    repeat: param!("repeat", NewRepeat, "How many more times the steps run from the first while nobody acknowledges the alert, between 0 and 9. Each round starts a monitor's cooldown after the last step."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/organization/escalations/:escalationId",
    namespace: "organization", name: "updateEscalation", sdk: "updateEscalation",
    scopes: &["escalations.write", "monitors.write"],
    audit: Some(Audit { event: "escalation.update", resource: "escalation/{request.escalationId}" }),
    groups: ESCALATIONS, labels: Labels::NONE,
    summary: "Update escalation",
    description: "Update an escalation's name, steps or repeats; what you leave out stays as it is. Alerts already escalating keep the steps they started with; the next alert uses the new ones.",
    group: "escalations", auth: &["Admin", "Key", "Organization"],
    params: Params, responses: &[(200, "escalation")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, name, steps, repeat } = params;

    let (_, team) = named_organization(ctx).await?;
    let db = ctx.platform_db()?;
    let mut escalation = stored(&db, COLLECTION, "teamInternalId", &team, &id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::EscalationNotFound))?;

    let mut changes = Document::default();
    if let Some(steps) = &steps {
        let steps = parse_steps(&db, &team, steps, ctx.alert_registry().roles).await?;
        changes.put("steps", utopia_database::Value::from_json(&steps::stored(&steps)));
    }
    if let Some(repeat) = repeat {
        changes.put("repeat", utopia_database::Value::Int(repeat));
    }
    if let Some(name) = &name {
        let chosen = escalation.get("escalationId").map(to_text).unwrap_or_default();
        changes.put("name", name.as_str().into());
        changes.put("search", search(&chosen, name).as_str().into());
    }

    if !changes.is_empty() {
        ctx.commit();
        let key = escalation.id().to_owned();
        escalation = db.authorization().skip(db.update_document(COLLECTION, &key, changes)).await?;
    }

    Ok(ctx.ok(&Escalation::from(&escalation)))
}
