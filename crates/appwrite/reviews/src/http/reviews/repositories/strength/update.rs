use crate::http::reviews::*;

params! { spec Params {
    param!("repositoryId", Field::PlatformId, "Repository ID."),
    param!("strength", Field::Strength, "How hard pull requests are reviewed. Possible values: basic, normal, expert."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/reviews/repositories/:repositoryId/strength",
    namespace: "reviews", name: "updateReviewRepositoryStrength", sdk: "updateRepositoryStrength",
    scopes: &["reviews.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update repository strength",
    description: "Change how hard a repository's pull requests are reviewed, and what each review costs. basic reviews with cheaper models and reads the code only, normal is the default, expert reviews with stronger models and subagents. Reviews already queued keep the strength they were queued at.",
    group: "repositories", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "reviewRepository")],
    serve: Php,
);
