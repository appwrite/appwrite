use appwrite_core::database::{LIMIT_COUNT, collections, documents};
use appwrite_core::platform::params::{Bool, QueryList};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_database::Query;
use utopia_http::Method;
use utopia_query::Method as Kind;

use super::GROUPS;
use crate::model::{RELEASES, Release, ReleaseList};

params! { Params {
    queries: param!("queries", QueryList(&collections::ERROR_RELEASES, "ErrorReleases"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). You may filter on the following attributes: version, environment, deploymentId, commit, status, dateReleased, ordinal, search"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/releases",
    namespace: "errors", name: "listReleases", sdk: "listReleases",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List releases",
    description: "/docs/references/errors/list-releases.md",
    group: "releases", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorReleaseList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { mut queries, total } = params;

    let db = ctx.db()?;
    queries.resolve_cursor::<Release>(&db, RELEASES, "Release", |_| true).await?;
    let mut queries = queries.into_inner();
    // Newest release first unless the caller orders them.
    if !queries.iter().any(|query| matches!(query.method(), Kind::OrderAsc | Kind::OrderDesc | Kind::OrderRandom)) {
        queries.push(Query::order_desc(crate::issue::RELEASE_ORDINAL, None));
    }
    let filters = Query::group_by_type(&queries)?.filters;
    let releases = documents::find(&db, RELEASES, queries).await?;
    let total = if total { db.count(RELEASES, filters, Some(LIMIT_COUNT)).await? } else { 0 };

    Ok(ctx.ok(&ReleaseList { total, releases }))
}
