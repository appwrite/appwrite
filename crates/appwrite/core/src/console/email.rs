//! Built-in email templates, independent of project mail overrides.
use crate::Result;
use crate::platform::params::{Input, Parameter};
use crate::platform::{Context, State};
use crate::template::Template;
use serde::Serialize;
use serde_json::{Value, json};
use utopia_validators::object::WhiteList;

#[derive(Clone, Copy)]
pub struct MissingTemplate;

impl crate::unported::Reason for MissingTemplate {
    fn name(self) -> &'static str {
        "console-email-template-unavailable"
    }

    fn message(self) -> &'static str {
        "The built-in email template or its translations are unavailable."
    }
}

pub struct TemplateId;

impl TemplateId {
    const VALUES: &[&str] = &[
        "verification",
        "magicSession",
        "recovery",
        "invitation",
        "mfaChallenge",
        "sessionAlert",
        "otpSession",
        "otpVerification",
        "otpRecovery",
    ];
}

impl Parameter for TemplateId {
    fn metadata(&self) -> Value {
        json!({
            "validator":"WhiteList", "strict":true, "default":"", "enum":{"name":"ProjectEmailTemplateId"},
            "values": Self::VALUES
        })
    }
}

impl Input for TemplateId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &WhiteList::strict(Self::VALUES))
    }
}

pub struct TemplateLocale;

impl Parameter for TemplateLocale {
    fn metadata(&self) -> Value {
        json!({
            "validator":"LocaleCodes", "injections":["localeCodes"], "default":"", "optional":true,
            "enum":{"name":"ProjectEmailTemplateLocale"}
        })
    }
}

impl Input for TemplateLocale {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let Some(codes) = context.state.locale_codes.as_deref() else {
            return Err(crate::unported::refuse(context, MissingTemplate));
        };
        let names = codes.iter().map(|code| code.code.as_str()).collect::<Vec<_>>();
        let locale = context.optional_str(name, "", &WhiteList::new(&names))?.unwrap_or_default();
        Ok(if locale.is_empty() { context.state.config.locale.clone() } else { locale })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailTemplate {
    template_id: String,
    locale: String,
    message: String,
    sender_name: &'static str,
    sender_email: &'static str,
    reply_to_email: &'static str,
    reply_to_name: &'static str,
    subject: String,
}

pub(crate) async fn render(state: &State, template_id: String, locale: String) -> Option<EmailTemplate> {
    if !state.translations.has(crate::locale::FALLBACK) {
        return None;
    }
    let (file, placeholders): (&str, &[&str]) = match template_id.as_str() {
        "magicSession" => {
            ("email-magic-url.tpl", &["optionButton", "buttonText", "optionUrl", "clientInfo", "securityPhrase"])
        }
        "mfaChallenge" => ("email-mfa-challenge.tpl", &["description", "clientInfo"]),
        "otpSession" | "otpVerification" | "otpRecovery" => {
            ("email-otp.tpl", &["description", "clientInfo", "securityPhrase"])
        }
        "sessionAlert" => {
            ("email-session-alert.tpl", &["body", "listDevice", "listIpAddress", "listCountry", "footer"])
        }
        _ => ("email-inner-base.tpl", &["buttonText", "body", "footer"]),
    };
    let path = state.config.asset(&format!("app/config/locale/templates/{file}"));
    let content = utopia_async::fs::read_to_string(path).await.ok()?;
    let mut template = Template::from_string(content).ok()?;
    let text = |key: &str| state.translations.text(&locale, &format!("emails.{template_id}.{key}"), None);
    for key in placeholders.iter().copied().chain(["hello", "thanks", "signature"]) {
        let escape = !matches!(key, "clientInfo" | "body" | "footer" | "description");
        let value = if template_id == "magicSession" && key == "securityPhrase" { String::new() } else { text(key) };
        template = template.param(&format!("{{{{{key}}}}}"), &value, escape);
    }
    let subject = text("subject");
    Some(EmailTemplate {
        template_id,
        locale,
        message: template.render_content(),
        sender_name: "",
        sender_email: "",
        reply_to_email: "",
        reply_to_name: "",
        subject,
    })
}
