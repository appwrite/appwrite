//! `GET /v1/account/sessions/oauth2/:provider`: `Modules/Account/Http/Account/Sessions/OAuth2/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};

use crate::SESSIONS_WRITE;
use crate::http::account::sessions::oauth2::Params;

/// 50 starts per IP in `Limit::attempts()`'s default hour.
pub(crate) const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 50, 3600)];

pub const ROUTE: Route = route!(
    GET "/v1/account/sessions/oauth2/:provider",
    name: "createOAuth2Session",
    sdk: "createOAuth2Session",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, error_page: true, ..Labels::NONE },
    summary: "Create OAuth2 session",
    description: "/docs/references/account/create-session-oauth2.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    preview_only_platforms: &["server"],
    method_type: "webAuth",
    content_type: "text/html",
    params: Params,
    responses: &[(301, "none")],
    serve: Rust(action)
);

/// `GET /v1/account/sessions/oauth2/:provider`: the provider's login page, after which the
/// redirect signs the person in with a session cookie.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    super::start(context, params, false).await
}
