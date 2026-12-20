use crate::http::reviews::*;

params! { spec Params {
    param!("range", Field::Range, "Date range of the reviews: whole days, today included."),
    param!("repositoryId", OptionalUid, "Count only the reviews of this repository."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/authors",
    namespace: "reviews", name: "listReviewAuthors", sdk: "listAuthors",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List review authors",
    description: "List the authors of the project's reviewed pull requests with how their pull requests fared in review over a range: pull requests and reviews, findings by severity, findings fixed and dismissed, approvals, and the average merge confidence tier. Authors with the most reviewed pull requests come first.",
    group: "authors", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "reviewAuthorList")],
    serve: Php,
);
