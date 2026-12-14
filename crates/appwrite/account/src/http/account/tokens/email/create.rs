//! `POST /v1/account/tokens/email`: `Modules/Account/Http/Account/Tokens/Email/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_emails::EmailValidator;
use utopia_http::Response;

use appwrite_core::auth::otp_token::OtpToken;
use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{Attributes, Token};
use appwrite_core::platform::{Authentication, Context, Labels, Limit, Part, Route};
use appwrite_core::validators::CustomId;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::tokens::{Recipient, TokenMail, register, respond, token_mail};
use crate::{GROUPS_AUTH, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/email",
    name: "createEmailToken",
    sdk: "createEmailToken",
    scopes: SESSIONS_WRITE,
    audit: audit("session.create", ""),
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::EmailOtp), ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `POST /v1/account/tokens/email`: a 6-digit code mailed to the address, for a session of its
/// account (a new account when the address has none). Only an API key learns which account the
/// address belongs to.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.optional_str("userId", "unique()", &CustomId)?.unwrap_or_default();
    let email = context.required_str("email", &EmailValidator::default())?;
    let phrase = context.optional_bool("phrase", false)?;
    if context.state.config.smtp_host.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP disabled"));
    }
    let phrase = if phrase { proofs::phrase() } else { String::new() };
    let user_id = if user_id == "unique()" { appwrite_core::database::unique_id() } else { user_id };

    let recipient = register(context, &user_id, &email, Recipient::Otp).await?;
    let secret = proofs::code();
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_OTP);
    let token = crate::base::new_token(
        context,
        &recipient,
        proofs::TOKEN_TYPE_EMAIL,
        &proofs::token_hash(&secret)?,
        expire.into(),
    );
    let (token, deliverable) = crate::base::store_email_token(context, recipient.id(), &email, token).await?;

    let Some(base) = appwrite_core::mail::base_template(&context.project) else {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, "Invalid template path"));
    };
    let mut mail = token_mail(
        context,
        TokenMail {
            kind: "otpSession",
            template: appwrite_core::mail::TEMPLATE_OTP,
            file: "email-otp.tpl",
            params: &["hello", "description", "clientInfo", "thanks", "signature"],
            user: recipient.json("name").unwrap_or(Json::Null),
            email: &email,
            name: "",
            phrase: &phrase,
            base: &base,
            leading: vec![("heading", Json::String(context.text("emails.otpSession.heading", None)))],
            middle: vec![("otp", Json::String(secret.clone()))],
            branded_base: true,
            console_sender: false,
        },
    )?;
    if deliverable {
        mail.headers = OtpToken::headers(&secret, &context.request.origin(""));
        mail.enqueue(context).await;
    }

    context.events.audit_resource = Some(format!("user/{}", recipient.id()));
    let mut token = Token::from(&token);
    // Only an API key may learn which account the email belongs to; anyone else gets the
    // token's ID, for clients that still redeem with userId.
    if context.key.is_none() {
        token.user_id = token.id.clone();
    }
    Ok(respond(context, &token, &secret, &phrase))
}
