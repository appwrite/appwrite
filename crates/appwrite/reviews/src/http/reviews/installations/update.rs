use crate::http::reviews::*;

params! { spec Params {
    param!("installationId", Field::PlatformId, "Installation ID."),
    param!("newRepositories", Field::NewRepositories, "Turn on code review for repositories added to the installation later."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/reviews/installations/:installationId",
    namespace: "reviews", name: "updateReviewInstallation", sdk: "updateInstallation",
    scopes: &["reviews.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update installation",
    description: "Choose whether code review is turned on for repositories added to a GitHub installation later. They are reviewed at normal strength, which can be changed per repository. A repository counts as added when it is picked in the installation's settings, or created in an account the installation covers in full. Repositories already in the installation keep their current setting. Reviews are only charged when they run.",
    group: "installations", auth: &["Admin", "Key"],
    preview_only: true,
    params: Params, responses: &[(200, "installation")],
    serve: Php,
);
