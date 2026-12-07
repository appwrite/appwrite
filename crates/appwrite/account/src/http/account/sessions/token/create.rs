//! `POST /v1/account/sessions/token`: `Modules/Account/Http/Account/Sessions/Token/Create.php`.

use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::{CustomId, uid};
use appwrite_core::{Error, ErrorType, Result};

use crate::base;
use crate::{GROUPS_SESSION, SESSIONS_WRITE, audit};

/// Guesses at one token are counted per ID whichever param carries it, from any caller.
const LIMITS: &[Limit] = &[
    Limit::failures(&[Part::Url, Part::Ip, Part::Param("tokenId|userId")], 10, 3600).everyone(),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Param("tokenId|userId")], 10, 3600).everyone(),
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
/// `tokenId` (or, from older clients, `userId`).
pub async fn action(context: &mut Context) -> Result<Response> {
    let token_id = context.optional_str("tokenId", "", &uid())?.unwrap_or_default();
    let secret = context.required_str("secret", &Text::new(512))?;
    let user_id = context.optional_str("userId", "", &CustomId)?.unwrap_or_default();
    // One handle per request, so the guess limits count it once whichever name carries it.
    if user_id.is_empty() == token_id.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, "Pass exactly one of tokenId and userId."));
    }
    base::create_session(context, &user_id, &secret, &token_id, None).await
}
