use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/bitbucket/authorize",
    namespace: "vcs",
    name: "getVCSBitbucketAuthorize", sdk: "createBitbucketInstallation",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create Bitbucket installation",
    description: "/docs/references/vcs/create-bitbucket-installation.md",
    group: "installations", auth: &["Admin"],
    preview_only: true, method_type: "webAuth", content_type: "text/html",
    params: Authorize, responses: &[(301, "none")],
    serve: Php,
);
