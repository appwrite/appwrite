use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::CustomId, "Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::PlatformName, "Platform name. Max length: 128 chars."),
    param!("applicationId", Field::Identifier, "Android application ID. Max length: 256 chars."),
    param!("fingerprints", Field::Fingerprints, "SHA-256 fingerprints of the certificates your app is signed with, such as \"14:6D:E9:...:2B:6A\". Passkeys created in the app are accepted when its signature matches one. Find them under App signing in Play Console, or with `./gradlew signingReport`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/platforms/android",
    namespace: "project",
    name: "createProjectAndroidPlatform", sdk: "createAndroidPlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project Android platform",
    description: "Create a new Android platform for your project. Use this endpoint to register a new Android platform where your users will run your application which will interact with the Appwrite API.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "platformAndroid")],
    serve: Php,
);
