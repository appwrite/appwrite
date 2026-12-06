//! `PUT /v1/account/sessions/phone`: `Modules/Account/Http/Account/Sessions/Phone/Update.php`.

use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::CustomId;

use crate::base;
use crate::{GROUPS_SESSION, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::Url, Part::Ip, Part::Param("userId")], 10, 3600).everyone(),
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("userId")], 10, 3600).everyone(),
];

pub const ROUTE: Route = route!(
    PUT "/v1/account/sessions/phone",
    name: "updatePhoneSession",
    sdk: "updatePhoneSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{response.userId}"),
    groups: GROUPS_SESSION,
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `PUT /v1/account/sessions/phone`: a session for a phone token's secret.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &CustomId)?;
    let secret = context.required_str("secret", &Text::new(512))?;
    base::create_session(context, &user_id, &secret, "", None).await
}
