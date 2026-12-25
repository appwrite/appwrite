use appwrite_core::platform::Audit;

use super::{COLLECTION, named_organization};
use crate::http::*;

params! { Params {
    id: param!("escalationId", ResourceId(Init::Console), "Escalation ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/organization/escalations/:escalationId",
    namespace: "organization", name: "deleteEscalation", sdk: "deleteEscalation",
    scopes: &["escalations.write", "monitors.write"],
    audit: Some(Audit { event: "escalation.delete", resource: "escalation/{request.escalationId}" }),
    groups: ESCALATIONS, labels: Labels::NONE,
    summary: "Delete escalation",
    description: "Delete an escalation. An escalation that a monitor uses cannot be deleted: move the monitor to another escalation or to `notify` roles first. Open alerts keep the steps they started with.",
    group: "escalations", auth: &["Admin", "Key", "Organization"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let (_, team) = named_organization(ctx).await?;
    let db = ctx.platform_db()?;
    let escalation = stored(&db, COLLECTION, "teamInternalId", &team, &id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::EscalationNotFound))?;

    // Only this organization's monitors hold the escalation: a project moved to another
    // organization keeps its monitors' escalation ID, which means nothing there.
    let queries = vec![Query::equal("escalationId", [id.as_str()]), Query::equal("teamInternalId", [team.as_str()])];
    let monitor = db.authorization().skip(db.find_one("monitors", queries)).await?;
    if !monitor.is_empty() {
        let monitor = monitor.get("monitorId").map(to_text).unwrap_or_default();
        return Err(Error::with_message(
            ErrorType::EscalationInUse,
            format!("Escalation '{id}' is used by monitor '{monitor}'."),
        ));
    }

    ctx.commit();
    db.authorization().skip(db.delete_document(COLLECTION, escalation.id())).await?;

    Ok(ctx.no_content())
}
