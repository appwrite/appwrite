//! `GET /v1/users/:userId/mfa/challenges/:challengeId`: `Modules/Users/Http/Users/MFA/Challenges/Get.php`.

use utopia_database::datetime::Timestamp;
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::database::documents::{self, Challenge};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::MfaChallengeSecretModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::READ;
use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/mfa/challenges/:challengeId",
    name: "getUserMFAChallenge",
    sdk: "getMFAChallenge",
    scopes: READ,
    action: action
);

/// `GET /v1/users/:userId/mfa/challenges/:challengeId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let challenge_id = context.required_str("challengeId", &Text::new(256))?;
    let user = base::user_or_404(context, &user_id).await?;
    let db = context.db()?;
    let challenge = documents::get::<Challenge>(&db, "challenges", &challenge_id).await?;
    let now = Timestamp::now();
    let valid = matches!(&challenge, Some(c) if c.user_id == user.id
        && c.kind.as_deref() == Some("custom")
        && c.expire.map(|e| e >= now).unwrap_or(false));
    let Some(challenge) = challenge.filter(|_| valid) else {
        return Err(Error::new(ErrorType::UserInvalidToken));
    };
    Ok(context.ok(&MfaChallengeSecretModel { challenge: &challenge }))
}
