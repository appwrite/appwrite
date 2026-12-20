use crate::http::reviews::*;

params! { spec Params {
    param!("range", Field::Range, "Date range of the reviews: whole days, today included."),
    param!("repositoryId", OptionalUid, "Count only the reviews of this repository."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/summary",
    namespace: "reviews", name: "getSummary", sdk: "getSummary",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get review summary",
    description: "Get how the project's pull requests fared in review over a range and over the same length of time before it: pull requests and reviews, approvals, findings by severity, findings fixed and dismissed, and the median time a review took. The response also counts each day of the range, reviews by verdict and findings by severity, and sums the range up for each repository.",
    group: "summary", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "reviewSummary")],
    serve: Php,
);
