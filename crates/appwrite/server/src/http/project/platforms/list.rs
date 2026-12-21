use crate::http::project::*;

params! { spec Params {
    param!("queries", Field::Platforms, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: type, name, hostname, bundleIdentifier, applicationId, packageIdentifierName, packageName"),
    param!("total", Field::Total, "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/platforms",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms"],
    name: "listProjectPlatforms", sdk: "listPlatforms",
    scopes: &["platforms.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project platforms",
    description: "List the platforms and their configurations for the current project. A platform ID missing from this list may still be in use by another project.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformList")],
    serve: Php,
);
