//! `POST /v1/account/recovery/otp`: `Modules/Account/Http/Account/Recovery/OTP/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::otp_token::OtpToken;
use appwrite_core::auth::proofs;
use appwrite_core::params;
use appwrite_core::platform::params::Bool;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::recovery::{issue, respond};
use crate::http::account::tokens::{TokenMail, token_mail};
use crate::http::inputs::EmailInput;
use crate::links::base_template;
use crate::{SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

params! { Params {
    email: param!("email", EmailInput, "User email."),
    phrase: param!("phrase", Bool(false), "Toggle for security phrase. If enabled, email will be sent with a randomly generated phrase and the phrase will also be included in the response. Confirming phrases match increases the security of your authentication flow."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/recovery/otp",
    name: "createRecoveryOTP",
    sdk: "createRecoveryOTP",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].recovery.[tokenId].create",
    audit: audit("recovery.create", ""),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Create password recovery (OTP)",
    description: "/docs/references/account/create-recovery-otp.md",
    group: "recovery",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "token")],
    serve: Rust(action)
);

/// `POST /v1/account/recovery/otp`: a 6-digit code that resets the password of the address's
/// account, mailed to it. An address without an account answers the same and nothing is sent.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let email = params.email;
    let phrase = params.phrase;
    if context.config().smtp_host.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP Disabled"));
    }
    let email = email.to_lowercase();
    let phrase = if phrase { proofs::phrase() } else { String::new() };
    let secret = proofs::code();
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_OTP);
    let hash = proofs::token_hash(&secret)?;
    let issued = issue(context, &email, proofs::TOKEN_TYPE_RECOVERY_OTP, &hash, expire.into()).await?;

    if let Some(profile) = &issued.profile {
        let base = base_template(context)?;
        let mut mail = token_mail(
            context,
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
                leading: vec![("heading", Json::String(context.text("emails.otpRecovery.heading", None)))],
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
    }
    Ok(respond(context, &issued, &secret, &phrase))
}
