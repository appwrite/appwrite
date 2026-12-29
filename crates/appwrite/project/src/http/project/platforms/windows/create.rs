use crate::http::project::inputs::{Identifier, PlatformName};
use crate::http::project::platforms::store::{self, NewPlatform};
use crate::http::project::*;
use crate::model::Platform;
use appwrite_core::Result;
use appwrite_core::platform::params::PlatformCustomId;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    platform_id: param!("platformId", PlatformCustomId, "Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", PlatformName, "Platform name. Max length: 128 chars."),
    package_identifier_name: param!("packageIdentifierName", Identifier, "Windows package identifier name. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/platforms/windows",
    namespace: "project",
    name: "createProjectWindowsPlatform", sdk: "createWindowsPlatform",
    scopes: &["platforms.write"],
    event: Some("platforms.[platformId].create"),
    audit: Some(Audit { event: "project.platform.create", resource: "project.platform/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create project Windows platform",
    description: "Create a new Windows platform for your project. Use this endpoint to register a new Windows platform where your users will run your application which will interact with the Appwrite API.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "platformWindows")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { platform_id, name, package_identifier_name } = params;

    let platform = NewPlatform {
        id: platform_id,
        r#type: "windows",
        name: &name,
        key: &package_identifier_name,
        hostname: "",
        fingerprints: None,
        integrity: None,
    };
    let platform = store::create(ctx, platform).await?;

    Ok(ctx.created(&Platform::new(&platform, ctx.render())))
}
