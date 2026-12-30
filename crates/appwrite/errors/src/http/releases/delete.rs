use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Audit, Labels, Reply, Route};
use appwrite_core::{Result, device, params, route};
use utopia_database::Query;
use utopia_http::Method;

use super::{GROUPS, find};
use crate::model::{ARTIFACTS, RELEASES};

params! { Params {
    id: param!("releaseId", ProjectUid, "Release ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/errors/releases/:releaseId",
    namespace: "errors", name: "deleteRelease", sdk: "deleteRelease",
    scopes: &["errors.write"],
    audit: Some(Audit { event: "release.delete", resource: "release/{request.releaseId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete release",
    description: "/docs/references/errors/delete-release.md",
    group: "releases", auth: &["Admin", "Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let release = find(&db, &params.id).await?;
    db.delete_document(RELEASES, release.id()).await?;
    db.delete_documents(ARTIFACTS, vec![Query::equal("releaseId", [release.id()])], 1000, None).await?;
    let device = device::errors(&ctx.project().id)?;
    let _ = device.delete(&device.path(release.id()), true).await;

    Ok(ctx.no_content())
}
