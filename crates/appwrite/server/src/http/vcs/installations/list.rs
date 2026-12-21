use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/installations",
    namespace: "vcs",
    name: "listInstallations", sdk: "listInstallations",
    scopes: &["vcs.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List installations",
    description: "/docs/references/vcs/list-installations.md",
    group: "installations", auth: &["Admin"],
    params: Installations, responses: &[ok!("installationList")],
    serve: Php,
);
