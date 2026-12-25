use super::{COLLECTION, organization};
use crate::http::*;
use crate::model::Escalation;

params! { Params {
    id: param!("escalationId", ResourceId(Init::Console), "Escalation ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/escalations/:escalationId",
    namespace: "organization", name: "getEscalation", sdk: "getEscalation",
    scopes: &["escalations.read", "monitors.read"], groups: ESCALATIONS, labels: Labels::NONE,
    summary: "Get escalation",
    description: "Get one of your organization's escalations by its ID.",
    group: "escalations", auth: &["Admin", "Key", "Organization"],
    params: Params, responses: &[(200, "escalation")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let team = organization(ctx).await?;
    let db = ctx.platform_db()?;
    let escalation = stored(&db, COLLECTION, "teamInternalId", &team, &id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::EscalationNotFound))?;

    Ok(ctx.ok(&Escalation::from(&escalation)))
}
