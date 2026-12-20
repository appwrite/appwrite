use crate::http::reviews::*;

params! { spec Params {
    param!("range", Field::Range, "Date range of the reviews: whole days, today included."),
    param!("repositoryId", OptionalUid, "Count only the reviews of this repository."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/reviews/categories",
    namespace: "reviews", name: "listReviewCategories", sdk: "listCategories",
    scopes: &["reviews.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List review categories",
    description: "List the categories of the findings posted on the project's pull requests over a range, with how many were fixed and how many were dismissed without a change. Categories with the most dismissed findings come first.",
    group: "categories", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "reviewCategoryList")],
    serve: Php,
);
