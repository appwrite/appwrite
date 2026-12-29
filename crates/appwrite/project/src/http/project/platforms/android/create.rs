use crate::http::project::inputs::{DeviceIntegrity, Fingerprints, Identifier, PlatformName, UpdatedFlag, UpdatedText};
use crate::http::project::platforms::store::{self, NewPlatform, PlayIntegrity};
use crate::http::project::*;
use crate::model::Platform;
use appwrite_core::Result;
use appwrite_core::platform::params::PlatformCustomId;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    platform_id: param!("platformId", PlatformCustomId, "Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", PlatformName, "Platform name. Max length: 128 chars."),
    application_id: param!("applicationId", Identifier, "Android application ID. Max length: 256 chars."),
    fingerprints: param!("fingerprints", Fingerprints, "SHA-256 fingerprints of the certificates your app is signed with, such as \"14:6D:E9:...:2B:6A\". Passkeys created in the app are accepted when its signature matches one. Find them under App signing in Play Console, or with `./gradlew signingReport`."),
    service_account: param!("serviceAccountJSON", UpdatedText(8192, 1), "JSON key of a Google Cloud service account in the project linked to the app in Play Console. Turns on Play Integrity, so the app can get integrity tokens. Max length: 8192 chars."),
    google_project_number: param!("googleProjectNumber", UpdatedText(32, 1), "Number (not ID) of the Google Cloud project linked to the app in Play Console. Required with a service account. The app needs it to request Play Integrity tokens."),
    device_integrity: param!("deviceIntegrity", DeviceIntegrity, "Device level Play Integrity must report: none (any device), basic, device or strong. Defaults to none. Each level also accepts any stronger one. Stricter levels reject rooted and uncertified devices; basic and strong need the additional device labels turned on in Play Console, or only device-level phones pass."),
    allow_unrecognized_version: param!("allowUnrecognizedVersion", UpdatedFlag, "Accept versions of the app Google Play does not recognize, such as sideloaded or internal builds. Defaults to false."),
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
    let integrity = play_integrity.settings(&serde_json::Value::Null)?;

    let platform = NewPlatform {
        id: platform_id,
        r#type: "android",
        name: &name,
        key: &application_id,
        hostname: "",
        fingerprints,
        integrity,
    };
    let platform = store::create(ctx, platform).await?;

    Ok(ctx.created(&Platform::new(&platform, ctx.render())))
}
