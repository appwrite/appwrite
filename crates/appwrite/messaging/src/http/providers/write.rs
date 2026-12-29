//! What creating and updating a provider have in common, whichever service it sends through.
//!
//! Credentials are stored encrypted by the collection's filters. None may reach a log or an error.

use utopia_database::value::Array;
use utopia_database::{Document, Kind as DatabaseError, Value};
use utopia_http::Response;

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::unique_id;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

use crate::model::Provider;

const EMAIL: &str = "email";
const PUSH: &str = "push";
const SMS: &str = "sms";

/// A service messages are sent through, and what it needs before it can be enabled.
pub(super) struct Kind {
    provider: &'static str,
    channel: &'static str,
    credentials: &'static [&'static str],
    options: &'static [&'static str],
    /// An update enables it with an empty sender address too. A new one needs an address.
    empty_sender: bool,
    /// Optional credentials can be absent even when all required keys were supplied.
    optional_credentials: bool,
}

impl Kind {
    pub const APNS: Self = Self::new("apns", PUSH, &["authKey", "authKeyId", "teamId", "bundleId"], &[]);
    pub const APPWRITE: Self = Self::new("appwrite", PUSH, &[], &[]);
    pub const BIRD_EMAIL: Self = Self::new("bird", EMAIL, &["apiKey"], &["fromEmail"]);
    pub const BIRD_SMS: Self = Self::new("bird", SMS, &["apiKey"], &["from"]);
    pub const FCM: Self = Self::new("fcm", PUSH, &["serviceAccountJSON"], &[]);
    pub const MAILGUN: Self =
        Self::new("mailgun", EMAIL, &["isEuRegion", "apiKey", "domain"], &["fromEmail"]).with_empty_sender();
    pub const MAILTRAP: Self = Self::new("mailtrap", EMAIL, &["isEuRegion", "apiKey"], &["fromEmail"]);
    pub const MSG91: Self = Self::new("msg91", SMS, &["templateId", "senderId", "authKey"], &[]);
    pub const RESEND: Self = Self::new("resend", EMAIL, &["apiKey"], &["fromEmail"]).with_empty_sender();
    pub const SENDGRID: Self = Self::new("sendgrid", EMAIL, &["apiKey"], &["fromEmail"]).with_empty_sender();
    pub const SES: Self = Self::new("ses", EMAIL, &["accessKey", "secretKey", "region"], &["fromEmail"]);
    pub const SMTP: Self = Self { optional_credentials: true, ..Self::new("smtp", EMAIL, &["host"], &["fromEmail"]) };
    pub const TELESIGN: Self = Self::new("telesign", SMS, &["customerId", "apiKey"], &["from"]);
    pub const TELNYX: Self = Self::new("telnyx", SMS, &["apiKey"], &["from"]);
    pub const TEXTMAGIC: Self = Self::new("textmagic", SMS, &["username", "apiKey"], &["from"]);
    pub const TWILIO: Self = Self::new("twilio", SMS, &["accountSid", "authToken"], &["from"]);
    pub const VONAGE: Self = Self::new("vonage", SMS, &["apiKey", "apiSecret"], &["from"]);

    const fn new(
        provider: &'static str,
        channel: &'static str,
        credentials: &'static [&'static str],
        options: &'static [&'static str],
    ) -> Self {
        Self { provider, channel, credentials, options, empty_sender: false, optional_credentials: false }
    }

    const fn with_empty_sender(self) -> Self {
        Self { empty_sender: true, ..self }
    }

    fn complete(&self, credentials: &Array, options: &Array, set: fn(Option<&Value>) -> bool) -> bool {
        self.credentials.iter().all(|key| filled(credentials.get_str(key)))
            && self.options.iter().all(|key| set(options.get_str(key)))
    }
}

