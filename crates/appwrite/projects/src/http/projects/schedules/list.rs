use crate::http::projects::GROUPS;
use crate::model::{Schedule, ScheduleList, ScheduleOwner};
use appwrite_core::database::collections;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::{Bool, QueryList, Uid};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_database::Query;
use utopia_http::Method;

params! { Params {
    project_id: param!("projectId", Uid, "Project unique ID."),
    queries: param!("queries", QueryList(&collections::SCHEDULES, "SchedulesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: resourceType, resourceId, projectId, schedule, active, region"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/projects/:projectId/schedules",
    namespace: "projects", name: "listSchedules", sdk: "listSchedules",
    scopes: &["schedules.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List schedules",
    description: "/docs/references/projects/list-schedules.md",
    group: "schedules", auth: &["Admin"],
    params: Params, responses: &[ok!("scheduleList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        project_id,
        mut queries,
        total,
    } = params;

    let db = ctx.platform_db()?;
    let project = db.get_document("projects", &project_id, Vec::new(), false).await?;
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }

    queries.push(Query::equal("projectId", [project.id()]));
    queries.push(Query::or([
        Query::equal("projectInternalId", [project.sequence_text()]),
        Query::is_null("projectInternalId"),
    ]));
    queries.resolve_cursor::<ScheduleOwner>(&db, "schedules", "Schedule", |owner| owner.matches(&project)).await?;

    let (schedules, total) = queries.find_page::<Schedule>(&db, "schedules", total).await?;

    Ok(ctx.ok(&ScheduleList { schedules, total }))
}
