use crate::http::reviews::*;

params! { spec Params {
    param!("queries", StaticQueries("ReviewRepositoriesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: installationId, providerRepositoryId"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/repositories",
    namespace: "reviews", name: "listReviewRepositories", sdk: "listRepositories",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List repositories",
    description: "List the repositories the project reviews pull requests for. You can use the query params to filter your results.",
    group: "repositories", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "reviewRepositoryList")],
    serve: Php,
);
