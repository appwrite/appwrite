//! What the emailed-link routes share: the `redirectValidator` resource as a param validator,
//! and the verification and recovery mail (`Verifications/Email/Create.php`,
//! `Recovery/Create.php`).

use std::sync::Mutex;

use serde_json::{Map, Value as Json};
use utopia_validators::object::Validator;

use appwrite_core::mail::{self, Mail};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::{Error, ErrorType, Result};

/// The `redirectValidator` resource as a param validator: its description is the reason the
/// last URL was refused.
pub(crate) struct Redirect {
    hosts: Vec<String>,
    schemes: Vec<String>,
    force_https: bool,
    error: Mutex<String>,
}

impl Redirect {
    pub(crate) fn of(context: &Context) -> Self {
        Self::new(context.allowed_hostnames(), context.allowed_schemes(), context.state.config.force_https)
    }

    pub(crate) fn new(hosts: Vec<String>, schemes: Vec<String>, force_https: bool) -> Self {
        Self { hosts, schemes, force_https, error: Mutex::new("Invalid URI.".to_owned()) }
    }

    /// `setAllowedHostnames([...getAllowedHostnames(), $host])`.
    pub(crate) fn allow(&mut self, host: &str) {
        self.hosts.push(host.to_owned());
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

/// The project's base template for a mail (`smtpBaseTemplate`), or `GENERAL_BAD_REQUEST` when
/// the `FileName` validator refuses it.
pub(crate) fn base_template(context: &ActionContext<'_>) -> Result<String> {
    mail::base_template(context.project())
        .ok_or_else(|| Error::with_message(ErrorType::GeneralBadRequest, "Invalid template path"))
}

/// The link mail of `kind` (`verification` or `recovery`): the locale's texts in the inner base
/// template, or the project's custom template when it has custom SMTP, in the project's base
/// template, with the link `redirect` the account follows.
pub(crate) struct LinkMail<'a> {
    pub kind: &'static str,
    pub template: &'static str,
    pub base: &'a str,
    pub email: &'a str,
    pub name: &'a str,
    /// The `user` variable.
    pub user: Json,
    pub redirect: &'a str,
    /// Whether the variables open with the locale's `heading` (the verification mail does).
    pub heading: bool,
}

/// [`LinkMail`] as the mail queued (`Verifications/Email/Create.php:93-221`).
pub(crate) fn link_mail(context: &ActionContext<'_>, input: LinkMail<'_>) -> Result<Mail> {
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
        variables.insert("heading".into(), Json::String(text("heading")));
    }
    variables.insert("direction".into(), Json::String(context.text("settings.direction", None)));
    variables.insert("user".into(), input.user);
    variables.insert("redirect".into(), Json::String(input.redirect.to_owned()));
    variables.insert("project".into(), context.project_name());
    variables.insert("team".into(), Json::String(String::new()));
    let platform = &context.config().platform;
    if input.base == mail::BRANDED {
        mail::branded_variables(platform, &mut variables);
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
        custom_mail_options: if context.project().is_console() { mail::platform_sender(platform) } else { Map::new() },
        headers: Map::new(),
    })
}
