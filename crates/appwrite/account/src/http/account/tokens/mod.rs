//! The tokens a sign-in is completed with: what their routes share, the
//! account a new address registers and the mail a token is sent in.

pub mod email;
pub mod magic_url;
pub mod oauth2;
pub mod passkey;
pub mod phone;
pub mod qr;

use serde_json::{Map, Value as Json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::Validator;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::Token;
use appwrite_core::database::users::{Metadata, identity_email_taken};
use appwrite_core::mail::{self, Mail};
use appwrite_core::platform::ActionContext;
use appwrite_core::response::TokenModel;
use appwrite_core::validators::RoleId;
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{self, new_user, store_target, store_user};

/// Which route registers an account for a new address: they differ in what the new account
/// holds and in how an address another account's identity has is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Recipient {
    /// `tokens/email`: a generic bad request, and an email target.
    Otp,
    /// `tokens/magic-url`: `user_email_already_exists`, and no target.
    MagicUrl,
}

/// Refuses a `userId` no new account can have. The routes ignore it for an account that exists.
fn check_new_id(user_id: &str) -> Result<()> {
    if RoleId.is_valid(&user_id.into()) {
        return Ok(());
    }
    Err(Error::invalid_param("userId", &RoleId.description()))
}

/// The account `email` belongs to (`findOne('users', [equal('email', [$email])])`), else a new
/// one with `user_id`, once the project's user limit, the identities and the email policies
/// allow it.
pub(crate) async fn register(
    context: &mut ActionContext<'_>,
    user_id: &str,
    email: &str,
    kind: Recipient,
) -> Result<Document> {
    if let Some(found) = base::user_by(context, "email", email).await? {
        return Ok(found);
    }
    check_new_id(user_id)?;
    context.check_user_limit(false).await?;
    let db = context.db()?;
    if identity_email_taken(&db, email, None).await? {
        return Err(match kind {
            // A generic bad request, so existing accounts are not exposed.
            Recipient::Otp => Error::new(ErrorType::GeneralBadRequest),
            Recipient::MagicUrl => Error::new(ErrorType::UserEmailAlreadyExists),
        });
    }
    let Some(meta) = Metadata::parse(email) else {
        return Err(Error::new(ErrorType::GeneralInvalidEmail));
    };
    context.check_email_policy(email, &meta).await?;

    let proof = proofs::proof();
    let now = Value::from(Timestamp::now());
    let mut user = new_user(user_id);
    user.put("email", Value::from(email));
    user.put("emailVerification", Value::Bool(false));
    user.put("status", Value::Bool(true));
    user.put("password", Value::Null);
    user.put("hash", Value::from(proof.name()));
    user.put("hashOptions", proofs::hash_options(proof.as_ref()));
    user.put("passwordUpdate", Value::Null);
    user.put("registration", now.clone());
    user.put("reset", Value::Bool(false));
    if kind == Recipient::MagicUrl {
        user.put("mfa", Value::Bool(false));
    }
    user.put("prefs", Value::Object(Default::default()));
    user.put("sessions", Value::Null);
    user.put("tokens", Value::Null);
    user.put("memberships", Value::Null);
    if kind == Recipient::MagicUrl {
        user.put("authenticators", Value::Null);
    }
    user.put("search", Value::from(format!("{user_id} {email}").as_str()));
    user.put("accessedAt", now);
    meta.apply(&mut user);
    let created = store_user(context, user).await?;
    if kind == Recipient::Otp {
        store_target(context, &created, "email", email).await?;
        db.purge_cached_document("users", created.id()).await?;
    }
    Ok(created)
}

