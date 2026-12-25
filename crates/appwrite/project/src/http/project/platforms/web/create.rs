use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::CustomId, "Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::PlatformName, "Platform name. Max length: 128 chars."),
    param!("hostname", Field::Hostname, "Platform web hostname. Max length: 256 chars."),
    param!("key", Field::LegacyPlatformKey, "Deprecated: Package name for Android or bundle ID for iOS or macOS. Max length: 256 chars."),
    param!("type", Field::LegacyPlatformKey, "Deprecated: Platform type. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/platforms/web",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms"],
    name: "createProjectWebPlatform", sdk: "createWebPlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project web platform",
    description: "Create a new web platform for your project. Use this endpoint to register a new platform where your users will run your application which will interact with the Appwrite API.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "platformWeb")],
    serve: Php,
);
