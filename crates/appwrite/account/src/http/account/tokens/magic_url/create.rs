//! `POST /v1/account/tokens/magic-url`: `Modules/Account/Http/Account/Tokens/MagicURL/Create.php`.

use std::sync::Mutex;

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_emails::EmailValidator;
use utopia_http::Response;
use utopia_validators::object::Validator;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::Token;
use appwrite_core::platform::{Authentication, Context, Labels, Limit, Part, Route};
use appwrite_core::template::with_query;
use appwrite_core::validators::CustomId;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::tokens::{Recipient, TokenMail, register, respond, token_mail};
use crate::{GROUPS_AUTH, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 60, 3600),
    Limit::attempts(&[Part::Url, Part::Ip], 60, 3600),
];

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
    action: action
);

/// `POST /v1/account/tokens/magic-url`: a link mailed to the address that signs into its
/// account (a new account when the address has none), back to `url` on an allowed host.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.optional_str("userId", "unique()", &CustomId)?.unwrap_or_default();
    let email = context.required_str("email", &EmailValidator::default())?;
    let redirect = Redirect::of(context);
    let url = context.optional_str("url", "", &redirect)?.unwrap_or_default();
    let phrase = context.optional_bool("phrase", false)?;
    if context.state.config.smtp_host.is_empty() {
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
            ("project", &context.project.id),
        ],
    );
    let mail = token_mail(
        context,
        TokenMail {
            kind: "magicSession",
            template: appwrite_core::mail::TEMPLATE_MAGIC_URL,
            file: "email-magic-url.tpl",
            params: &["hello", "optionButton", "buttonText", "optionUrl", "clientInfo", "thanks", "signature"],
            recipient: &recipient,
            email: &email,
            phrase: &phrase,
            base: "",
            leading: Vec::new(),
            middle: vec![("redirect", Json::String(url))],
            branded_base: false,
        },
    )?;
    if deliverable {
        mail.enqueue(context).await;
    }

    context.events.audit_resource = Some(format!("user/{}", recipient.id()));
    let mut token = Token::from(&token);
    // Only an API key may learn which account the email belongs to; the mailed link carries
    // the account's own ID.
    if context.key.is_none() {
        token.user_id = user_id;
    }
    Ok(respond(context, &token, &secret, &phrase))
}

/// The `redirectValidator` resource as a param validator: its description is the reason the
/// last URL was refused.
struct Redirect {
    hosts: Vec<String>,
    schemes: Vec<String>,
    force_https: bool,
    error: Mutex<String>,
}

impl Redirect {
    fn of(context: &Context) -> Self {
        Self {
            hosts: context.allowed_hostnames(),
            schemes: context.allowed_schemes(),
            force_https: context.state.config.force_https,
            error: Mutex::new("Invalid URI.".to_owned()),
        }
    }
}

impl Validator for Redirect {
    fn description(&self) -> String {
        self.error.lock().map(|e| e.clone()).unwrap_or_default()
    }

    fn is_valid(&self, value: &Json) -> bool {
        let Json::String(url) = value else { return false };
        match appwrite_core::network::validate_redirect(url, &self.hosts, &self.schemes, self.force_https) {
            Ok(()) => true,
            Err(error) => {
                if let Ok(mut last) = self.error.lock() {
                    *last = error;
                }
                false
            }
        }
    }
}

/// The console's magic URL page: `consoleUrl`, with the request's port when the console URL is
/// derived (not set explicitly) and the port is not the scheme's default.
fn default_url(context: &Context) -> String {
    let config = &context.state.config;
    let protocol =
        if std::env::var("_APP_OPTIONS_FORCE_HTTPS").as_deref() == Ok("disabled") { "http" } else { "https" };
    let port = context.request.port();
    let mut base = config.platform.get("consoleUrl").and_then(Json::as_str).unwrap_or("").to_owned();
    let default = if protocol == "https" { "443" } else { "80" };
    if !config.console_url_explicit && !port.is_empty() && port != default {
        base.push(':');
        base.push_str(&port);
    }
    format!("{base}/auth/magic-url")
}
