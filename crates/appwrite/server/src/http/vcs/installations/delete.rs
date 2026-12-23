use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/vcs/installations/:installationId",
    namespace: "vcs",
    name: "deleteInstallation", sdk: "deleteInstallation",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete installation",
    description: "/docs/references/vcs/delete-installation.md",
    group: "installations", auth: &["Admin"], content_type: "",
    params: Installation, responses: &[(204, "none")],
    serve: Php,
);
