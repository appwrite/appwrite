//! `POST /v1/account/tokens/magic-url`: `Modules/Account/Http/Account/Tokens/MagicURL/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{Attributes, Token};
use appwrite_core::params;
use appwrite_core::platform::params::Bool;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::template::with_query;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::tokens::{Recipient, TokenMail, register, respond, token_mail};
use crate::http::inputs::{EmailInput, RedirectUrl, UniqueUserId};
use crate::{GROUPS_AUTH, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 60, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 60, 3600),
];

params! { Params {
    user_id: param!("userId", UniqueUserId, "ID for a new account: if the email address has never been used, a new account is created with this ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars. If the address already has an account, it keeps its own ID. The link sent to the user carries tokenId and secret for createSession."),
    email: param!("email", EmailInput, "User email."),
    url: param!("url", RedirectUrl(true), "URL to redirect the user back to your app from the magic URL login. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API."),
    phrase: param!("phrase", Bool(false), "Toggle for security phrase. If enabled, email will be send with a randomly generated phrase and the phrase will also be included in the response. Confirming phrases match increases the security of your authentication flow."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/tokens/magic-url",
    aliases: &["/v1/account/sessions/magic-url"],
    name: "createMagicURLToken",
    sdk: "createMagicURLToken",
    scopes: SESSIONS_WRITE,
    audit: audit("session.create", ""),
    groups: GROUPS_AUTH,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::MagicUrl), ..Labels::NONE },
    dry_run: true,
    summary: "Create magic URL token",
    description: "/docs/references/account/create-token-magic-url.md",
    group: "tokens",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "token")],
    serve: Rust(action)
);

/// `POST /v1/account/tokens/magic-url`: a link mailed to the address that signs into its
/// account (a new account when the address has none), back to `url` on an allowed host.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user_id = params.user_id;
    let email = params.email;
    let url = params.url;
    let phrase = params.phrase;
    if context.config().smtp_host.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralSmtpDisabled, "SMTP disabled"));
    }
    let phrase = if phrase { proofs::phrase() } else { String::new() };
    let user_id = if user_id == "unique()" { appwrite_core::database::unique_id() } else { user_id };

    let recipient = register(context, &user_id, &email, Recipient::MagicUrl).await?;
    let secret = proofs::token(proofs::TOKEN_LENGTH_MAGIC_URL)?;
    let expire = Timestamp::now().add_seconds(proofs::TOKEN_EXPIRATION_CONFIRM).format_tz();
    let hash = proofs::token_hash(&secret)?;
    let token =
        crate::base::new_token(context, &recipient, proofs::TOKEN_TYPE_MAGIC_URL, &hash, expire.as_str().into());
    let (token, deliverable) = crate::base::store_email_token(context, recipient.id(), &email, token).await?;

    let url = if url.is_empty() { default_url(context) } else { url };
    let url = with_query(
        &url,
        &[
            ("userId", recipient.id()),
            ("tokenId", token.id()),
            ("secret", &secret),
            ("expire", &expire),
            ("project", &context.project().id),
        ],
    );
    let mail = token_mail(
        context,
        TokenMail {
            kind: "magicSession",
            template: appwrite_core::mail::TEMPLATE_MAGIC_URL,
            file: "email-magic-url.tpl",
            params: &["hello", "optionButton", "buttonText", "optionUrl", "clientInfo", "thanks", "signature"],
            user: recipient.json("name").unwrap_or(Json::Null),
            email: &email,
            name: "",
            phrase: &phrase,
            base: "",
            leading: Vec::new(),
            middle: vec![("redirect", Json::String(url))],
            branded_base: false,
            console_sender: false,
        },
    )?;
    if deliverable {
        context.enqueue_mail(&mail).await;
        if mail.smtp.is_empty() {
            context.metric("auth.method.email", 1);
        }
    }

    context.events().audit_resource = Some(format!("user/{}", recipient.id()));
    let mut token = Token::from(&token);
    // Only an API key may learn which account the email belongs to; the mailed link carries
    // the account's own ID.
    if !context.has_api_key() {
        token.user_id = user_id;
    }
    Ok(respond(context, &token, &secret, &phrase))
}

/// The console's magic URL page: `consoleUrl`, with the request's port when the console URL is
/// derived (not set explicitly) and the port is not the scheme's default.
fn default_url(context: &ActionContext<'_>) -> String {
    let config = context.config();
    let protocol = config.link_scheme;
    let port = context.port();
    let mut base = config.platform.get("consoleUrl").and_then(Json::as_str).unwrap_or("").to_owned();
    let default = if protocol == "https" { "443" } else { "80" };
    if !config.console_url_explicit && !port.is_empty() && port != default {
        base.push(':');
        base.push_str(&port);
    }
    format!("{base}/auth/magic-url")
}
