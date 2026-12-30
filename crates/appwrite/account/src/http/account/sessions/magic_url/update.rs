//! `PUT /v1/account/sessions/magic-url`: `Modules/Account/Http/Account/Sessions/MagicURL/Update.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::auth::proofs::TOKEN_LENGTH_MAGIC_URL;
use appwrite_core::params;
use appwrite_core::platform::params::{RequiredText, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};

use crate::base;
use crate::http::inputs::Custom;
use crate::{GROUPS_SESSION, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::failures(&[Part::Url, Part::Ip, Part::Param("userId")], 10, 3600).everyone(),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone(),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Ip], 100, 3600),
];

params! { Params {
    user_id: param!("userId", Custom, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    secret: param!("secret", RequiredText(512), "Valid verification token."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/account/sessions/magic-url",
    name: "updateMagicURLSession",
    sdk: "updateMagicURLSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{response.userId}"),
    groups: GROUPS_SESSION,
    labels: Labels { abuse: LIMITS, audit_method: "magic-url", ..Labels::NONE },
    dry_run: true,
    summary: "Update magic URL session",
    description: "/docs/references/account/create-session-legacy.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "session")],
    sdk_options: SdkOptions::Deprecated {since:"1.6.0",replacement:"account.createSession"},
    serve: Rust(action)
);

/// `PUT /v1/account/sessions/magic-url`: a session for a magic URL's secret. The session's
/// secret is as long as a magic URL's (the route's token proof is `Token(64)`).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let secret = params.secret;
    base::create_session(context, &user_id, &secret, Some(TOKEN_LENGTH_MAGIC_URL)).await
}
