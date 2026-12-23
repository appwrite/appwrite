//! `POST /v1/account/verifications/email/otp`: `Modules/Account/Http/Account/Verifications/Email/OTP/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::otp_token::OtpToken;
use appwrite_core::auth::proofs;
use appwrite_core::database::documents;
use appwrite_core::params;
use appwrite_core::platform::params::Bool;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::tokens::{TokenMail, token_mail};
use crate::http::account::verifications::{issue, respond};
use crate::links::base_template;
use crate::{ACCOUNT, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::ProjectId, Part::Url, Part::UserId], 10, 3600)];

params! { Params {
    phrase: param!("phrase", Bool(false), "Toggle for security phrase. If enabled, email will be sent with a randomly generated phrase and the phrase will also be included in the response. Confirming phrases match increases the security of your authentication flow."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/verifications/email/otp",
    name: "createEmailVerificationOTP",
    sdk: "createEmailVerificationOTP",
    scopes: ACCOUNT,
    event: "users.[userId].verification.[tokenId].create",
    audit: audit("verification.create", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Create email verification (OTP)",
    description: "/docs/references/account/create-email-verification-otp.md",
    group: "verification",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "token")],
    serve: Rust(action)
);

/// `POST /v1/account/verifications/email/otp`: a 6-digit code that proves the account's
/// address, mailed to it.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let phrase = params.phrase;
    if context.config().smtp_host.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP Disabled"));
    }
    let Some(user) = context.user().cloned() else {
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
        context,
        &user.id,
        documents::internal_id(&user.sequence),
        proofs::TOKEN_TYPE_VERIFICATION_OTP,
        &proofs::token_hash(&secret)?,
        expire.into(),
    );
    let token = issue(context, &user, &email, token).await?;

    let base = base_template(context)?;
    let mut mail = token_mail(
        context,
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
            leading: vec![("heading", Json::String(context.text("emails.otpVerification.heading", None)))],
            middle: vec![("otp", Json::String(secret.clone()))],
            branded_base: true,
            console_sender: true,
        },
    )?;
    mail.headers = OtpToken::headers(&secret, &context.origin(""));
    context.enqueue_mail(&mail).await;
    if mail.smtp.is_empty() {
        context.metric("auth.method.email", 1);
    }
    Ok(respond(context, &token, Some(&secret), &phrase, true))
}
