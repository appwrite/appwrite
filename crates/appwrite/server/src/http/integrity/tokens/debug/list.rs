use crate::http::integrity::*;

params! { spec Params {
    param!("queries", StaticQueries("IntegrityDebugTokens"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, expire"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/integrity/tokens/debug",
    namespace: "integrity", name: "listDebugTokens", sdk: "listDebugTokens",
    scopes: &["keys.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List debug tokens",
    description: "Get a list of the project's debug tokens, without the tokens themselves.",
    group: "tokens", auth: SERVER_AUTH, params: Params, responses: &[ok!("integrityDebugTokenList")],
    serve: Php,
);
