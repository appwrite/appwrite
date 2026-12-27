//! `POST /v1/account/sessions/oauth2/callback/:provider/:projectId`:
//! `Modules/Account/Http/Account/Sessions/OAuth2/Callback/Create.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Labels, Route};

use super::Params;
use crate::PUBLIC;

/// No SDK method, so no namespace.
pub const ROUTE: Route = route!(
    POST "/v1/account/sessions/oauth2/callback/:provider/:projectId",
    name: "createOAuth2Callback",
    sdk: "",
    scopes: PUBLIC,
    groups: super::GROUPS,
    labels: Labels { error_page: true, any_origin: true, ..Labels::NONE },
    dry_run: true,
    summary: "Forward OAuth2 callback",
    description: "",
    group: "sessions",
    auth: &[],
    content_type: "text/html",
    params: Params,
    responses: &[(301, "none")],
    serve: Rust(action)
);

/// `POST /v1/account/sessions/oauth2/callback/:provider/:projectId`: the form a provider posts,
/// on to the redirect.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    Ok(super::forward(context, params))
}
