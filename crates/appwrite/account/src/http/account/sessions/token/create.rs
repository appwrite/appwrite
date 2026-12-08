//! `POST /v1/account/sessions/token`: `Modules/Account/Http/Account/Sessions/Token/Create.php`.

use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::uid;

use crate::base;
use crate::{GROUPS_SESSION, SESSIONS_WRITE, audit};

/// Guesses at one token are counted per ID, from any caller.
const LIMITS: &[Limit] = &[
    Limit::failures(&[Part::Url, Part::Ip, Part::Param("tokenId")], 10, 3600).everyone(),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Param("tokenId")], 10, 3600).everyone(),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Ip], 100, 3600),
];

pub const ROUTE: Route = route!(
    POST "/v1/account/sessions/token",
    name: "createSession",
    sdk: "createSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{response.userId}"),
    groups: GROUPS_SESSION,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `POST /v1/account/sessions/token`: a session for the token `secret` proves, named by
/// `tokenId` (older clients' `userId`, which the 3.0.0 request filter renames).
pub async fn action(context: &mut Context) -> Result<Response> {
    let token_id = context.required_str("tokenId", &uid())?;
    let secret = context.required_str("secret", &Text::new(512))?;
    base::create_session(context, &token_id, &secret, None).await
}
