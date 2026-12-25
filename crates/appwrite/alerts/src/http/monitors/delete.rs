use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::Audit;
use utopia_database::datetime::Timestamp;

use super::COLLECTION;
use crate::http::*;
use crate::{escalations, schedules};

params! { Params {
    id: param!("monitorId", ResourceId(Init::Project), "Monitor ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/monitors/:monitorId",
    namespace: "monitors", name: "deleteMonitor", sdk: "delete",
    scopes: &["monitors.write"],
    audit: Some(Audit { event: "monitor.delete", resource: "monitor/{request.monitorId}" }),
    groups: ALERTS, labels: Labels::NONE,
    summary: "Delete monitor",
    description: "Delete a monitor by its unique ID. It stops being evaluated; an alert it is firing is resolved and kept with the rest of its alert history.",
    auth: &["Admin", "Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let project = ctx.project().sequence.clone();
    let db = ctx.platform_db()?;
    let monitor = stored(&db, COLLECTION, "projectInternalId", &project, &id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::MonitorNotFound))?;

    ctx.commit();
    // Stopped first: if the delete then fails the monitor is still there to retry, while a
    // schedule left active after the monitor is gone would fire forever.
    schedules::stop(&db, &monitor).await?;

    let authorization = db.authorization();
    // By monitor rather than by `alertId`, which an evaluation that failed to announce its alert
    // never stored.
    let firing = vec![Query::equal("monitorInternalId", [monitor.sequence_text()]), Query::equal("status", ["firing"])];
    let alert = authorization.skip(db.find_one("monitorAlerts", firing)).await?;
    if !alert.is_empty() {
        let mut resolved = Document::default();
        resolved.put("status", "resolved".into());
        resolved.put("resolvedAt", Timestamp::now().into());
        let alert = authorization.skip(db.update_document("monitorAlerts", alert.id(), resolved)).await?;
        escalations::stop(&db, alert).await?;
    }
    authorization.skip(db.delete_document(COLLECTION, monitor.id())).await?;

    Ok(ctx.no_content())
}
