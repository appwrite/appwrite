use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, device, params, route};
use utopia_http::Method;

use super::{find, path};
use crate::http::releases::GROUPS;
use crate::model::ARTIFACTS;

params! { Params {
    release_id: param!("releaseId", ProjectUid, "Release ID."),
    id: param!("artifactId", ProjectUid, "Artifact ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/errors/releases/:releaseId/artifacts/:artifactId",
    namespace: "errors", name: "deleteArtifact", sdk: "deleteArtifact",
    scopes: &["errors.write"],
    audit: Some(Audit { event: "artifact.delete", resource: "release/{request.releaseId}/artifact/{request.artifactId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete artifact",
    description: "/docs/references/errors/delete-artifact.md",
    group: "releases", auth: &["Admin", "Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let artifact = find(&db, &params.release_id, &params.id).await?;
    db.delete_document(ARTIFACTS, artifact.id()).await?;
    let device = device::errors(&ctx.project().id)?;
    let _ = device.delete(&path(device.as_ref(), &params.release_id, &artifact.string_or_empty("fileId")), false).await;

    Ok(ctx.no_content())
}
