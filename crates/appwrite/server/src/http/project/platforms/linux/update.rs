use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::PlatformId, "Platform ID."),
    param!("name", Field::PlatformName, "Platform name. Max length: 128 chars."),
    param!("packageName", Field::Identifier, "Linux package name. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/platforms/linux/:platformId",
    namespace: "project",
    name: "updateProjectLinuxPlatform", sdk: "updateLinuxPlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project Linux platform",
    description: "Update a Linux platform by its unique ID. Use this endpoint to update the platform's name or package name.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformLinux")],
    serve: Php,
);
