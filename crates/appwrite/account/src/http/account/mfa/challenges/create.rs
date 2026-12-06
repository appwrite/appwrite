//! `POST /v1/account/mfa/challenges`: `Modules/Account/Http/Account/MFA/Challenges/Create.php`.

use serde_json::{Map, Value as Json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::WhiteList;

use appwrite_core::auth::otp_token::OtpToken;
use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{self, Attributes, Challenge};
use appwrite_core::database::unique_id;
use appwrite_core::platform::{Context, Impersonation, Labels, Limit, Part, Route};
use appwrite_core::response::MfaChallengeModel;
use appwrite_core::validators::calling_code;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::owner_permissions;
use crate::http::account::mfa::challenges::{RECOVERY_CODE, check_enabled};
use crate::http::account::tokens::{TokenMail, token_mail};
use crate::links::base_template;
use crate::{ACCOUNT, GROUPS_MFA, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/mfa/challenges",
    aliases: &["/v1/account/mfa/challenge"],
    name: "createMFAChallenge",
    sdk: "createMfaChallenge",
    scopes: ACCOUNT,
    event: "users.[userId].challenges.[challengeId].create",
    audit: audit("challenge.create", "user/{response.userId}"),
    groups: GROUPS_MFA,
    labels: Labels { abuse: LIMITS, impersonation: Some(Impersonation::Allow), ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `POST /v1/account/mfa/challenges`: a challenge of `factor`. Its code goes by email or SMS
/// to the account's verified address; a TOTP, recovery code or custom challenge sends nothing.
pub async fn action(context: &mut Context) -> Result<Response> {
    let factors = ["email", "phone", "totp", RECOVERY_CODE, "custom"];
    let mut factor = context.required_str("factor", &WhiteList::new(&factors))?;
    // The whitelist matches case-insensitively, so store the spelling the update compares.
    if factor.eq_ignore_ascii_case(RECOVERY_CODE) {
        factor = RECOVERY_CODE.to_owned();
    }
    check_enabled(context, &factor)?;
    let Some(user) = context.user.clone() else {
        return Err(Error::internal("The request has no user"));
    };
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_CONFIRM);
    let code = proofs::code();
    let mut challenge = Document::default();
    challenge.put("$id", Value::from(unique_id().as_str()));
    challenge.put("userId", Value::from(user.id.as_str()));
    challenge.put("userInternalId", documents::internal_id(user.sequence));
    challenge.put("type", Value::from(factor.as_str()));
    challenge.put("token", Value::from(proofs::session_secret().as_str()));
    challenge.put("code", Value::from(code.as_str()));
    challenge.put("expire", expire.into());
    challenge.put("$permissions", owner_permissions(&user.id));

    let mut sms = None;
    let mut mail = None;
    let address = match factor.as_str() {
        "phone" => {
            if context.state.config.sms_provider.is_empty() {
                return Err(Error::with_message(ErrorType::GeneralPhoneDisabled, "Phone provider not configured"));
            }
            let phone = user.phone.clone().unwrap_or_default();
            if phone.is_empty() {
                return Err(Error::new(ErrorType::UserPhoneNotFound));
            }
            if user.phone_verification != Some(true) {
                return Err(Error::new(ErrorType::UserPhoneNotVerified));
            }
            // The SMS carries the bare code, not the locale's text.
            sms = Some(appwrite_core::mail::sms(&context.project, challenge.id(), &code, &phone));
            if let Some(country) = calling_code(&phone) {
                context.metric(&format!("auth.method.phone.{country}"), 1);
            }
            context.metric("auth.method.phone", 1);
            Some(("phone", user.phone.clone()))
        }
        "email" => {
            if context.state.config.smtp_host.is_empty() {
                return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP disabled"));
            }
            let email = user.email.clone().unwrap_or_default();
            if email.is_empty() {
                return Err(Error::new(ErrorType::UserEmailNotFound));
            }
            if user.email_verification != Some(true) {
                return Err(Error::new(ErrorType::UserEmailNotVerified));
            }
            let base = base_template(context)?;
            let mut message = token_mail(
                context,
                TokenMail {
                    kind: "mfaChallenge",
                    template: "mfa-challenge",
                    file: "email-mfa-challenge.tpl",
                    params: &["hello", "description", "clientInfo", "thanks", "signature"],
                    user: user.name.clone().map(Json::String).unwrap_or(Json::Null),
                    email: &email,
                    name: "",
                    phrase: "",
                    base: &base,
                    leading: vec![("heading", Json::String(context.text("emails.mfaChallenge.heading", None)))],
                    middle: vec![("otp", Json::String(code.clone()))],
                    branded_base: true,
                    console_sender: false,
                },
            )?;
            // Unlike the token mails, no phrase or team variable and no sender override.
            message.variables.remove("phrase");
            message.variables.remove("team");
            message.custom_mail_options = Map::new();
            message.headers = OtpToken::headers(&code, &context.request.origin(""));
            mail = Some(message);
            Some(("email", user.email.clone()))
        }
        _ => None,
    };

    let db = context.db()?;
    let stored = match address {
        None => db.create_document("challenges", challenge).await?,
        // Stored under the user lock an address update takes, so a code never goes to an
        // address that just changed. The message is queued once the challenge is committed.
        Some((attribute, value)) => {
            let stored = Box::pin(db.with_transaction(|| {
                let db = db.clone();
                let challenge = challenge.clone();
                let id = user.id.clone();
                let value = value.clone();
                async move {
                    let current = db.get_document("users", &id, Vec::new(), true).await?;
                    if current.string(attribute) != value {
                        return Ok(None);
                    }
                    db.create_document("challenges", challenge).await.map(Some)
                }
            }))
            .await?;
            let Some(stored) = stored else {
                return Err(Error::new(match attribute {
                    "phone" => ErrorType::UserPhoneNotFound,
                    _ => ErrorType::UserEmailNotFound,
                }));
            };
            if let Some(sms) = sms {
                context.enqueue(&context.state.config.queue_messaging, &sms).await;
            }
            if let Some(mail) = mail {
                mail.enqueue(context).await;
            }
            stored
        }
    };

    let challenge = Challenge::from(&stored);
    context.event_param("userId", user.id.clone());
    context.event_param("challengeId", challenge.id.clone());
    Ok(context.created(&MfaChallengeModel { challenge: &challenge }))
}
