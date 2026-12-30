//! `PUT /v1/account/sessions/phone`: `Modules/Account/Http/Account/Sessions/Phone/Update.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::params::{RequiredText, SdkOptions};
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};

use crate::base;
use crate::http::inputs::Custom;
use crate::{GROUPS_SESSION, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::Url, Part::Ip, Part::Param("userId")], 10, 3600).everyone(),
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone(),
];

params! { Params {
    user_id: param!("userId", Custom, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    secret: param!("secret", RequiredText(512), "Valid verification token."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/account/sessions/phone",
    name: "updatePhoneSession",
    sdk: "updatePhoneSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{response.userId}"),
    groups: GROUPS_SESSION,
    labels: Labels { abuse: LIMITS, audit_method: "phone", ..Labels::NONE },
    dry_run: true,
    summary: "Update phone session",
    description: "/docs/references/account/create-session-legacy.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "session")],
    sdk_options: SdkOptions::Deprecated {since:"1.6.0",replacement:"account.createSession"},
    serve: Rust(action)
);

/// `PUT /v1/account/sessions/phone`: a session for a phone token's secret.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let secret = params.secret;
    base::create_session(context, &user_id, &secret, None).await
}
