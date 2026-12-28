use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/vcs/github/installations/:installationId/providerRepositories",
    namespace: "vcs",
    name: "createRepository", sdk: "createRepository",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create repository",
    description: "/docs/references/vcs/create-repository.md",
    group: "repositories", auth: &["Admin"],
    params: CreateRepository, responses: &[ok!("providerRepository")],
    serve: Php,
);
