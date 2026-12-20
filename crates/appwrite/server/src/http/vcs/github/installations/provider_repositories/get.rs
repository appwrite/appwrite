use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId",
    namespace: "vcs",
    name: "getRepository", sdk: "getRepository",
    scopes: &["vcs.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get repository",
    description: "/docs/references/vcs/get-repository.md",
    group: "repositories", auth: &["Admin"],
    params: Repository, responses: &[ok!("providerRepository")],
    serve: Php,
);
