use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::PlatformId, "Platform ID."),
    param!("name", Field::PlatformName, "Platform name. Max length: 128 chars."),
    param!("applicationId", Field::Identifier, "Android application ID. Max length: 256 chars."),
    param!("fingerprints", Field::UpdatedFingerprints, "SHA-256 fingerprints of the certificates your app is signed with, such as \"14:6D:E9:...:2B:6A\". Passkeys created in the app are accepted when its signature matches one. Find them under App signing in Play Console, or with `./gradlew signingReport`. Omit to keep the current list, or pass an empty array to clear it."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/platforms/android/:platformId",
    namespace: "project",
    name: "updateProjectAndroidPlatform", sdk: "updateAndroidPlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project Android platform",
    description: "Update an Android platform by its unique ID. Use this endpoint to update the platform's name, application ID or signing certificate fingerprints.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformAndroid")],
    serve: Php,
);
