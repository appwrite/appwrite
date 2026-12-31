use crate::http::project::*;
use crate::model::{Platform, PlatformList, PlatformRow};
use appwrite_core::database::collections;
use appwrite_core::platform::params::QueryList;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::Query;

const IDENTIFIERS: &[&str] = &["bundleIdentifier", "applicationId", "packageIdentifierName", "packageName"];

params! { Params {
    queries: param!("queries", QueryList(&collections::PLATFORMS, "Platforms"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: type, name, hostname, bundleIdentifier, applicationId, packageIdentifierName, packageName"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/platforms",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms"],
    name: "listProjectPlatforms", sdk: "listPlatforms",
    scopes: &["platforms.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project platforms",
    description: "List the platforms and their configurations for the current project. A platform ID missing from this list may still be in use by another project.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { mut queries, total } = params;

    let project = ctx.project().sequence.as_str();
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let db = ctx.platform_db()?;
    let authorization = db.authorization();

    queries.rename(IDENTIFIERS, "key");
    queries.push(Query::equal("projectInternalId", [project]));
    authorization
        .skip(queries.resolve_cursor::<PlatformRow>(&db, "platforms", "Platform", |row| row.belongs_to(project)))
        .await?;

    let (rows, total) =
        authorization.skip(ctx.search_platform_page::<PlatformRow>(&db, "platforms", queries, total)).await?;

    let render = ctx.render();
    let platforms = rows.iter().map(|row| Platform::listed(&row.0, render)).collect::<Result<_>>()?;

    Ok(ctx.ok(&PlatformList { total, platforms }))
}
