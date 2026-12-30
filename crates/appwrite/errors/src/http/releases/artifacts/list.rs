use appwrite_core::database::{LIMIT_COUNT, collections, documents};
use appwrite_core::platform::params::{Bool, ProjectUid, QueryList};
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_database::Query;
use utopia_http::Method;

use crate::http::releases::{GROUPS, find};
use crate::model::{ARTIFACTS, Artifact, ArtifactList};

params! { Params {
    release_id: param!("releaseId", ProjectUid, "Release ID."),
    queries: param!("queries", QueryList(&collections::ERROR_ARTIFACTS, "ErrorArtifacts"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). You may filter on the following attributes: type, name, debugId, size"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/releases/:releaseId/artifacts",
    namespace: "errors", name: "listArtifacts", sdk: "listArtifacts",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List artifacts",
    description: "/docs/references/errors/list-artifacts.md",
    group: "releases", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorArtifactList")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { release_id, mut queries, total } = params;

    let db = ctx.db()?;
    find(&db, &release_id).await?;
    queries
        .resolve_cursor::<Artifact>(&db, ARTIFACTS, "Artifact", |artifact| artifact.release_id == release_id)
        .await?;
    let mut queries = queries.into_inner();
    queries.push(Query::equal("releaseId", [release_id.as_str()]));
    let filters = Query::group_by_type(&queries)?.filters;
    let artifacts = documents::find(&db, ARTIFACTS, queries).await?;
    let total = if total { db.count(ARTIFACTS, filters, Some(LIMIT_COUNT)).await? } else { 0 };

    Ok(ctx.ok(&ArtifactList { total, artifacts }))
}
