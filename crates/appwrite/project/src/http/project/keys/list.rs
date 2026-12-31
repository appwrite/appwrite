use super::store;
use crate::http::project::*;
use crate::model::{KeyList, KeyRow};
use appwrite_core::Result;
use appwrite_core::database::collections;
use appwrite_core::platform::params::QueryList;
use appwrite_core::platform::{ActionContext, Reply};
use utopia_database::Query;

params! { Params {
    queries: param!("queries", QueryList(&collections::KEYS, "Keys"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: expire, accessedAt, name, scopes"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/keys",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys"],
    name: "listProjectKeys", sdk: "listKeys",
    scopes: &["keys.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project keys",
    description: "Get a list of all API keys from the current project.",
    group: "keys", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("keyList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        mut queries,
        total,
    } = params;

    let project = ctx.project().sequence.as_str();
    let db = ctx.platform_db()?;
    let authorization = db.authorization();

    queries.default_limit(5000);
    queries.push(Query::equal("resourceType", ["projects"]));
    queries.push(Query::equal("resourceInternalId", [project]));
    authorization
        .skip(queries.resolve_cursor::<KeyRow>(&db, store::COLLECTION, "Key", |key| key.belongs_to(project)))
        .await?;

    let (rows, total) = authorization.skip(ctx.search_page::<KeyRow>(&db, store::COLLECTION, queries, total)).await?;
    let keys = rows.iter().map(|key| store::show(ctx, key)).collect();

    Ok(ctx.ok(&KeyList { total, keys }))
}
