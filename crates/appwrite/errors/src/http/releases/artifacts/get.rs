use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

use super::find;
use crate::http::releases::GROUPS;
use crate::model::Artifact;

params! { Params {
    release_id: param!("releaseId", ProjectUid, "Release ID."),
    id: param!("artifactId", ProjectUid, "Artifact ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/releases/:releaseId/artifacts/:artifactId",
    namespace: "errors", name: "getArtifact", sdk: "getArtifact",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get artifact",
    description: "/docs/references/errors/get-artifact.md",
    group: "releases", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorArtifact")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let artifact = find(&db, &params.release_id, &params.id).await?;

    Ok(ctx.ok(&Artifact::from(&artifact)))
}
