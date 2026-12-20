use crate::http::reviews::*;

params! { spec Params {
    param!("reviewId", ProjectUid, "Review ID."),
    param!("queries", StaticQueries("ReviewEventsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: type, time"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/:reviewId/events",
    namespace: "reviews", name: "listReviewEvents", sdk: "listEvents",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List review events",
    description: "List the steps the review agent took during a code review, oldest first. You can use the query params to filter your results.",
    group: "reviews", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "reviewEventList")],
    serve: Php,
);
