use super::COLLECTION;
use crate::http::*;
use crate::model::Alert;

params! { Params {
    id: param!("alertId", ResourceId(Init::Project), "Alert ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/alerts/:alertId",
    namespace: "alerts", name: "getAlert", sdk: "get",
    scopes: &["alerts.read"], groups: ALERTS, labels: Labels::NONE,
    summary: "Get alert",
    description: "Get an alert by its unique ID: the monitor that raised it, when it fired and resolved, and the readings while it fired.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "alert")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let extension = ctx.alert_model()?;
    let project = ctx.project().sequence.clone();
    let db = ctx.platform_db()?;
    let alert = db.authorization().skip(db.get_document(COLLECTION, &id, Vec::new(), false)).await?;
    if !owned(&alert, "projectInternalId", &project) {
        return Err(Error::new(ErrorType::AlertNotFound));
    }

    Ok(ctx.ok(&Alert::answer(&alert, ctx.render(), extension.as_ref())?))
}
