use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/vcs/installations",
    namespace: "vcs",
    name: "createInstallation", sdk: "createInstallation",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create installation",
    description: "Connect a GitHub installation that another project in the same organization already has to this project. The provider app is not installed again, so its repository access stays as it is.",
    group: "installations", auth: &["Admin"],
    params: Reuse, responses: &[(201, "installation")],
    serve: Php,
);
