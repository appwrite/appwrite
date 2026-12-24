//! Runtime inputs of the ported Project routes. Their metadata stays in [`Field`].
use super::fields::Field;
use appwrite_core::console::email::{TemplateId, TemplateLocale};
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::{Error, Result};
use serde_json::{Value, json};
use utopia_emails::EmailValidator;
use utopia_validators::object::{Nullable, Range, Text, Validator, WhiteList};

pub(super) struct Policy;

impl Policy {
    pub const IDS: &[&str] = &[
        "password-dictionary",
        "password-history",
        "password-strength",
        "password-personal-data",
        "password-pwned",
        "password-rotation",
        "session-alert",
        "session-duration",
        "session-invalidation",
        "session-limit",
        "user-limit",
        "membership-privacy",
        "mfa-factors",
        "deny-aliased-email",
        "deny-disposable-email",
        "deny-free-email",
        "deny-corporate-email",
        "deny-realtime-guests",
        "passkey",
        "account-devices",
    ];
}

impl Parameter for Policy {
    fn metadata(&self) -> Value {
        json!({
            "validator":"WhiteList", "default":"", "values":Self::IDS, "strict":true,
            "enum":{"name":"ProjectPolicyId"}
        })
    }
}

impl Input for Policy {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &WhiteList::strict(Self::IDS))
    }
}

pub(super) struct Template;

impl Parameter for Template {
    fn metadata(&self) -> Value {
        Field::Template.metadata()
    }
}

impl Input for Template {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        TemplateId.read(context, name)
    }
}

pub(super) struct Locale;

impl Parameter for Locale {
    fn metadata(&self) -> Value {
        Field::Locale.metadata()
    }
}

impl Input for Locale {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        TemplateLocale.read(context, name)
    }
}

/// An update's text. Null keeps the stored value.
pub(super) enum UpdatedText {
    Subject,
    Message,
    EmailName,
    Email,
    ProfileName,
}

impl Parameter for UpdatedText {
    fn metadata(&self) -> Value {
        match self {
            Self::Subject => Field::Subject.metadata(),
            Self::Message => Field::Message.metadata(),
            Self::EmailName => Field::EmailName.metadata(),
            Self::Email => Field::NullableEmail.metadata(),
            Self::ProfileName => Field::UpdatedName.metadata(),
        }
    }
}

impl Input for UpdatedText {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        match self {
            Self::Subject => nullable(context, name, Text::new(255)),
            Self::Message => nullable(context, name, Text::new(10_485_760)),
            Self::EmailName => nullable(context, name, Text::with_min(255, 0)),
            Self::Email => nullable(context, name, EmailValidator::new(true)),
            Self::ProfileName => nullable(context, name, Text::new(128)),
        }
    }
}

fn nullable(context: &Context, name: &str, validator: impl Validator) -> Result<Option<String>> {
    let value = context.optional(name, Value::Null, &Nullable(validator))?;
    if value.is_null() {
        return Ok(None);
    }
    let text = php_std::value::to_string(&value);
    text.map(Some).ok_or_else(|| Error::invalid_param(name, "Value must be a valid string"))
}

/// A whole number between two bounds.
pub(super) enum Size {
    VideoBitRate,
    AudioBitRate,
    Dimension,
}

impl Size {
    const fn range(&self) -> Range {
        match self {
            Self::VideoBitRate => Range::new(32_000, 20_000_000),
            Self::AudioBitRate => Range::new(32_000, 512_000),
            Self::Dimension => Range::new(16, 4320),
        }
    }
}

impl Parameter for Size {
    fn metadata(&self) -> Value {
        match self {
            Self::VideoBitRate => Field::VideoBitRate.metadata(),
            Self::AudioBitRate => Field::AudioBitRate.metadata(),
            Self::Dimension => Field::Dimension.metadata(),
        }
    }
}

impl Input for Size {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let value = context.required(name, &self.range())?;
        Range::value(&value).ok_or_else(|| Error::invalid_param(name, &self.range().description()))
    }
}

/// An update's [`Size`]. Null keeps the stored value.
pub(super) struct UpdatedSize(pub Size);

impl Parameter for UpdatedSize {
    fn metadata(&self) -> Value {
        match self.0 {
            Size::VideoBitRate => Field::UpdatedVideoBitRate.metadata(),
            Size::AudioBitRate => Field::UpdatedAudioBitRate.metadata(),
            Size::Dimension => Field::UpdatedDimension.metadata(),
        }
    }
}

impl Input for UpdatedSize {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(self.0.range()))?;
        Ok(Range::value(&value))
    }
}

pub(super) struct Codec;

impl Parameter for Codec {
    fn metadata(&self) -> Value {
        Field::Codec.metadata()
    }
}

impl Input for Codec {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let codec = context.optional_str(name, "h264", &WhiteList::strict(&["h264", "hevc", "vp9"]))?;
        Ok(codec.unwrap_or_default())
    }
}
