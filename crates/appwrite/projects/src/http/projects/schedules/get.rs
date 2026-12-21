use crate::http::projects::*;

params! { spec Params {
    param!("projectId", Uid, "Project unique ID."),
    param!("scheduleId", Uid, "Schedule ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/projects/:projectId/schedules/:scheduleId",
    namespace: "projects", name: "getSchedule", sdk: "getSchedule",
    scopes: &["schedules.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get schedule",
    description: "/docs/references/projects/get-schedule.md",
    group: "schedules", auth: &["Admin"],
    params: Params, responses: &[(200, "schedule")],
    serve: Php,
);
