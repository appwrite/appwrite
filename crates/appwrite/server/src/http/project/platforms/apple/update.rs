use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::PlatformId, "Platform ID."),
    param!("name", Field::PlatformName, "Platform name. Max length: 128 chars."),
    param!("bundleIdentifier", Field::Identifier, "Apple bundle identifier. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/platforms/apple/:platformId",
    namespace: "project",
    name: "updateProjectApplePlatform", sdk: "updateApplePlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project Apple platform",
    description: "Update an Apple platform by its unique ID. Use this endpoint to update the platform's name or bundle identifier.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformApple")],
    serve: Php,
);
