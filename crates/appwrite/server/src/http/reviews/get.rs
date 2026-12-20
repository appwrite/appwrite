use crate::http::reviews::*;

params! { spec Params {
    param!("reviewId", ProjectUid, "Review ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/:reviewId",
    namespace: "reviews", name: "getReview", sdk: "get",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get review",
    description: "Get a code review by its unique ID, with the findings it posted.",
    group: "reviews", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "review")],
    serve: Php,
);
