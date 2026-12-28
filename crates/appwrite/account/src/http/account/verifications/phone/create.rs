//! `POST /v1/account/verifications/phone`: `Modules/Account/Http/Account/Verifications/Phone/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{self, Attributes, Token};
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::response::TokenModel;
use appwrite_core::validators::calling_code;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::user_role;
use crate::http::account::tokens::phone::create::sms;
use crate::{ACCOUNT, GROUPS_AUTH, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

params! { Params {} }

pub const ROUTE: Route = route!(
    POST "/v1/account/verifications/phone",
    aliases: &["/v1/account/verification/phone"],
    name: "createPhoneVerification",
    sdk: "createPhoneVerification",
    scopes: ACCOUNT,
    event: "users.[userId].verification.[tokenId].create",
    audit: audit("verification.create", "user/{response.userId}"),
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Phone), ..Labels::NONE },
    dry_run: true,
    summary: "Create phone verification",
    description: "/docs/references/account/create-phone-verification.md",
    group: "verification",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "token")],
    serve: Rust(action)
);

/// `POST /v1/account/verifications/phone`: a 6-digit code that proves the account's number,
/// sent by SMS (a project's mock number gets its own code and no SMS).
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    if context.config().sms_provider.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralPhoneDisabled, "Phone provider not configured"));
    }
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    let phone = user.phone.clone().unwrap_or_default();
    if phone.is_empty() {
        return Err(Error::new(ErrorType::UserPhoneNotFound));
    }
    if user.phone_verification == Some(true) {
        return Err(Error::new(ErrorType::UserPhoneAlreadyVerified));
    }

    let mock = context.project().auth("mockNumbers").and_then(Json::as_array).and_then(|numbers| {
        numbers.iter().find(|n| n.get("phone").and_then(Json::as_str) == Some(phone.as_str())).cloned()
    });
    let send = mock.is_none();
    let secret = match &mock {
        Some(number) => php_std::value::to_string(number.get("otp").unwrap_or(&Json::Null)).unwrap_or_default(),
        None => proofs::code(),
    };
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_CONFIRM);
    let token = crate::base::token_document(
        context,
        &user.id,
        documents::internal_id(&user.sequence),
        proofs::TOKEN_TYPE_PHONE,
        &proofs::token_hash(&secret)?,
        expire.into(),
    );
    context.authorization().add_role(&user_role(&user.id));
    let sms = match send {
        true => Some(sms(context, &context.project().name, token.id(), &secret, &phone)?),
        false => None,
    };

    // Stored under the user lock the phone update takes, so a code is never issued for a
    // number that just changed. The SMS is queued once the token is committed.
    let db = context.db()?;
    context.commit();
    let stored = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let token = token.clone();
        let id = user.id.clone();
        let phone = phone.clone();
        async move {
            let current = db.authorization().skip(db.get_document("users", &id, Vec::new(), true)).await?;
            if current.string("phone").as_deref() != Some(phone.as_str()) {
                return Ok(None);
            }
            db.create_document("tokens", token).await.map(Some)
        }
    }))
    .await?;
    let Some(stored) = stored else {
        return Err(Error::new(ErrorType::UserPhoneNotFound));
    };
    if let Some(sms) = sms
        && let Err(e) = context.enqueue_required(&context.config().queue_messaging, &sms).await
    {
        // A code that could not be sent is not kept.
        db.delete_document("tokens", stored.id()).await?;
        db.purge_cached_document("users", &user.id).await?;
        return Err(e);
    }
    db.purge_cached_document("users", &user.id).await?;
    if send {
        if let Some(code) = calling_code(&phone) {
            context.metric(&format!("auth.method.phone.{code}"), 1);
        }
        context.metric("auth.method.phone", 1);
    }

    let token = Token::from(&stored);
    context.event_param("userId", user.id.clone());
    context.event_param("tokenId", token.id.clone());
    let model =
        TokenModel { token: &token, secret: Some(&secret), phrase: "", reveal: false, render: context.render() };
    context.event_payload_sensitive(&model, &["secret"]);
    Ok(context.created(&model))
}
