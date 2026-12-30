//! The messages an action queues for the PHP workers to deliver: a mail
//! (`Appwrite\Event\Message\Mail`, for the mails worker) and an SMS
//! (`Appwrite\Event\Message\Messaging` of type `internal`), with the
//! project's SMTP settings, custom templates and the platform's branding they
//! carry.

use std::borrow::Cow;
use std::path::PathBuf;

use php_std::value as php;
use serde_json::{Map, Value, json};

use crate::Result;
use crate::database::Project;
use crate::platform::Context;
use crate::template::Template;

/// `APP_BRANDED_EMAIL_BASE_TEMPLATE`.
pub const BRANDED: &str = "email-base-styled";

/// `MAIL_TEMPLATE_OTP`.
pub const TEMPLATE_OTP: &str = "otp";
/// `MAIL_TEMPLATE_MAGIC_URL`.
pub const TEMPLATE_MAGIC_URL: &str = "magic-url";
/// `MAIL_TEMPLATE_SESSION_ALERT`.
pub const TEMPLATE_SESSION_ALERT: &str = "session-alert";

/// A mail for the mails worker, in `Mail::toArray()`'s fields. Arrays PHP leaves empty
/// (`smtp`, `customMailOptions`, `headers`) are queued as `[]`.
#[derive(Debug, Clone, Default)]
pub struct Mail {
    pub recipient: String,
    /// The recipient's name (`''` when the action names none).
    pub name: String,
    pub subject: String,
    pub template: &'static str,
    /// The base template's path, as PHP names it for the worker to read.
    pub body_template: String,
    pub body: String,
    pub preview: String,
    pub smtp: Map<String, Value>,
    pub variables: Map<String, Value>,
    pub custom_mail_options: Map<String, Value>,
    pub headers: Map<String, Value>,
}

impl Mail {
    /// `(new Mail(...))->toArray()` for `project`, with the platform the request carries.
    pub fn message(&self, project: &Project, platform: &Value) -> Value {
        json!({
            "project": project.message_payload(),
            "recipient": self.recipient,
            "name": self.name,
            "subject": self.subject,
            "template": self.template,
            "bodyTemplate": self.body_template,
            "body": self.body,
            "preview": self.preview,
            "smtp": array(&self.smtp),
            "variables": array(&self.variables),
            "attachment": [],
            "customMailOptions": array(&self.custom_mail_options),
            "events": [],
            "platform": platform,
            "headers": array(&self.headers),
        })
    }

    /// `$publisherForMails->enqueue(new Mail(...))`, now.
    pub async fn enqueue(&self, context: &Context) {
        let message = self.message(&context.project, &platform(context));
        context.enqueue(&context.state.config.queue_mails, &message).await;
    }

    /// Queues the mail, now. A mail that can't be queued fails the request.
    pub async fn enqueue_required(&self, context: &Context) -> Result<()> {
        let message = self.message(&context.project, &platform(context));
        context.state.publisher.publish_required(&context.state.config.queue_mails, &message).await?;
        Ok(())
    }
}

/// The fields of a queued mail that carry credentials: the SMTP password, one-time codes and
/// sign-in links.
const SEALED: [&str; 3] = ["smtp", "variables", "headers"];

/// `Publisher\Mail::seal()`: encrypts the fields of a queued mail that carry credentials into its
/// `sealed`. The mails worker puts them back. A broker does this last, once nothing reads them.
pub fn seal(message: &mut Value) -> std::result::Result<(), String> {
    let Some(message) = message.as_object_mut() else { return Ok(()) };
    let mut fields = Map::new();
    for name in SEALED {
        if let Some(field) = message.get_mut(name)
            && !php::empty(field)
        {
            fields.insert(name.to_owned(), std::mem::replace(field, Value::Array(Vec::new())));
        }
    }
    if !fields.is_empty() {
        let plain = serde_json::to_vec(&fields).map_err(|error| error.to_string())?;
        message.insert("sealed".to_owned(), crate::crypto::encrypt_env(&plain)?.into());
    }
    Ok(())
}

