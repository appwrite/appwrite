use crate::http::project::*;

params! { spec Params {
    param!("queries", Field::Variables, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: key, resourceType, resourceId, secret"),
    param!("total", Field::Total, "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/variables",
    namespace: "project",
    name: "listProjectVariables", sdk: "listVariables",
    scopes: &["project.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project variables",
    description: "Get a list of all project environment variables.",
    group: "variables", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("variableList")],
    serve: Php,
);
