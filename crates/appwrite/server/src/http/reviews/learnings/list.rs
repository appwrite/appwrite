use crate::http::reviews::*;

params! { spec Params {
    param!("queries", StaticQueries("ReviewLearningsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: repositoryId, author"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/learnings",
    namespace: "reviews", name: "listReviewLearnings", sdk: "listLearnings",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List learnings",
    description: "List what the reviewer was asked to remember in conversations on GitHub. Later reviews and answers of the repository follow them. You can use the query params to filter your results.",
    group: "learnings", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "reviewLearningList")],
    serve: Php,
);
