use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/installations/:installationId/namespaces",
    namespace: "vcs",
    name: "listNamespaces", sdk: "listNamespaces",
    scopes: &["vcs.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List namespaces",
    description: "List provider namespaces available to a VCS installation. This can include the user personal namespace and any groups or organizations the installation can browse.",
    group: "namespaces", auth: &["Admin"],
    params: Namespaces, responses: &[ok!("vcsNamespaceList")],
    serve: Php,
);
