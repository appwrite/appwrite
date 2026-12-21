use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/installations/:installationId/providerRepositories",
    namespace: "vcs",
    name: "listRepositories", sdk: "listRepositories",
    scopes: &["vcs.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List repositories",
    description: "/docs/references/vcs/list-repositories.md",
    group: "repositories", auth: &["Admin"],
    params: Repositories, responses: &[ok!("providerRepositoryRuntimeList"), ok!("providerRepositoryFrameworkList")],
    serve: Php,
);
