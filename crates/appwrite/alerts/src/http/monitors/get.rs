use super::COLLECTION;
use crate::http::*;
use crate::model::Monitor;

params! { Params {
    id: param!("monitorId", ResourceId(Init::Project), "Monitor ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/monitors/:monitorId",
    namespace: "monitors", name: "getMonitor", sdk: "get",
    scopes: &["monitors.read"], groups: ALERTS, labels: Labels::NONE,
    summary: "Get monitor",
    description: "Get a monitor by its unique ID, with its state as of its last evaluation.",
    auth: &["Admin", "Key"],
    params: Params, responses: &[(200, "monitor")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let extension = ctx.monitor_model()?;
    let project = ctx.project().sequence.clone();
    let db = ctx.platform_db()?;
    let monitor = stored(&db, COLLECTION, "projectInternalId", &project, &id)
        .await?
        .ok_or_else(|| Error::new(ErrorType::MonitorNotFound))?;

    Ok(ctx.ok(&Monitor::answer(&monitor, ctx.render(), extension.as_ref())?))
}
