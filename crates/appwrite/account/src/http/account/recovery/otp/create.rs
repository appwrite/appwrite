//! `POST /v1/account/recovery/otp`: `Modules/Account/Http/Account/Recovery/OTP/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_emails::EmailValidator;
use utopia_http::Response;

use appwrite_core::auth::otp_token::OtpToken;
use appwrite_core::auth::proofs;
use appwrite_core::platform::ActionContext;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::recovery::{issue, respond};
use crate::http::account::tokens::{TokenMail, token_mail};
use crate::links::base_template;
use crate::{SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

pub const ROUTE: Route = route!(
    POST "/v1/account/recovery/otp",
    name: "createRecoveryOTP",
    sdk: "createRecoveryOTP",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].recovery.[tokenId].create",
    audit: audit("recovery.create", ""),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `POST /v1/account/recovery/otp`: a 6-digit code that resets the password of the address's
/// account, mailed to it. An address without an account answers the same and nothing is sent.
pub async fn action(context: &mut Context) -> Result<Response> {
    let email = context.required_str("email", &EmailValidator::default())?;
    let phrase = context.optional_bool("phrase", false)?;
    if context.state.config.smtp_host.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP Disabled"));
    }
    let email = email.to_lowercase();
    let phrase = if phrase { proofs::phrase() } else { String::new() };
    let secret = proofs::code();
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_OTP);
    let hash = proofs::token_hash(&secret)?;
    let issued = issue(context, &email, proofs::TOKEN_TYPE_RECOVERY_OTP, &hash, expire.into()).await?;

    if let Some(profile) = &issued.profile {
        let base = base_template(&ActionContext::new(context))?;
        let request = ActionContext::new(context);
        let mut mail = token_mail(
            &request,
            TokenMail {
                kind: "otpRecovery",
                template: "otp-recovery",
                file: "email-otp.tpl",
                params: &["hello", "description", "clientInfo", "thanks", "signature"],
                user: profile.name.clone().map(Json::String).unwrap_or(Json::Null),
                email: profile.email.as_deref().unwrap_or(""),
                name: profile.name.as_deref().unwrap_or(""),
                phrase: &phrase,
                base: &base,
                leading: vec![("heading", Json::String(request.text("emails.otpRecovery.heading", None)))],
                middle: vec![("otp", Json::String(secret.clone()))],
                branded_base: true,
                console_sender: true,
            },
        )?;
        mail.headers = OtpToken::headers(&secret, &context.request.origin(""));
        mail.enqueue(context).await;
    }
    Ok(respond(context, &issued, &secret, &phrase))
}
