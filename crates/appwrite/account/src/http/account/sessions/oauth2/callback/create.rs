//! `POST /v1/account/sessions/oauth2/callback/:provider/:projectId`:
//! `Modules/Account/Http/Account/Sessions/OAuth2/Callback/Create.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Route};

use crate::PUBLIC;

/// No SDK method, so no namespace.
pub const ROUTE: Route = Route {
    namespace: "",
    ..route!(
        POST "/v1/account/sessions/oauth2/callback/:provider/:projectId",
        name: "createOAuth2Callback",
        sdk: "",
        scopes: PUBLIC,
        groups: super::GROUPS,
        labels: Labels { error_page: true, any_origin: true, ..Labels::NONE },
        dry_run: true,
        serve: Rust(action)
    )
};

/// `POST /v1/account/sessions/oauth2/callback/:provider/:projectId`: the form a provider posts,
/// on to the redirect.
pub async fn action(context: &mut Context) -> Result<Response> {
    super::forward(context).await
}
