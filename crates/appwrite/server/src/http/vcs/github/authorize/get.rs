use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/github/authorize",
    namespace: "vcs",
    name: "getVCSGitHubAuthorize", sdk: "createGitHubInstallation",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create GitHub app installation",
    description: "/docs/references/vcs/create-github-installation.md",
    group: "installations", auth: &["Admin"],
    preview_only: true, method_type: "webAuth", content_type: "text/html",
    params: Authorize, responses: &[(301, "none")],
    serve: Php,
);
