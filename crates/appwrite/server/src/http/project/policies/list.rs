use crate::http::project::*;

params! { spec Params {
    param!("queries", StaticQueries("PoliciesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: $id"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/policies",
    namespace: "project",
    name: "listPolicies", sdk: "listPolicies",
    scopes: &["policies.read","project.policies.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project policies",
    description: "Get a list of all project policies and their current configuration.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("policyList")],
    serve: Php,
);
