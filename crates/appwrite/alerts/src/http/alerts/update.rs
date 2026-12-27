use super::COLLECTION;
use crate::http::*;
use crate::{escalations, model::Alert};
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::Audit;
use appwrite_core::platform::params::RequiredBool;
use utopia_database::datetime::Timestamp;
use utopia_validators::object::Boolean;

params! { Params {
    id: param!("alertId", ResourceId(Init::Project), "Alert ID."),
    acknowledged: param!("acknowledged", Acknowledged, "Whether the alert is acknowledged. False undoes an acknowledgement."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/alerts/:alertId",
    namespace: "alerts", name: "updateAlert", sdk: "update",
    scopes: &["alerts.write"],
    audit: Some(Audit { event: "alert.update", resource: "alert/{request.alertId}" }),
    groups: ALERTS, labels: Labels::NONE,
    summary: "Update alert",
    description: "Acknowledge a firing alert, or undo that. Everyone who can read the alert sees who acknowledged it and when. The alert keeps firing until its monitor recovers; a resolved alert keeps its acknowledgement and cannot be changed.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "alert")],
    serve: Ready(action),
);

struct Acknowledged;
impl Input for Acknowledged {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        RequiredBool(Boolean::STRICT).read(context, name)
    }
}
impl Parameter for Acknowledged {
    fn metadata(&self) -> Value {
        json!({"default":false,"validator":"Boolean","example":"1","loose":false})
    }
}

async fn action(ctx: &mut ActionContext<'_>, Params { id, acknowledged }: Params) -> Result<Reply> {
    let extension = ctx.alert_model()?;
    let db = ctx.platform_db()?;
    let mut alert = db.authorization().skip(db.get_document(COLLECTION, &id, Vec::new(), false)).await?;
    if !owned(&alert, "projectInternalId", &ctx.project().sequence) {
        return Err(Error::new(ErrorType::AlertNotFound));
    }
    if alert.string_or_empty("status") != "firing" {
        return Err(Error::new(ErrorType::AlertResolved));
    }
    let was = alert.get("acknowledgedAt").is_some();
    let actor = ctx.user().filter(|_| acknowledged);
    let reader = actor.map(|user| user.id.clone()).unwrap_or_default();
    let name = actor.and_then(|user| user.name.clone()).unwrap_or_default();
    ctx.commit();
    if was != acknowledged {
        let mut changes = Document::default();
        changes
            .put("acknowledgedAt", if acknowledged { Timestamp::now().into() } else { utopia_database::Value::Null });
        changes.put("acknowledgedBy", reader.as_str().into());
        changes.put("acknowledgedByName", name.as_str().into());
        alert = db.authorization().skip(db.update_document(COLLECTION, &id, changes)).await?;
    }
    let is = alert.get("acknowledgedAt").is_some();
    appwrite_notifications::sync_alert(ctx, &db, &id, is, &reader).await?;
    if was != acknowledged {
        alert =
            if acknowledged { escalations::stop(&db, alert).await? } else { escalations::resume(&db, alert).await? };
    }
    if was != alert.get("acknowledgedAt").is_some() {
        ctx.events().event = Some("monitors.[monitorId].alerts.[alertId].update".into());
        ctx.event_param("monitorId", alert.string_or_empty("monitorId"));
        ctx.event_param("alertId", alert.id());
    }
    Ok(ctx.ok(&Alert::answer(&alert, ctx.render(), extension.as_ref())?))
}
