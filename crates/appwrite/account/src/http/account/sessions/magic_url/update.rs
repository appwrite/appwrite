//! `PUT /v1/account/sessions/magic-url`: `Modules/Account/Http/Account/Sessions/MagicURL/Update.php`.

use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::auth::proofs::TOKEN_LENGTH_MAGIC_URL;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::CustomId;

use crate::base;
use crate::{GROUPS_SESSION, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::failures(&[Part::Url, Part::Ip, Part::Param("userId")], 10, 3600).everyone(),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone(),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Ip], 100, 3600),
];

pub const ROUTE: Route = route!(
    PUT "/v1/account/sessions/magic-url",
    name: "updateMagicURLSession",
    sdk: "updateMagicURLSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{response.userId}"),
    groups: GROUPS_SESSION,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `PUT /v1/account/sessions/magic-url`: a session for a magic URL's secret. The session's
/// secret is as long as a magic URL's (the route's token proof is `Token(64)`).
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &CustomId)?;
    let secret = context.required_str("secret", &Text::new(512))?;
    base::create_session(context, &user_id, &secret, "", Some(TOKEN_LENGTH_MAGIC_URL)).await
}
