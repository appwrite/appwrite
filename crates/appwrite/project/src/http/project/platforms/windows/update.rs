use crate::http::project::*;

params! { spec Params {
    param!("platformId", Field::PlatformId, "Platform ID."),
    param!("name", Field::PlatformName, "Platform name. Max length: 128 chars."),
    param!("packageIdentifierName", Field::Identifier, "Windows package identifier name. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/project/platforms/windows/:platformId",
    namespace: "project",
    name: "updateProjectWindowsPlatform", sdk: "updateWindowsPlatform",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project Windows platform",
    description: "Update a Windows platform by its unique ID. Use this endpoint to update the platform's name or package identifier name.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformWindows")],
    serve: Php,
);
