use crate::http::vcs::*;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Reply};

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/installations/:installationId",
    namespace: "vcs",
    name: "getInstallation", sdk: "getInstallation",
    scopes: &["vcs.read"], groups: GROUPS, labels: super::LABELS,
    summary: "Get installation",
    description: "/docs/references/vcs/get-installation.md",
    group: "installations", auth: &["Admin"],
    params: Installation, responses: &[ok!("installation")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Installation) -> Result<Reply> {
    let row = super::owned(ctx, &params.installation_id).await?;
    Ok(ctx.ok(&super::model::Installation::from(&row)))
}
