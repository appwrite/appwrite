use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/vcs/github/installations/:installationId/repositories/:repositoryId",
    namespace: "vcs",
    name: "updateExternalDeployment", sdk: "updateExternalDeployments",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update external deployment (authorize)",
    description: "/docs/references/vcs/update-external-deployments.md",
    group: "repositories", auth: &["Admin"],
    params: External, responses: &[(204, "none")],
    serve: Php,
);
