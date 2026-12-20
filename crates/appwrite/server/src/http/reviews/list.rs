use crate::http::reviews::*;

params! { spec Params {
    param!("queries", StaticQueries("ReviewsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: repositoryId, providerPullRequestId, providerPullRequestAuthor, providerCommitHash, trigger, status, verdict, tier"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews",
    namespace: "reviews", name: "listReviews", sdk: "list",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List reviews",
    description: "List the code reviews of the project. Reviews are returned without their findings, but with how many they posted and the severity of the worst one; get a review to read them. You can use the query params to filter your results.",
    group: "reviews", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "reviewList")],
    serve: Php,
);
