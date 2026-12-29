use appwrite_core::platform::params::ProjectUid;
use appwrite_core::platform::{ActionContext, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

use super::{GROUPS, find};
use crate::model::Release;

params! { Params {
    id: param!("releaseId", ProjectUid, "Release ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/errors/releases/:releaseId",
    namespace: "errors", name: "getRelease", sdk: "getRelease",
    scopes: &["errors.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get release",
    description: "/docs/references/errors/get-release.md",
    group: "releases", auth: &["Admin", "Key"],
    params: Params, responses: &[ok!("errorRelease")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let release = find(&db, &params.id).await?;

    Ok(ctx.ok(&Release::from(&release)))
}
