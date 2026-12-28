//! A project's own email templates, stored under `email.<template>-<locale>`.
use appwrite_core::response::Render;
use serde::Serialize;
use serde_json::{Map, Value};

#[derive(Serialize)]
pub(crate) struct EmailTemplateList {
    pub total: i64,
    pub templates: Vec<EmailTemplate>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EmailTemplate {
    #[serde(skip_serializing_if = "Option::is_none")]
    template_id: Option<String>,
    locale: String,
    message: String,
    sender_name: String,
    sender_email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to_name: Option<String>,
    subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    r#type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<String>,
}

impl EmailTemplate {
    pub fn new(template_id: &str, locale: &str, stored: &Map<String, Value>) -> Self {
        let text = |key: &str| stored.get(key).and_then(Value::as_str).map(str::to_owned);

        Self {
            template_id: Some(template_id.to_owned()),
            locale: locale.to_owned(),
            message: text("message").unwrap_or_default(),
            sender_name: text("senderName").unwrap_or_default(),
            sender_email: text("senderEmail").unwrap_or_default(),
            // `replyTo` is the name older versions stored.
            reply_to_email: text("replyToEmail").or_else(|| text("replyTo")).or_else(|| Some(String::new())),
            reply_to_name: Some(text("replyToName").unwrap_or_default()),
            subject: text("subject").unwrap_or_default(),
            r#type: None,
            reply_to: None,
        }
    }

    /// Clients before 1.9.2 know `type` and `replyTo`. PHP renames them in a single template only.
    pub fn rendered(mut self, render: Render) -> Self {
        if render.before(1, 9, 2) {
            self.r#type = self.template_id.take();
            self.reply_to = self.reply_to_email.take();
            self.reply_to_name = None;
        }
        self
    }
}

pub(crate) fn key(template_id: &str, locale: &str) -> String {
    format!("email.{template_id}-{locale}")
}

/// The stored templates, as their ID, locale and fields.
pub(crate) fn stored(templates: &Value) -> impl Iterator<Item = (&str, &str, &Map<String, Value>)> {
    templates.as_object().into_iter().flatten().filter_map(|(key, template)| {
        let (template_id, locale) = key.strip_prefix("email.")?.split_once('-')?;
        Some((template_id, locale, template.as_object()?))
    })
}