/// The parts of a token mail that differ between the OTP and the magic URL mails.
pub(crate) struct TokenMail<'a> {
    /// The locale's key: `otpSession` or `magicSession`.
    pub kind: &'static str,
    pub template: &'static str,
    /// The body template file.
    pub file: &'static str,
    /// The params the body template takes from the locale, before `securityPhrase`.
    pub params: &'static [&'static str],
    /// The `user` variable: the recipient's name.
    pub user: Json,
    pub email: &'a str,
    /// The recipient's name the mail carries (`''` for the sign-in mails).
    pub name: &'a str,
    pub phrase: &'a str,
    /// The base template the project names (already validated).
    pub base: &'a str,
    /// The variables before `direction`.
    pub leading: Vec<(&'static str, Json)>,
    /// The variables between `project` and `agentDevice`.
    pub middle: Vec<(&'static str, Json)>,
    /// Whether the mail names its base template and carries the platform's branding
    /// (the OTP mail does, the magic URL mail does not).
    pub branded_base: bool,
    /// Whether the console's mail names the platform's sender whatever the base template (the
    /// verification and recovery mails).
    pub console_sender: bool,
}

/// The token mail (`Tokens/Email/Create.php:281-408`): the body template with the locale's
/// texts, or the project's custom template when it has custom SMTP, with the device the
/// request came from.
pub(crate) fn token_mail(context: &ActionContext<'_>, input: TokenMail<'_>) -> Result<Mail> {
    let kind = input.kind;
    let text = |key: &str| context.text(&format!("emails.{kind}.{key}"), None);
    let subject = text("subject");
    let preview = text("preview");
    let custom = context.custom_template(&format!("email.{kind}"));
    let user_agent = context.user_agent("UNKNOWN");
    let detected = appwrite_core::detector::detect(&user_agent);
    let mut template = context.template_file(input.file)?;
    for key in input.params {
        let value = match *key {
            "clientInfo" if !detected.is_identified() => text("clientInfoUnknown"),
            key => text(key),
        };
        template = template.param(&format!("{{{{{key}}}}}"), &value, true);
    }
    let phrase_text = if input.phrase.is_empty() { String::new() } else { text("securityPhrase") };
    let mut body = template.param("{{securityPhrase}}", &phrase_text, true).render();
    let (smtp, replaced) = context.token_smtp(&custom, &subject);
    let subject = match replaced {
        Some((custom_body, custom_subject)) => {
            body = custom_body;
            custom_subject
        }
        None => subject,
    };

    let mut variables = Map::new();
    for (key, value) in input.leading {
        variables.insert(key.to_owned(), value);
    }
    variables.insert("direction".into(), Json::String(context.text("settings.direction", None)));
    variables.insert("user".into(), input.user);
    variables.insert("project".into(), context.project_name());
    for (key, value) in input.middle {
        variables.insert(key.to_owned(), value);
    }
    variables.insert("agentDevice".into(), Json::String(detected.device_brand.clone().unwrap_or_default()));
    variables.insert("agentClient".into(), Json::String(detected.client_name.clone()));
    variables.insert("agentOs".into(), Json::String(detected.os_name.clone()));
    variables.insert("phrase".into(), Json::String(input.phrase.to_owned()));
    variables.insert("team".into(), Json::String(String::new()));
    let platform = &context.mail_platform();
    let branded = input.branded_base && input.base == mail::BRANDED;
    if branded {
        mail::branded_variables(platform, &mut variables);
    }
    let custom_mail_options = match input.branded_base {
        _ if input.console_sender => match context.project().is_console() {
            true => mail::platform_sender(platform),
            false => Map::new(),
        },
        true if branded => mail::platform_sender(platform),
        false if context.project().is_console() => mail::platform_sender(platform),
        _ => Map::new(),
    };
    Ok(Mail {
        recipient: input.email.to_owned(),
        name: input.name.to_owned(),
        subject,
        template: input.template,
        body_template: if input.branded_base {
            context.config_template_path(&format!("{}.tpl", input.base))
        } else {
            String::new()
        },
        body,
        preview,
        smtp,
        variables,
        custom_mail_options,
        headers: Map::new(),
    })
}

/// The token a token route answers with (`201`): its secret only for an API key with
/// `users.write` (the model hides it from everyone else but privileged users), with the
/// security phrase when one was asked for.
pub(crate) fn respond(context: &ActionContext<'_>, token: &Token, secret: &str, phrase: &str) -> Response {
    let secret = if base::hides_token_secret(context) { "" } else { secret };
    context.created(&TokenModel { token, secret: Some(secret), phrase, reveal: false, render: context.render() })
}
