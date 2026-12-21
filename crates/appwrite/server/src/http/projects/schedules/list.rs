use crate::http::projects::*;

params! { spec Params {
    param!("projectId", Uid, "Project unique ID."),
    param!("queries", StaticQueries("SchedulesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: resourceType, resourceId, projectId, schedule, active, region"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/projects/:projectId/schedules",
    namespace: "projects", name: "listSchedules", sdk: "listSchedules",
    scopes: &["schedules.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List schedules",
    description: "/docs/references/projects/list-schedules.md",
    group: "schedules", auth: &["Admin"],
    params: Params, responses: &[(200, "scheduleList")],
    serve: Php,
);
