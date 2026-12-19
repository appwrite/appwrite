//! `GET /v1/users/:userId/mfa/challenges/:challengeId`: `Modules/Users/Http/Users/MFA/Challenges/Get.php`.

use crate::READ;
use crate::base;
use appwrite_core::database::documents::{self, Challenge};
use appwrite_core::platform::params::{RequiredText, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::MfaChallengeSecretModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    challenge_id: param!("challengeId", RequiredText(256), "ID of the challenge."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/mfa/challenges/:challengeId",
    name: "getUserMFAChallenge",
    sdk: "getMFAChallenge",
    scopes: READ,
    summary: "Get MFA challenge",
    description: "Get a custom MFA challenge for a user, including the code to be delivered through your own channel.",
    group: "mfa",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("mfaChallengeSecret")],
    sdk_aliases: &[],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/mfa/challenges/:challengeId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    let challenge = documents::get::<Challenge>(&db, "challenges", &params.challenge_id)
        .await?
        .filter(|challenge| challenge.is_current_for(&user, Timestamp::now()))
        .ok_or_else(|| Error::new(ErrorType::UserInvalidToken))?;
    Ok(context.ok(&MfaChallengeSecretModel { challenge: &challenge }))
}