/// `false` is an answer: Mailgun's and Mailtrap's region.
fn filled(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Str(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

/// A text that was sent. Empty is not, and neither is PHP's other empty text, `0`.
pub(super) fn text(value: String) -> Option<Value> {
    (!value.is_empty() && value != "0").then(|| Value::from(value.as_str()))
}

fn put(values: &mut Array, sent: impl IntoIterator<Item = (&'static str, Option<Value>)>) {
    for (key, value) in sent {
        if let Some(value) = value {
            values.set(key.into(), value);
        }
    }
}

/// Who an email provider's mails are from, and who answers go to.
pub(super) struct Sender {
    pub from_name: String,
    pub from_email: String,
    pub reply_to_name: String,
    pub reply_to_email: String,
}

impl Sender {
    /// A new provider's: each one is stored, also when it is empty.
    pub fn all(self) -> [(&'static str, Option<Value>); 4] {
        self.named(|value| Some(Value::from(value.as_str())))
    }

    pub fn sent(self) -> [(&'static str, Option<Value>); 4] {
        self.named(text)
    }

    fn named(self, value: impl Fn(String) -> Option<Value>) -> [(&'static str, Option<Value>); 4] {
        [
            ("fromName", value(self.from_name)),
            ("fromEmail", value(self.from_email)),
            ("replyToName", value(self.reply_to_name)),
            ("replyToEmail", value(self.reply_to_email)),
        ]
    }
}

pub(super) struct NewProvider {
    kind: Kind,
    id: String,
    name: String,
    credentials: Array,
    options: Option<Array>,
}

impl NewProvider {
    pub fn new(kind: Kind, id: String, name: String) -> Self {
        // Resolve unique() once, outside transaction retries.
        let id = if id == "unique()" { unique_id() } else { id };
        Self { kind, id, name, credentials: Array::new(), options: None }
    }

    pub fn credentials(mut self, sent: impl IntoIterator<Item = (&'static str, Option<Value>)>) -> Self {
        put(&mut self.credentials, sent);
        self
    }

    pub fn options(mut self, sent: impl IntoIterator<Item = (&'static str, Option<Value>)>) -> Self {
        put(self.options.get_or_insert_with(Array::new), sent);
        self
    }

    /// Stores the provider, disabled if it lacks something.
    pub async fn create(self, context: &mut ActionContext<'_>, enabled: bool) -> Result<Response> {
        let Self { kind, id, name, credentials, options } = self;
        let complete = kind.complete(&credentials, options.as_ref().unwrap_or(&Array::new()), filled);
        let mut row = Document::default();
        row.put("$id", Value::from(id.as_str()));
        row.put("name", Value::from(name.as_str()));
        row.put("provider", Value::from(kind.provider));
        row.put("type", Value::from(kind.channel));
        row.put("enabled", Value::Bool(enabled && complete));
        row.put("credentials", Value::Array(credentials));
        if let Some(options) = options {
            row.put("options", Value::Array(options));
        }

        let db = context.db()?;
        context.commit();
        let provider = match db.create_document("providers", row).await {
            Err(error) if error.is_a(DatabaseError::Duplicate) => {
                return Err(Error::new(ErrorType::ProviderAlreadyExists));
            }
            result => result?,
        };
        context.event_param("providerId", provider.id());

        Ok(context.created(&Provider::from(&provider)))
    }
}

/// A stored provider and what an update changes. Only the columns it changes are written.
pub(super) struct Revision {
    kind: Kind,
    id: String,
    credentials: Array,
    /// The stored credentials did not decrypt.
    unreadable: bool,
    options: Array,
    updates: Document,
}

impl Revision {
    pub async fn load(context: &mut ActionContext<'_>, kind: Kind, id: &str, name: String) -> Result<Self> {
        let provider = context.db()?.get_document("providers", id, Vec::new(), false).await?;
        if provider.is_empty() {
            return Err(Error::new(ErrorType::ProviderNotFound));
        }
        // Bird has an email and an SMS provider under the same name.
        if provider.string_or_empty("provider") != kind.provider || provider.string_or_empty("type") != kind.channel {
            return Err(Error::new(ErrorType::ProviderIncorrectType));
        }

        let stored = |key: &str| match provider.get(key) {
            Some(Value::Array(values)) => values.clone(),
            _ => Array::new(),
        };
        let mut updates = Document::default();
        if let Some(name) = text(name) {
            updates.put("name", name);
        }
        Ok(Self {
            kind,
            id: provider.id().to_owned(),
            credentials: stored("credentials"),
            unreadable: !matches!(provider.get("credentials"), None | Some(Value::Null | Value::Array(_))),
            options: stored("options"),
            updates,
        })
    }

    pub fn credential(&self, key: &str) -> Option<&Value> {
        self.credentials.get_str(key)
    }

    /// Renames a stored credential, unless it is null.
    pub fn rename_credential(&mut self, from: &'static str, to: &'static str) {
        if self.credential(from).is_none_or(|value| matches!(value, Value::Null)) {
            return;
        }
        let value = self.credentials.remove(&from.into());
        self.set_credentials([(to, value)]);
    }

    pub fn set_credentials(&mut self, sent: impl IntoIterator<Item = (&'static str, Option<Value>)>) {
        let mut sent = sent.into_iter().filter(|(_, value)| value.is_some()).peekable();
        if sent.peek().is_some() {
            put(&mut self.credentials, sent);
            // An unreadable row starts with an empty map. Only a complete replacement is safe.
            if self.unreadable
                && !self.kind.optional_credentials
                && self.kind.credentials.iter().all(|key| filled(self.credentials.get_str(key)))
            {
                self.unreadable = false;
            }
            self.updates.put("credentials", Value::Array(self.credentials.clone()));
        }
    }

    /// Drops the other stored credentials when `value` is sent.
    pub fn replace_credentials(&mut self, key: &'static str, value: Option<Value>) {
        if value.is_some() {
            self.credentials = Array::new();
            self.unreadable = false;
            self.set_credentials([(key, value)]);
        }
    }

    pub fn set_options(&mut self, sent: impl IntoIterator<Item = (&'static str, Option<Value>)>) {
        let mut sent = sent.into_iter().filter(|(_, value)| value.is_some()).peekable();
        if sent.peek().is_some() {
            put(&mut self.options, sent);
            self.updates.put("options", Value::Array(self.options.clone()));
        }
    }

    fn complete(&self) -> bool {
        let Self { kind, credentials, options, .. } = self;
        if kind.empty_sender {
            return kind.complete(credentials, options, |value| value.is_some());
        }
        kind.complete(credentials, options, filled)
    }

    pub async fn save(mut self, context: &mut ActionContext<'_>, enabled: Option<bool>) -> Result<Response> {
        // Storing only what was sent would drop the rest.
        if self.unreadable && !self.kind.credentials.is_empty() {
            return Err(Error::internal("The provider's stored credentials can't be decrypted."));
        }
        if enabled == Some(true) && !self.complete() {
            return Err(Error::new(ErrorType::ProviderMissingCredentials));
        }
        if let Some(enabled) = enabled {
            self.updates.put("enabled", Value::Bool(enabled));
        }

        let db = context.db()?;
        context.commit();
        let provider = db.update_document("providers", &self.id, self.updates).await?;
        // The provider was deleted meanwhile.
        if provider.is_empty() {
            return Err(Error::new(ErrorType::ProviderNotFound));
        }
        context.event_param("providerId", provider.id());

        Ok(context.ok(&Provider::from(&provider)))
    }
}
