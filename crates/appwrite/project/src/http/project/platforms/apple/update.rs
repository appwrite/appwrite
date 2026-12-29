use crate::http::project::inputs::{Identifier, PlatformName};
use crate::http::project::platforms::store::{self, PlayIntegrity};
use crate::http::project::*;
use crate::model::Platform;
use appwrite_core::Result;
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    platform_id: param!("platformId", PlatformUid, "Platform ID."),
    name: param!("name", PlatformName, "Platform name. Max length: 128 chars."),
    bundle_identifier: param!("bundleIdentifier", Identifier, "Apple bundle identifier. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/platforms/apple/:platformId",
    namespace: "project",
    name: "updateProjectApplePlatform", sdk: "updateApplePlatform",
    scopes: &["platforms.write"],
    event: Some("platforms.[platformId].update"),
    audit: Some(Audit { event: "project.platform.update", resource: "project.platform/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project Apple platform",
    description: "Update an Apple platform by its unique ID. Use this endpoint to update the platform's name or bundle identifier.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformApple")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { platform_id, name, bundle_identifier } = params;

    let platform =
        store::update_app(ctx, "apple", &platform_id, &name, &bundle_identifier, None, PlayIntegrity::default())
            .await?;

    Ok(ctx.ok(&Platform::new(&platform, ctx.render())))
}
