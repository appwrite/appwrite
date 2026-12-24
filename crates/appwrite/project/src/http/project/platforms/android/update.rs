use crate::http::project::inputs::{Fingerprints, PlatformText};
use crate::http::project::platforms::store;
use crate::http::project::*;
use crate::model::Platform;
use appwrite_core::Result;
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    platform_id: param!("platformId", PlatformUid, "Platform ID."),
    name: param!("name", PlatformText::Name, "Platform name. Max length: 128 chars."),
    application_id: param!("applicationId", PlatformText::Identifier, "Android application ID. Max length: 256 chars."),
    fingerprints: param!("fingerprints", Fingerprints::Updated, "SHA-256 fingerprints of the certificates your app is signed with, such as \"14:6D:E9:...:2B:6A\". Passkeys created in the app are accepted when its signature matches one. Find them under App signing in Play Console, or with `./gradlew signingReport`. Omit to keep the current list, or pass an empty array to clear it."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/platforms/android/:platformId",
    namespace: "project",
    name: "updateProjectAndroidPlatform", sdk: "updateAndroidPlatform",
    scopes: &["platforms.write"],
    event: Some("platforms.[platformId].update"),
    audit: Some(Audit { event: "project.platform.update", resource: "project.platform/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project Android platform",
    description: "Update an Android platform by its unique ID. Use this endpoint to update the platform's name, application ID or signing certificate fingerprints.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformAndroid")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { platform_id, name, application_id, fingerprints } = params;

    let platform = store::update_app(ctx, "android", &platform_id, &name, &application_id, fingerprints).await?;

    Ok(ctx.ok(&Platform::new(&platform, ctx.render())))
}
