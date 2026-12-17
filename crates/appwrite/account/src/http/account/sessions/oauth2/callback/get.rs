//! `GET /v1/account/sessions/oauth2/callback/:provider/:projectId`:
//! `Modules/Account/Http/Account/Sessions/OAuth2/Callback/Get.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Route};

use crate::PUBLIC;

/// No SDK method, so no namespace.
pub const ROUTE: Route = Route {
    namespace: "",
    ..route!(
        GET "/v1/account/sessions/oauth2/callback/:provider/:projectId",
        name: "getOAuth2Callback",
        sdk: "",
        scopes: PUBLIC,
        groups: super::GROUPS,
        labels: Labels { error_page: true, ..Labels::NONE },
        serve: Rust(action)
    )
};

/// `GET /v1/account/sessions/oauth2/callback/:provider/:projectId`: on to the redirect.
pub async fn action(context: &mut Context) -> Result<Response> {
    super::forward(context).await
}