/// A mail as [`seal`] was given it, `None` when its `sealed` does not decrypt.
pub fn unseal(mut message: Value) -> Option<Value> {
    if let Some(sealed) = message.as_object_mut().and_then(|message| message.remove("sealed")) {
        let fields: Map<String, Value> = serde_json::from_slice(&crate::crypto::decrypt_env(sealed.as_str()?)?).ok()?;
        message.as_object_mut()?.extend(fields);
    }
    Some(message)
}

/// An SMS the messaging worker sends through the project's provider
/// (`new Messaging(type: MESSAGE_SEND_TYPE_INTERNAL, ...)->toArray()`): `content` to
/// `recipient`, the message document named `id`.
pub fn sms(project: &Project, id: &str, content: &str, recipient: &str) -> Value {
    json!({
        "type": "internal",
        "project": project.message_payload(),
        "messageId": null,
        "message": {"$id": id, "data": {"content": content}},
        "recipients": [recipient],
        "providerType": "sms",
    })
}

/// A PHP array as `json_encode` writes it: `[]` when empty.
fn array(map: &Map<String, Value>) -> Value {
    if map.is_empty() { Value::Array(Vec::new()) } else { Value::Object(map.clone()) }
}

/// `$project->getAttribute('smtpBaseTemplate', 'email-base')` when the `FileName`
/// validator accepts it (`ctype_alnum` once `.`, `-` and `_` are removed), else `None`.
pub fn base_template(project: &Project) -> Option<String> {
    let name = project.smtp_base_template.clone().unwrap_or_else(|| "email-base".to_owned());
    let rest: String = name.chars().filter(|c| !matches!(c, '.' | '-' | '_')).collect();
    let valid = !php::empty(&Value::String(name.clone()))
        && !rest.is_empty()
        && rest.bytes().all(|b| b.is_ascii_alphanumeric());
    valid.then_some(name)
}

/// Where PHP's actions name a template: `APP_CE_CONFIG_DIR . '/locale/templates/' . $name`.
pub fn config_template_path(context: &Context, name: &str) -> String {
    format!("{}/app/init/../config/locale/templates/{name}", context.state.config.php_root())
}

/// A template file of `app/config/locale/templates` as this process reads it.
pub fn template_file(context: &Context, name: &str) -> Result<Template> {
    let path: PathBuf = context.state.config.asset(&format!("app/config/locale/templates/{name}"));
    Template::from_file(&path)
}

/// `$project->getAttribute('templates', [])["email.<kind>-<locale>"] ?? ...["email.<kind>-<fallback>"] ?? []`.
pub fn custom_template(context: &Context, kind: &str, locale: &str) -> Map<String, Value> {
    let templates = &context.project.templates;
    let find = |locale: &str| templates.get(format!("{kind}-{locale}")).filter(|t| !t.is_null());
    match find(locale).or_else(|| find(crate::locale::FALLBACK)) {
        Some(Value::Object(template)) => template.clone(),
        _ => Map::new(),
    }
}

/// `$array[$key] ?? ''`: the value unless it is missing or `null`.
fn or_empty(map: &Map<String, Value>, key: &str) -> Value {
    map.get(key).filter(|v| !v.is_null()).cloned().unwrap_or_else(|| Value::String(String::new()))
}

/// Whether `$array[$key]` is set and not `empty()`.
fn filled(map: &Map<String, Value>, key: &str) -> Option<Value> {
    map.get(key).filter(|v| !php::empty(v)).cloned()
}

/// The project's custom SMTP server (`smtp`), when it is enabled.
pub fn smtp(project: &Project) -> Option<Map<String, Value>> {
    match &project.smtp {
        Value::Object(smtp) if smtp.get("enabled").is_some_and(php::truthy) => Some(smtp.clone()),
        _ => None,
    }
}

