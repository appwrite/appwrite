use crate::http::reviews::*;

params! { spec Params {
    param!("learningId", ProjectUid, "Learning ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/reviews/learnings/:learningId",
    namespace: "reviews", name: "deleteReviewLearning", sdk: "deleteLearning",
    scopes: &["reviews.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete learning",
    description: "Delete a learning. Later reviews and answers no longer follow it.",
    group: "learnings", auth: &["Admin", "Key"],
    preview_only: true, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
