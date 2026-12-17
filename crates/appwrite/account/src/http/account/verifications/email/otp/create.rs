//! `POST /v1/account/verifications/email/otp`: `Modules/Account/Http/Account/Verifications/Email/OTP/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::otp_token::OtpToken;
use appwrite_core::auth::proofs;
use appwrite_core::database::documents;
use appwrite_core::platform::ActionContext;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::tokens::{TokenMail, token_mail};
use crate::http::account::verifications::{issue, respond};
use crate::links::base_template;
use crate::{ACCOUNT, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/verifications/email/otp",
    name: "createEmailVerificationOTP",
    sdk: "createEmailVerificationOTP",
    scopes: ACCOUNT,
    event: "users.[userId].verification.[tokenId].create",
    audit: audit("verification.create", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `POST /v1/account/verifications/email/otp`: a 6-digit code that proves the account's
/// address, mailed to it.
pub async fn action(context: &mut Context) -> Result<Response> {
    let phrase = context.optional_bool("phrase", false)?;
    if context.state.config.smtp_host.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP Disabled"));
    }
    let Some(user) = context.user.clone() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    let email = user.email.clone().unwrap_or_default().to_lowercase();
    if email.is_empty() {
        return Err(Error::new(ErrorType::UserEmailNotFound));
    }
    if user.email_verification == Some(true) {
        return Err(Error::new(ErrorType::UserEmailAlreadyVerified));
    }
    let phrase = if phrase { proofs::phrase() } else { String::new() };

    let secret = proofs::code();
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_OTP);
    let token = crate::base::token_document(
        &ActionContext::new(context),
        &user.id,
        documents::internal_id(user.sequence),
        proofs::TOKEN_TYPE_VERIFICATION_OTP,
        &proofs::token_hash(&secret)?,
        expire.into(),
    );
    let token = issue(context, &user, &email, token).await?;

    let base = base_template(&ActionContext::new(context))?;
    let request = ActionContext::new(context);
    let mut mail = token_mail(
        &request,
        TokenMail {
            kind: "otpVerification",
            template: "otp-verification",
            file: "email-otp.tpl",
            params: &["hello", "description", "clientInfo", "thanks", "signature"],
            user: user.name.clone().map(Json::String).unwrap_or(Json::Null),
            email: user.email.as_deref().unwrap_or(""),
            name: user.name.as_deref().unwrap_or(""),
            phrase: &phrase,
            base: &base,
            leading: vec![("heading", Json::String(request.text("emails.otpVerification.heading", None)))],
            middle: vec![("otp", Json::String(secret.clone()))],
            branded_base: true,
            console_sender: true,
        },
    )?;
    mail.headers = OtpToken::headers(&secret, &context.request.origin(""));
    mail.enqueue(context).await;
    Ok(respond(context, &token, Some(&secret), &phrase, true))
}
