use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/gitea/authorize",
    namespace: "vcs",
    name: "getVCSGiteaAuthorize", sdk: "createGiteaInstallation",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels { error_page: true, ..Labels::NONE },
    summary: "Create Gitea installation",
    description: "/docs/references/vcs/create-gitea-installation.md",
    group: "installations", auth: &["Admin"],
    preview_only: true, method_type: "webAuth", content_type: "text/html",
    params: Authorize, responses: &[(301, "none")],
    serve: Ready(action),
);

async fn action(
    ctx: &mut appwrite_core::platform::ActionContext<'_>,
    params: Authorize,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    crate::http::vcs::authorize::start(ctx, params, crate::http::vcs::authorize::Provider::Gitea)
}