/// The SMTP settings of the OTP and magic URL mails (`Tokens/Email/Create.php:339-382`): the
/// project's server, its sender and reply-to overridden by a custom template's, each only when
/// set and not empty. `[]` without a custom server. A custom template also replaces the body
/// and subject: returned as `(body, subject)` (`message ?? ''`, `subject ?? $subject`).
pub fn token_smtp(
    context: &Context,
    custom: &Map<String, Value>,
    subject: &str,
) -> (Map<String, Value>, Option<(String, String)>) {
    let Some(smtp) = smtp(&context.project) else { return (Map::new(), None) };
    let config = &context.state.config;
    let mut sender_email = Value::String(config.system_email_address.clone());
    let mut sender_name = Value::String(config.system_email_name.clone());
    let mut reply_to_email = Value::String(String::new());
    let mut reply_to_name = Value::String(String::new());
    // `$a['replyToEmail'] ?? $a['replyTo'] ?? ''`, kept when not empty.
    let reply_to = |map: &Map<String, Value>| {
        map.get("replyToEmail")
            .filter(|v| !v.is_null())
            .or_else(|| map.get("replyTo").filter(|v| !v.is_null()))
            .cloned()
    };
    for source in [Some(&smtp), (!custom.is_empty()).then_some(custom)].into_iter().flatten() {
        if let Some(value) = filled(source, "senderEmail") {
            sender_email = value;
        }
        if let Some(value) = filled(source, "senderName") {
            sender_name = value;
        }
        if let Some(value) = reply_to(source).filter(|v| !php::empty(v)) {
            reply_to_email = value;
        }
        if let Some(value) = filled(source, "replyToName") {
            reply_to_name = value;
        }
    }
    let replaced = (!custom.is_empty()).then(|| {
        let body = custom.get("message").filter(|v| !v.is_null()).map(text).unwrap_or_default();
        let subject = custom.get("subject").filter(|v| !v.is_null()).map(text).unwrap_or_else(|| subject.to_owned());
        (body, subject)
    });
    let mut settings = Map::new();
    for key in ["host", "port", "username", "password", "secure"] {
        settings.insert(key.to_owned(), or_empty(&smtp, key));
    }
    settings.insert("replyToEmail".to_owned(), reply_to_email);
    settings.insert("replyToName".to_owned(), reply_to_name);
    settings.insert("senderEmail".to_owned(), sender_email);
    settings.insert("senderName".to_owned(), sender_name);
    (settings, replaced)
}

/// The SMTP settings of the session alert (`Bus/Listeners/Mails.php:121-133`): each field the
/// first of its sources PHP's `?:` finds truthy, else the last.
pub fn alert_smtp(context: &Context, custom: &Map<String, Value>) -> Map<String, Value> {
    let Some(smtp) = smtp(&context.project) else { return Map::new() };
    let config = &context.state.config;
    let elvis = |values: Vec<Value>| {
        let last = values.last().cloned().unwrap_or(Value::Null);
        values.into_iter().find(php::truthy).unwrap_or(last)
    };
    let mut settings = Map::new();
    for key in ["host", "port", "username", "password", "secure"] {
        settings.insert(key.to_owned(), or_empty(&smtp, key));
    }
    settings.insert(
        "replyToEmail".to_owned(),
        elvis(vec![
            or_empty(custom, "replyToEmail"),
            or_empty(custom, "replyTo"),
            or_empty(&smtp, "replyToEmail"),
            or_empty(&smtp, "replyTo"),
        ]),
    );
    settings
        .insert("replyToName".to_owned(), elvis(vec![or_empty(custom, "replyToName"), or_empty(&smtp, "replyToName")]));
    settings.insert(
        "senderEmail".to_owned(),
        elvis(vec![
            or_empty(custom, "senderEmail"),
            or_empty(&smtp, "senderEmail"),
            Value::String(config.system_email_address.clone()),
        ]),
    );
    settings.insert(
        "senderName".to_owned(),
        elvis(vec![
            or_empty(custom, "senderName"),
            or_empty(&smtp, "senderName"),
            Value::String(config.system_email_name.clone()),
        ]),
    );
    settings
}

