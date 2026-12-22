use crate::http::projects::*;

params! { spec Params {
    param!("projectId", Uid, "Project unique ID."),
    param!("resourceType", Field::ResourceType, "The resource type for the schedule. Possible values: function, execution, message."),
    param!("resourceId", Uid, "The resource ID to associate with this schedule."),
    param!("schedule", Field::Schedule, "Schedule CRON expression. Cannot be combined with interval."),
    param!("active", Field::Flag(false), "Whether the schedule is active."),
    param!("data", Field::Data, "Schedule data as a JSON string. Used to store resource-specific context needed for execution."),
    param!("interval", Field::Interval, "Minutes between runs, for function schedules only. Use 0 to disable. Cannot be combined with schedule."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/projects/:projectId/schedules",
    namespace: "projects", name: "createSchedule", sdk: "createSchedule",
    scopes: &["schedules.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create schedule",
    description: "/docs/references/projects/create-schedule.md",
    group: "schedules", auth: &["Admin"],
    params: Params, responses: &[(201, "schedule")],
    serve: Php,
);
