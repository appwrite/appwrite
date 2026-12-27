//! `GET /v1/account/tokens/oauth2/:provider`: `Modules/Account/Http/Account/Tokens/OAuth2/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Labels, Route};

use crate::SESSIONS_WRITE;
use crate::http::account::sessions::oauth2::Params;
use crate::http::account::sessions::oauth2::get::LIMITS;

pub const ROUTE: Route = route!(
    GET "/v1/account/tokens/oauth2/:provider",
    name: "createOAuth2Token",
    sdk: "createOAuth2Token",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, error_page: true, ..Labels::NONE },
    summary: "Create OAuth2 token",
    description: "/docs/references/account/create-token-oauth2.md",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    method_type: "webAuth",
    content_type: "text/html",
    params: Params,
    responses: &[(301, "none")],
    serve: Rust(action)
);

/// `GET /v1/account/tokens/oauth2/:provider`: the provider's login page, after which the
/// redirect hands the app a token (its `userId` and `secret` in the success URL) to trade for a
/// session.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    crate::http::account::sessions::oauth2::start(context, params, true).await
}