/// The platform the request's mail is sent for: the edition's ([`crate::platform::Hooks::mail_platform`]),
/// else CE's.
pub fn platform(context: &Context) -> Cow<'_, Value> {
    match context.state.hooks.mail_platform(context) {
        Some(platform) => Cow::Owned(platform),
        None => Cow::Borrowed(&context.state.config.platform),
    }
}

/// The platform's branding the styled base template reads (`accentColor` to `platform`).
pub fn branded_variables(platform: &Value, variables: &mut Map<String, Value>) {
    for (key, source) in [
        ("accentColor", "accentColor"),
        ("logoUrl", "logoUrl"),
        ("twitter", "twitterUrl"),
        ("discord", "discordUrl"),
        ("github", "githubUrl"),
        ("terms", "termsUrl"),
        ("privacy", "privacyUrl"),
        ("platform", "platformName"),
    ] {
        variables.insert(key.to_owned(), platform.get(source).cloned().unwrap_or(Value::Null));
    }
}

/// `['senderName' => $platform['emailSenderName']]`.
pub fn platform_sender(platform: &Value) -> Map<String, Value> {
    let mut options = Map::new();
    options.insert("senderName".to_owned(), platform.get("emailSenderName").cloned().unwrap_or(Value::Null));
    options
}

/// The project's name in a message: the platform's on the console.
pub fn project_name(context: &Context) -> Value {
    if context.project.is_console() {
        platform(context).get("platformName").cloned().unwrap_or(Value::Null)
    } else {
        Value::String(context.project.name.clone())
    }
}

/// A PHP string cast of a JSON value.
fn text(value: &Value) -> String {
    php::to_string(value).unwrap_or_default()
}

/// The link mail of `kind` (`verification` or `recovery`): the locale's texts in the inner base
/// template, or the project's custom template when it has custom SMTP, in the project's base
/// template, with the link `redirect` the account follows.
pub struct LinkMail<'a> {
    pub kind: &'static str,
    pub template: &'static str,
    pub base: &'a str,
    pub email: &'a str,
    pub name: &'a str,
    /// The `user` variable.
    pub user: Value,
    pub redirect: &'a str,
    /// Whether the variables open with the locale's `heading` (the verification mail does).
    pub heading: bool,
}

/// [`LinkMail`] as the mail queued (`Verifications/Email/Create.php:93-221`).
pub fn link_mail(context: &crate::platform::ActionContext<'_>, input: LinkMail<'_>) -> Result<Mail> {
    let kind = input.kind;
    let text = |key: &str| context.text(&format!("emails.{kind}.{key}"), None);
    let subject = text("subject");
    let preview = text("preview");
    let custom = context.custom_template(&format!("email.{kind}"));
    let mut template = context.template_file("email-inner-base.tpl")?.param("{{body}}", &text("body"), false);
    for key in ["hello", "footer", "thanks", "buttonText", "signature"] {
        template = template.param(&format!("{{{{{key}}}}}"), &text(key), true);
    }
    let mut body = template.render();
    let (smtp, replaced) = context.token_smtp(&custom, &subject);
    let subject = match replaced {
        Some((custom_body, custom_subject)) => {
            body = custom_body;
            custom_subject
        }
        None => subject,
    };

    let mut variables = Map::new();
    if input.heading {
        variables.insert("heading".into(), Value::String(text("heading")));
    }
    variables.insert("direction".into(), Value::String(context.text("settings.direction", None)));
    variables.insert("user".into(), input.user);
    variables.insert("redirect".into(), Value::String(input.redirect.to_owned()));
    variables.insert("project".into(), context.project_name());
    variables.insert("team".into(), Value::String(String::new()));
    let platform = &context.mail_platform();
    if input.base == BRANDED {
        branded_variables(platform, &mut variables);
    }
    Ok(Mail {
        recipient: input.email.to_owned(),
        name: input.name.to_owned(),
        subject,
        template: input.template,
        body_template: context.config_template_path(&format!("{}.tpl", input.base)),
        body,
        preview,
        smtp,
        variables,
        custom_mail_options: if context.project().is_console() { platform_sender(platform) } else { Map::new() },
        headers: Map::new(),
    })
}
