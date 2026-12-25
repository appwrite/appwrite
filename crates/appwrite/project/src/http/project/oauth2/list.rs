use crate::http::project::*;

params! { spec Params {
    param!("queries", StaticQueries("OAuth2ProvidersQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: $id, enabled"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/oauth2",
    namespace: "project",
    name: "listProjectOAuth2", sdk: "listOAuth2Providers",
    scopes: &["project.oauth2.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project OAuth2 providers",
    description: "Get a list of all OAuth2 providers supported by the server, along with the project's configuration for each. Credential fields are write-only and always returned empty.",
    group: "oauth2", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("oAuth2ProviderList")],
    serve: Php,
);
