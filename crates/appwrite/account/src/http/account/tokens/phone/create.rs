//! `POST /v1/account/tokens/phone`: `Modules/Account/Http/Account/Tokens/Phone/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{Attributes, Token};
use appwrite_core::database::users::check_user_limit;
use appwrite_core::platform::ActionContext;
use appwrite_core::platform::{Authentication, Context, Labels, Limit, Part, Route};
use appwrite_core::template::{Template, strip_tags};
use appwrite_core::validators::{CustomId, Phone, calling_code};
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{self, new_user, store_target, store_user};
use crate::http::account::tokens::respond;
use crate::{GROUPS_AUTH, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("phone")], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/phone",
    aliases: &["/v1/account/sessions/phone"],
    name: "createPhoneToken",
    sdk: "createPhoneToken",
    scopes: SESSIONS_WRITE,
    audit: audit("session.create", ""),
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Phone), ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `POST /v1/account/tokens/phone`: a 6-digit code sent by SMS to the number (a project's mock
/// number gets its own code and no SMS), for a session of its account (a new account when the
/// number has none).
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.optional_str("userId", "unique()", &CustomId)?.unwrap_or_default();
    let phone = context.required_str("phone", &Phone::default())?;
    if context.state.config.sms_provider.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralPhoneDisabled, "Phone provider not configured"));
    }
    let user_id = if user_id == "unique()" { appwrite_core::database::unique_id() } else { user_id };

    let recipient = match base::user_by(&mut ActionContext::new(context), "phone", &phone).await? {
        Some(found) => found,
        None => register(context, &user_id, &phone).await?,
    };

    // A mock number gets its own code and no SMS.
    let mock = context.project.auth("mockNumbers").and_then(Json::as_array).and_then(|numbers| {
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
    let project = php_std::value::to_string(&appwrite_core::mail::project_name(context)).unwrap_or_default();
    let sms = if send { Some(sms(context, &project, token.id(), &secret, &phone)?) } else { None };

    // Stored under the lock a phone update takes, so a code is never issued for a number that
    // just changed. The SMS is queued once the token is committed.
    let db = context.db()?;
    let unchecked = db.authorization();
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
    if let Some(sms) = sms {
        context.enqueue(&context.state.config.queue_messaging, &sms).await;
    }
    db.purge_cached_document("users", recipient.id()).await?;
    if send {
        if let Some(code) = calling_code(&phone) {
            context.metric(&format!("auth.method.phone.{code}"), 1);
        }
        context.metric("auth.method.phone", 1);
    }

    context.events.audit_resource = Some(format!("user/{}", recipient.id()));
    let mut token = Token::from(&stored);
    // Only an API key may learn which account the number belongs to; anyone else gets the
    // token's ID, for clients that still redeem with userId.
    if context.key.is_none() {
        token.user_id = token.id.clone();
    }
    let encoded = proofs::session_store(recipient.id(), &secret)?;
    Ok(respond(context, &token, &encoded, ""))
}

/// A new account for `phone` (`Tokens/Phone/Create.php:96-160`), with an SMS target.
async fn register(context: &mut Context, user_id: &str, phone: &str) -> Result<Document> {
    check_user_limit(context, false).await?;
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
    let created = store_user(&mut ActionContext::new(context), user).await?;
    store_target(&mut ActionContext::new(context), &created, "sms", phone).await?;
    context.db()?.purge_cached_document("users", created.id()).await?;
    Ok(created)
}

/// The SMS of the code (`Tokens/Phone/Create.php:186-218`): the locale's verification text with
/// `project` and the code, its tags stripped, in the SMS base template.
pub(crate) fn sms(context: &Context, project: &str, id: &str, secret: &str, phone: &str) -> Result<Json> {
    let base = appwrite_core::mail::template_file(context, "sms-base.tpl")?;
    let content = Template::from_string(context.text("sms.verification.body", None))?
        .param("{{project}}", project, true)
        .param("{{secret}}", secret, true);
    let content = strip_tags(&content.render());
    let message = base.param("{{token}}", &content, true).render();
    Ok(appwrite_core::mail::sms(&context.project, id, &message, phone))
}
