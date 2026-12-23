use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId/branches",
    namespace: "vcs",
    name: "listRepositoryBranches", sdk: "listRepositoryBranches",
    scopes: &["vcs.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List repository branches",
    description: "/docs/references/vcs/list-repository-branches.md",
    group: "repositories", auth: &["Admin"],
    params: Branches, responses: &[ok!("branchList")],
    serve: Php,
);
