use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::PlatformId, "Platform ID."),
    param!("name", Field::PlatformName, "Platform name. Max length: 128 chars."),
    param!("hostname", Field::Hostname, "Platform web hostname. Max length: 256 chars."),
    param!("key", Field::LegacyPlatformKey, "Package name for Android or bundle ID for iOS or macOS. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/platforms/web/:platformId",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms/:platformId"],
    name: "updateProjectWebPlatform", sdk: "updateWebPlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project web platform",
    description: "Update a web platform by its unique ID. Use this endpoint to update the platform's name or hostname.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformWeb")],
    serve: Php,
);
