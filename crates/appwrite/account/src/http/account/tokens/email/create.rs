//! `POST /v1/account/tokens/email`: `Modules/Account/Http/Account/Tokens/Email/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::otp_token::OtpToken;
use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{Attributes, Token};
use appwrite_core::params;
use appwrite_core::platform::params::Bool;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::tokens::{Recipient, TokenMail, register, respond, token_mail};
use crate::http::inputs::{EmailInput, UniqueUserId};
use crate::{GROUPS_AUTH, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 10, 3600),
];

params! { Params {
    user_id: param!("userId", UniqueUserId, "ID for a new account: if the email address has never been used, a new account is created with this ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars. If the address already has an account, it keeps its own ID. Either way, pass the returned token's `$id` as tokenId to createSession."),
    email: param!("email", EmailInput, "User email."),
    phrase: param!("phrase", Bool(false), "Toggle for security phrase. If enabled, email will be send with a randomly generated phrase and the phrase will also be included in the response. Confirming phrases match increases the security of your authentication flow."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/email",
    name: "createEmailToken",
    sdk: "createEmailToken",
    scopes: SESSIONS_WRITE,
    audit: audit("session.create", ""),
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::EmailOtp), ..Labels::NONE },
    dry_run: true,
    summary: "Create email token (OTP)",
    description: "/docs/references/account/create-token-email.md",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "token")],
    serve: Rust(action)
);

/// `POST /v1/account/tokens/email`: a 6-digit code mailed to the address, for a session of its
/// account (a new account when the address has none). Only an API key learns which account the
/// address belongs to.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let email = params.email;
    let phrase = params.phrase;
    if context.config().smtp_host.is_empty() {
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

    let Some(base) = appwrite_core::mail::base_template(context.project()) else {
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
        mail.headers = OtpToken::headers(&secret, &context.origin(""));
        context.enqueue_mail(&mail).await;
        if mail.smtp.is_empty() {
            context.metric("auth.method.email", 1);
        }
    }

    context.events().audit_resource = Some(format!("user/{}", recipient.id()));
    let mut token = Token::from(&token);
    // Only an API key may learn which account the email belongs to; anyone else gets the
    // token's ID, for clients that still redeem with userId.
    if !context.has_api_key() {
        token.user_id = token.id.clone();
    }
    Ok(respond(context, &token, &secret, &phrase))
}
