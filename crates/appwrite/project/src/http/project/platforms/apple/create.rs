use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::CustomId, "Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::PlatformName, "Platform name. Max length: 128 chars."),
    param!("bundleIdentifier", Field::Identifier, "Apple bundle identifier. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/platforms/apple",
    namespace: "project",
    name: "createProjectApplePlatform", sdk: "createApplePlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project Apple platform",
    description: "Create a new Apple platform for your project. Use this endpoint to register a new Apple platform where your users will run your application which will interact with the Appwrite API.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "platformApple")],
    serve: Php,
);
