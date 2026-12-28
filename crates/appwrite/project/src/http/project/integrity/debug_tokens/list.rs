use crate::http::project::*;

params! { spec Params {
    param!("queries", StaticQueries("IntegrityDebugTokens"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/integrity/debug-tokens",
    namespace: "project",
    name: "listIntegrityDebugTokens", sdk: "listIntegrityDebugTokens",
    scopes: &["keys.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List integrity debug tokens",
    description: "Get a list of the project's integrity debug tokens. Secrets are not returned.",
    group: "integrity", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("integrityDebugTokenList")],
    serve: Php,
);
