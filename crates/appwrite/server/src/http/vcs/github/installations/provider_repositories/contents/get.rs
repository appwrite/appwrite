use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/installations/:installationId/providerRepositories/:providerRepositoryId/contents",
    namespace: "vcs",
    name: "getRepositoryContents", sdk: "getRepositoryContents",
    scopes: &["vcs.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get files and directories of a VCS repository",
    description: "/docs/references/vcs/get-repository-contents.md",
    group: "repositories", auth: &["Admin"],
    params: Contents, responses: &[ok!("vcsContentList")],
    serve: Php,
);
