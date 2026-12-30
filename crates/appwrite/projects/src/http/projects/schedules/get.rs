use crate::http::projects::GROUPS;
use crate::model::{Schedule, ScheduleOwner};
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    project_id: param!("projectId", Uid, "Project unique ID."),
    schedule_id: param!("scheduleId", Uid, "Schedule ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/projects/:projectId/schedules/:scheduleId",
    namespace: "projects", name: "getSchedule", sdk: "getSchedule",
    scopes: &["schedules.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get schedule",
    description: "/docs/references/projects/get-schedule.md",
    group: "schedules", auth: &["Admin"],
    params: Params, responses: &[ok!("schedule")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        project_id,
        schedule_id,
    } = params;

    let db = ctx.platform_db()?;
    let project = db.get_document("projects", &project_id, Vec::new(), false).await?;
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }

    let row = db.get_document("schedules", &schedule_id, Vec::new(), false).await?;
    if row.is_empty() || !ScheduleOwner::from(&row).matches(&project) {
        return Err(Error::new(ErrorType::ScheduleNotFound));
    }

    Ok(ctx.ok(&Schedule::from(&row)))
}
