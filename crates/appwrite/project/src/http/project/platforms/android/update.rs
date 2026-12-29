use crate::http::project::inputs::{
    DeviceIntegrity, Identifier, PlatformName, UpdatedFingerprints, UpdatedFlag, UpdatedText,
};
use crate::http::project::platforms::store::{self, PlayIntegrity};
use crate::http::project::*;
use crate::model::Platform;
use appwrite_core::Result;
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    platform_id: param!("platformId", PlatformUid, "Platform ID."),
    name: param!("name", PlatformName, "Platform name. Max length: 128 chars."),
    application_id: param!("applicationId", Identifier, "Android application ID. Max length: 256 chars."),
    fingerprints: param!("fingerprints", UpdatedFingerprints, "SHA-256 fingerprints of the certificates your app is signed with, such as \"14:6D:E9:...:2B:6A\". Passkeys created in the app are accepted when its signature matches one. Find them under App signing in Play Console, or with `./gradlew signingReport`. Omit to keep the current list, or pass an empty array to clear it."),
    service_account: param!("serviceAccountJSON", UpdatedText(8192, 0), "JSON key of a Google Cloud service account in the project linked to the app in Play Console. Turns on Play Integrity, so the app can get integrity tokens. Omit to keep the current one, or pass an empty string to turn Play Integrity off. Max length: 8192 chars."),
    google_project_number: param!("googleProjectNumber", UpdatedText(32, 1), "Number (not ID) of the Google Cloud project linked to the app in Play Console. Required with a service account. The app needs it to request Play Integrity tokens. Omit to keep the current one."),
    device_integrity: param!("deviceIntegrity", DeviceIntegrity, "Device level Play Integrity must report: none (any device), basic, device or strong. Defaults to none. Each level also accepts any stronger one. Stricter levels reject rooted and uncertified devices; basic and strong need the additional device labels turned on in Play Console, or only device-level phones pass. Omit to keep the current one."),
    allow_unrecognized_version: param!("allowUnrecognizedVersion", UpdatedFlag, "Accept versions of the app Google Play does not recognize, such as sideloaded or internal builds. Defaults to false. Omit to keep the current one."),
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
    description: "Update an Android platform by its unique ID. Use this endpoint to update the platform's name, application ID, signing certificate fingerprints or Play Integrity settings.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformAndroid")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params {
        platform_id,
        name,
        application_id,
        fingerprints,
        service_account,
        google_project_number,
        device_integrity,
        allow_unrecognized_version,
    } = params;
    let play_integrity =
        PlayIntegrity { service_account, google_project_number, device_integrity, allow_unrecognized_version };

    let platform =
        store::update_app(ctx, "android", &platform_id, &name, &application_id, fingerprints, play_integrity).await?;

    Ok(ctx.ok(&Platform::new(&platform, ctx.render())))
}
