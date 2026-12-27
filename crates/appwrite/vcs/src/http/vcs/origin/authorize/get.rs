use crate::http::vcs::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/vcs/origin/authorize",
    namespace: "vcs",
    name: "getVCSOriginAuthorize", sdk: "createOriginInstallation",
    scopes: &["vcs.write"], groups: GROUPS, labels: Labels { error_page: true, ..Labels::NONE },
    summary: "Create Origin app installation",
    description: "Begin Appwrite's Origin app installation to set up version control integration. This endpoint responds with a redirect URL to the Origin app's installation page on Cursor. The Origin app must be configured in your environment for this endpoint to work.",
    group: "installations", auth: &["Admin"],
    preview_only: true, method_type: "webAuth", content_type: "text/html",
    params: Authorize, responses: &[(301, "none")],
    serve: Ready(action),
);

async fn action(
    ctx: &mut appwrite_core::platform::ActionContext<'_>,
    params: Authorize,
) -> appwrite_core::Result<appwrite_core::platform::Reply> {
    crate::http::vcs::authorize::start(ctx, params, crate::http::vcs::authorize::Provider::Origin)
}
