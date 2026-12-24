use crate::http::project::inputs::{Fingerprints, PlatformText};
use crate::http::project::platforms::store::{self, NewPlatform};
use crate::http::project::*;
use crate::model::Platform;
use appwrite_core::Result;
use appwrite_core::platform::params::PlatformCustomId;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    platform_id: param!("platformId", PlatformCustomId, "Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", PlatformText::Name, "Platform name. Max length: 128 chars."),
    application_id: param!("applicationId", PlatformText::Identifier, "Android application ID. Max length: 256 chars."),
    fingerprints: param!("fingerprints", Fingerprints::New, "SHA-256 fingerprints of the certificates your app is signed with, such as \"14:6D:E9:...:2B:6A\". Passkeys created in the app are accepted when its signature matches one. Find them under App signing in Play Console, or with `./gradlew signingReport`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/platforms/android",
    namespace: "project",
    name: "createProjectAndroidPlatform", sdk: "createAndroidPlatform",
    scopes: &["platforms.write"],
    event: Some("platforms.[platformId].create"),
    audit: Some(Audit { event: "project.platform.create", resource: "project.platform/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create project Android platform",
    description: "Create a new Android platform for your project. Use this endpoint to register a new Android platform where your users will run your application which will interact with the Appwrite API.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "platformAndroid")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { platform_id, name, application_id, fingerprints } = params;

    let platform = NewPlatform {
        id: platform_id,
        r#type: "android",
        name: &name,
        key: &application_id,
        hostname: "",
        fingerprints,
    };
    let platform = store::create(ctx, platform).await?;

    Ok(ctx.created(&Platform::new(&platform, ctx.render())))
}
