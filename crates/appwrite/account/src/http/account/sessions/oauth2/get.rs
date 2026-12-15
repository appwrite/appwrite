//! `GET /v1/account/sessions/oauth2/:provider`: `Modules/Account/Http/Account/Sessions/OAuth2/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};

use crate::SESSIONS_WRITE;

/// 50 starts per IP in `Limit::attempts()`'s default hour.
pub(crate) const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 50, 3600)];

pub const ROUTE: Route = route!(
    GET "/v1/account/sessions/oauth2/:provider",
    name: "createOAuth2Session",
    sdk: "createOAuth2Session",
    scopes: SESSIONS_WRITE,
    labels: Labels { abuse: LIMITS, error_page: true, ..Labels::NONE },
    action: action
);

/// `GET /v1/account/sessions/oauth2/:provider`: the provider's login page, after which the
/// redirect signs the person in with a session cookie.
pub async fn action(context: &mut Context) -> Result<Response> {
    super::start(context, false).await
}
