use crate::http::project::*;

params! { spec Params {
    param!("queries", Field::Keys, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: expire, accessedAt, name, scopes"),
    param!("total", Field::Total, "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/keys",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys"],
    name: "listProjectKeys", sdk: "listKeys",
    scopes: &["keys.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project keys",
    description: "Get a list of all API keys from the current project.",
    group: "keys", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("keyList")],
    serve: Php,
);
