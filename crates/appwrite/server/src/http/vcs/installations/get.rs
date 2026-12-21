use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/installations/:installationId",
    namespace: "vcs",
    name: "getInstallation", sdk: "getInstallation",
    scopes: &["vcs.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get installation",
    description: "/docs/references/vcs/get-installation.md",
    group: "installations", auth: &["Admin"],
    params: Installation, responses: &[ok!("installation")],
    serve: Php,
);
