use crate::http::reviews::*;

params! { spec Params {
    param!("installationId", Field::PlatformId, "Appwrite installation ID the repository is connected through."),
    param!("providerRepositoryId", Field::ProviderRepositoryId, "Repository ID on the installation's provider."),
    param!("strength", Field::DefaultStrength, "How hard pull requests are reviewed. basic reviews with cheaper models and reads the code only, normal is the default, expert reviews with stronger models and subagents."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/reviews/repositories",
    namespace: "reviews", name: "createReviewRepository", sdk: "createRepository",
    scopes: &["reviews.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create repository",
    description: "Turn on code review for a GitHub, GitLab, Gitea, Bitbucket or Origin repository connected through one of the project's installations. From then on, its pull requests are reviewed when they are opened or updated. Each project turns on review for a repository once; several projects may review the same repository. The strength sets how hard its pull requests are reviewed, and what each review costs.",
    group: "repositories", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(201, "reviewRepository")],
    serve: Php,
);
