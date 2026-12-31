//! `POST /v1/account/tokens/phone`: `Modules/Account/Http/Account/Tokens/Phone/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{Attributes, Token};
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::template::{Template, strip_tags};
use appwrite_core::validators::calling_code;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{self, new_user, store_target, store_user};
use crate::http::account::tokens::{check_new_id, respond};
use crate::http::inputs::{PhoneInput, UniqueUserId};
use crate::{GROUPS_AUTH, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("phone")], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

params! { Params {
    user_id: param!("userId", UniqueUserId, "ID for a new account: if the phone number has never been used, a new account is created with this ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars. If the number already has an account, it keeps its own ID. Either way, pass the returned token's `$id` as tokenId to createSession."),
    phone: param!("phone", PhoneInput, "Phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/phone",
    aliases: &["/v1/account/sessions/phone"],
    name: "createPhoneToken",
    sdk: "createPhoneToken",
    scopes: SESSIONS_WRITE,
    audit: audit("session.create", ""),
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Phone), audit_method: "phone", ..Labels::NONE },
    dry_run: true,
    summary: "Create phone token",
    description: "/docs/references/account/create-token-phone.md",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "token")],
    serve: Rust(action)
);

/// `POST /v1/account/tokens/phone`: a 6-digit code sent by SMS to the number (a project's mock
/// number gets its own code and no SMS), for a session of its account (a new account when the
/// number has none).
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let phone = params.phone;
    if context.config().sms_provider.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralPhoneDisabled, "Phone provider not configured"));
    }
    let user_id = if user_id == "unique()" { appwrite_core::database::unique_id() } else { user_id };

    let recipient = match base::user_by(context, "phone", &phone).await? {
        Some(found) => found,
        None => register(context, &user_id, &phone).await?,
    };

    // A mock number gets its own code and no SMS.
    let mock = context.project().auth("mockNumbers").and_then(Json::as_array).and_then(|numbers| {
        numbers.iter().find(|n| n.get("phone").and_then(Json::as_str) == Some(phone.as_str())).cloned()
    });
    let send = mock.is_none();
    let secret = match &mock {
        Some(number) => php_std::value::to_string(number.get("otp").unwrap_or(&Json::Null)).unwrap_or_default(),
        None => proofs::code(),
    };
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_OTP);
    let token =
        base::new_token(context, &recipient, proofs::TOKEN_TYPE_PHONE, &proofs::token_hash(&secret)?, expire.into());
    let project = php_std::value::to_string(&context.project_name()).unwrap_or_default();
    let sms = if send { Some(sms(context, &project, token.id(), &secret, &phone)?) } else { None };

    // Stored under the lock a phone update takes, so a code is never issued for a number that
    // just changed. The SMS is queued once the token is committed.
    let db = context.db()?;
    let unchecked = db.authorization();
    context.commit();
    let stored = unchecked
        .skip(Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let token = token.clone();
            let recipient = recipient.id().to_owned();
            let phone = phone.clone();
            async move {
                let current = db.get_document("users", &recipient, Vec::new(), true).await?;
                if current.string("phone").as_deref() != Some(phone.as_str()) {
                    return Ok(None);
                }
                db.create_document("tokens", token).await.map(Some)
            }
        })))
        .await?;
    let Some(stored) = stored else {
        return Err(Error::new(ErrorType::UserPhoneNotFound));
    };
    if let Some(sms) = sms
        && let Err(e) = context.enqueue_required(&context.config().queue_messaging, &sms).await
    {
        // A code that could not be sent is not kept.
        unchecked.skip(db.delete_document("tokens", stored.id())).await?;
        db.purge_cached_document("users", recipient.id()).await?;
        return Err(e);
    }
    db.purge_cached_document("users", recipient.id()).await?;
    if send {
        if let Some(code) = calling_code(&phone) {
            context.metric(&format!("auth.method.phone.{code}"), 1);
        }
        context.metric("auth.method.phone", 1);
    }

    context.events().audit_resource = Some(format!("user/{}", recipient.id()));
    let mut token = Token::from(&stored);
    // Only an API key may learn which account the number belongs to; anyone else gets the
    // token's ID, for clients that still redeem with userId.
    if !context.has_api_key() {
        token.user_id = token.id.clone();
    }
    let encoded = proofs::session_store(recipient.id(), &secret)?;
    Ok(respond(context, &token, &encoded, ""))
}

/// A new account for `phone` (`Tokens/Phone/Create.php:96-160`), with an SMS target.
async fn register(context: &mut ActionContext<'_>, user_id: &str, phone: &str) -> Result<Document> {
    check_new_id(user_id)?;
    context.check_user_limit(false).await?;
    let now = Value::from(Timestamp::now());
    let mut user = new_user(user_id);
    user.put("email", Value::Null);
    user.put("phone", Value::from(phone));
    user.put("emailVerification", Value::Bool(false));
    user.put("phoneVerification", Value::Bool(false));
    user.put("status", Value::Bool(true));
    user.put("password", Value::Null);
    user.put("passwordUpdate", Value::Null);
    user.put("registration", now.clone());
    user.put("reset", Value::Bool(false));
    user.put("prefs", Value::Object(Default::default()));
    user.put("sessions", Value::Null);
    user.put("tokens", Value::Null);
    user.put("memberships", Value::Null);
    user.put("search", Value::from(format!("{user_id} {phone}").as_str()));
    user.put("accessedAt", now);
    for key in ["emailCanonical", "emailIsCanonical", "emailIsCorporate", "emailIsDisposable", "emailIsFree"] {
        user.put(key, Value::Null);
    }
    let created = store_user(context, user).await?;
    store_target(context, &created, "sms", phone).await?;
    context.db()?.purge_cached_document("users", created.id()).await?;
    Ok(created)
}

/// The SMS of the code (`Tokens/Phone/Create.php:186-218`): the locale's verification text with
/// `project` and the code, its tags stripped, in the SMS base template.
pub(crate) fn sms(context: &ActionContext<'_>, project: &str, id: &str, secret: &str, phone: &str) -> Result<Json> {
    let base = context.template_file("sms-base.tpl")?;
    let content = Template::from_string(context.text("sms.verification.body", None))?
        .param("{{project}}", project, true)
        .param("{{secret}}", secret, true);
    let content = strip_tags(&content.render());
    let message = base.param("{{token}}", &content, true).render();
    Ok(appwrite_core::mail::sms(context.project(), id, &message, phone))
}
