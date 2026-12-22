use crate::http::reviews::*;

params! { spec Params {
    param!("repositoryId", Field::PlatformId, "Repository ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/reviews/repositories/:repositoryId",
    namespace: "reviews", name: "deleteReviewRepository", sdk: "deleteRepository",
    scopes: &["reviews.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete repository",
    description: "Turn off code review for a repository. Its past reviews stay in the project.",
    group: "repositories", auth: &["Admin", "Key"],
    preview_only: true, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
