use crate::http::project::platforms::store;
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    platform_id: param!("platformId", PlatformUid, "Platform ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/platforms/:platformId",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms/:platformId"],
    name: "deleteProjectPlatform", sdk: "deletePlatform",
    scopes: &["platforms.write"],
    event: Some("platforms.[platformId].delete"),
    audit: Some(Audit { event: "project.platform.delete", resource: "project.platform/{request.platformId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project platform",
    description: "Delete a platform by its unique ID. This endpoint removes the platform and all its configurations from the project.",
    group: "platforms", auth: &["Admin","Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    store::delete(ctx, &params.platform_id).await?;

    Ok(ctx.no_content())
}
