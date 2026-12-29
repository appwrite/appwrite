//! Runtime inputs of the ported Project routes. Their metadata stays in [`Field`].
use super::fields::Field;
use crate::unported::Unported;
use appwrite_core::console::email::{TemplateId, TemplateLocale};
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{Context, ProjectPolicy};
use appwrite_core::switches::Switch;
use appwrite_core::unported::refuse;
use appwrite_core::validators::Phone;
use appwrite_core::{Error, Result};
use php_std::value as php;
use serde_json::{Value, json};
use utopia_database::datetime::Timestamp;
use utopia_database::validator::datetime::Datetime;
use utopia_emails::EmailValidator;
use utopia_validators::object::{ArrayList, Boolean, Hostname, Nullable, Range, Text, Validator, WhiteList};

pub(super) struct Policy;

impl Policy {
    pub fn ids(extra: &[ProjectPolicy]) -> Vec<&'static str> {
        let mut ids = Self::IDS.to_vec();
        for policy in extra {
            if !ids.contains(&policy.id) {
                ids.push(policy.id);
            }
        }
        ids
    }

    const IDS: &[&str] = &[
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
        "integrity",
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
        let ids = Self::ids(context.state.hooks.policies());
        context.required_str(name, &WhiteList::strict(&ids))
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

/// An update's text of at most and at least these lengths. Null keeps the stored value.
pub(super) struct UpdatedText(pub usize, pub usize);

impl Parameter for UpdatedText {
    fn metadata(&self) -> Value {
        let mut metadata = json!({"validator":"Text", "default":null, "optional":true, "nullable":true, "max":self.0});
        if self.1 == 0 {
            metadata["min"] = json!(0);
        }
        metadata
    }
}

impl Input for UpdatedText {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        nullable(context, name, Text::with_min(self.0, self.1))
    }
}

/// An update's address. Null keeps the stored value, an empty string clears it.
pub(super) struct UpdatedEmail;

impl Parameter for UpdatedEmail {
    fn metadata(&self) -> Value {
        Field::NullableEmail.metadata()
    }
}

impl Input for UpdatedEmail {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        nullable(context, name, EmailValidator::new(true))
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
pub(super) struct Size(pub i64, pub i64);

impl Parameter for Size {
    fn metadata(&self) -> Value {
        json!({"validator":"Range", "default":null, "min":self.0, "max":self.1})
    }
}

impl Input for Size {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let range = Range::new(self.0, self.1);
        let value = context.required(name, &range)?;
        Range::value(&value).ok_or_else(|| Error::invalid_param(name, &range.description()))
    }
}

/// An update's [`Size`]. Null keeps the stored value.
pub(super) struct UpdatedSize(pub i64, pub i64);

impl Parameter for UpdatedSize {
    fn metadata(&self) -> Value {
        json!({
            "validator":"Range", "default":null, "optional":true, "nullable":true, "min":self.0, "max":self.1
        })
    }
}

impl Input for UpdatedSize {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Range::new(self.0, self.1)))?;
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

pub(super) struct PlatformName;

impl Parameter for PlatformName {
    fn metadata(&self) -> Value {
        Field::PlatformName.metadata()
    }
}

impl Input for PlatformName {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.required_str(name, &Text::new(128).non_blank())
    }
}

/// The identifier of an app, such as its bundle ID.
pub(super) struct Identifier;

impl Parameter for Identifier {
    fn metadata(&self) -> Value {
        Field::Identifier.metadata()
    }
}

impl Input for Identifier {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.required_str(name, &Text::new(256).non_blank())
    }
}

/// Empty when left out, which the old address of the web routes allows.
pub(super) struct WebHostname;

impl Parameter for WebHostname {
    fn metadata(&self) -> Value {
        Field::Hostname.metadata()
    }
}

impl Input for WebHostname {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(context.optional_str(name, "", &Hostname::default())?.unwrap_or_default())
    }
}

/// A text only the old address of the web routes needs.
pub(super) struct LegacyText;

impl Parameter for LegacyText {
    fn metadata(&self) -> Value {
        Field::LegacyPlatformKey.metadata()
    }
}

impl Input for LegacyText {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(context.optional_str(name, "", &Text::new(256).non_blank())?.unwrap_or_default())
    }
}

/// SHA-256 fingerprint of an app signing certificate, as Play Console and `keytool` print it.
struct Fingerprint;

impl Validator for Fingerprint {
    fn description(&self) -> String {
        "Value must be a SHA-256 certificate fingerprint of 32 colon-separated hex bytes, such as \"14:6D:E9:...:2B:6A\"."
            .to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        let Some(fingerprint) = value.as_str() else { return false };
        let is_byte = |byte: &str| byte.len() == 2 && byte.bytes().all(|digit| digit.is_ascii_hexdigit());
        fingerprint.split(':').count() == 32 && fingerprint.split(':').all(is_byte)
    }
}

pub(super) struct Fingerprints;

impl Parameter for Fingerprints {
    fn metadata(&self) -> Value {
        Field::Fingerprints.metadata()
    }
}

impl Input for Fingerprints {
    type Output = Option<Vec<String>>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, json!([]), &ArrayList::new(Fingerprint, 100))?;
        Ok(normalized(&value))
    }
}

/// Null keeps the stored list.
pub(super) struct UpdatedFingerprints;

impl Parameter for UpdatedFingerprints {
    fn metadata(&self) -> Value {
        Field::UpdatedFingerprints.metadata()
    }
}

impl Input for UpdatedFingerprints {
    type Output = Option<Vec<String>>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(ArrayList::new(Fingerprint, 100)))?;
        Ok(normalized(&value))
    }
}

/// Uppercase and without repeats, `None` for null.
fn normalized(value: &Value) -> Option<Vec<String>> {
    if value.is_null() {
        return None;
    }
    let mut fingerprints = Vec::new();
    for fingerprint in php::array_values(value).filter_map(Value::as_str).map(str::to_ascii_uppercase) {
        if !fingerprints.contains(&fingerprint) {
            fingerprints.push(fingerprint);
        }
    }

    Some(fingerprints)
}

pub(super) struct Labels;

impl Parameter for Labels {
    fn metadata(&self) -> Value {
        Field::Labels.metadata()
    }
}

impl Input for Labels {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let alphanumeric = Text::NUMBERS.into_iter().chain(Text::ALPHABET_UPPER).chain(Text::ALPHABET_LOWER);
        let validator = ArrayList::new(Text::new(36).with_allow_list(alphanumeric), 1000);
        let value = context.required(name, &validator)?;

        let mut labels = Vec::new();
        for label in php::array_values(&value).filter_map(php::to_string) {
            let label = label.to_string();
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        Ok(labels)
    }
}

pub(super) struct Enabled;

impl Parameter for Enabled {
    fn metadata(&self) -> Value {
        Field::Enabled.metadata()
    }
}

impl Input for Enabled {
    type Output = bool;

    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(php::truthy(&context.required(name, &Boolean::default())?))
    }
}

pub(super) struct Protocol;

impl Parameter for Protocol {
    fn metadata(&self) -> Value {
        Field::Protocol.metadata()
    }
}

impl Input for Protocol {
    type Output = Switch;

    fn read(&self, context: &mut Context, name: &str) -> Result<Switch> {
        let state = context.state.clone();
        one_of(context, name, &state.switches.protocols)
    }
}

pub(super) struct Service;

impl Parameter for Service {
    fn metadata(&self) -> Value {
        Field::Service.metadata()
    }
}

impl Input for Service {
    type Output = Switch;

    fn read(&self, context: &mut Context, name: &str) -> Result<Switch> {
        let state = context.state.clone();
        one_of(context, name, &state.switches.services)
    }
}

pub(super) struct AuthMethod;

impl Parameter for AuthMethod {
    fn metadata(&self) -> Value {
        Field::MethodId.metadata()
    }
}

impl Input for AuthMethod {
    type Output = Switch;

    fn read(&self, context: &mut Context, name: &str) -> Result<Switch> {
        let state = context.state.clone();
        one_of(context, name, &state.switches.auth_methods)
    }
}

fn one_of(context: &mut Context, name: &str, switches: &[Switch]) -> Result<Switch> {
    let ids: Vec<&str> = switches.iter().map(|switch| switch.id.as_str()).collect();
    let validator = WhiteList::strict(&ids);
    let id = context.required_str(name, &validator)?;

    let switch = switches.iter().find(|switch| switch.id == id).cloned();
    switch.ok_or_else(|| Error::invalid_param(name, &validator.description()))
}

pub(super) struct Disabled;

impl Parameter for Disabled {
    fn metadata(&self) -> Value {
        Field::Disabled.metadata()
    }
}

impl Input for Disabled {
    type Output = bool;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(php::truthy(&context.required(name, &Boolean::default())?))
    }
}

/// A switch that keeps its stored value when left out.
pub(super) struct OptionalFlag;

impl Parameter for OptionalFlag {
    fn metadata(&self) -> Value {
        Field::OptionalFlag.metadata()
    }
}

impl Input for OptionalFlag {
    type Output = Option<bool>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(context.optional(name, Value::Null, &Boolean::default())?.as_bool())
    }
}

/// A required whole number, where null switches the limit off.
pub(super) struct NullableSize(pub i64, pub i64);

impl Parameter for NullableSize {
    fn metadata(&self) -> Value {
        json!({"validator":"Range", "default":null, "nullable":true, "min":self.0, "max":self.1})
    }
}

impl Input for NullableSize {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.required(name, &Nullable(Range::new(self.0, self.1)))?;
        Ok(Range::value(&value))
    }
}

/// A whole number that keeps its stored value when left out.
pub(super) struct OptionalSize(pub i64, pub i64);

impl Parameter for OptionalSize {
    fn metadata(&self) -> Value {
        json!({"validator":"Range", "default":null, "optional":true, "min":self.0, "max":self.1})
    }
}

impl Input for OptionalSize {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Range::new(self.0, self.1))?;
        Ok(Range::value(&value))
    }
}

/// The device level Play Integrity must report. Null keeps the stored one.
pub(super) struct DeviceIntegrity;

impl Parameter for DeviceIntegrity {
    fn metadata(&self) -> Value {
        Field::DeviceIntegrity.metadata()
    }
}

impl Input for DeviceIntegrity {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        nullable(context, name, WhiteList::strict(&["none", "basic", "device", "strong"]))
    }
}

/// Null keeps the stored list, an empty one clears it.
pub(super) struct DenyList;

impl Parameter for DenyList {
    fn metadata(&self) -> Value {
        Field::DenyList.metadata()
    }
}

impl Input for DenyList {
    type Output = Option<Vec<String>>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let list = ArrayList::new(Text::new(256), 100);
        let value = context.optional(name, Value::Null, &Nullable(list))?;
        Ok((!value.is_null()).then(|| php::array_values(&value).filter_map(php::to_string).collect()))
    }
}

/// The text is checked in the action. Empty unsets it.
pub(super) struct RelyingParty;

impl Parameter for RelyingParty {
    fn metadata(&self) -> Value {
        Field::RelyingParty.metadata()
    }
}

impl Input for RelyingParty {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.required_str(name, &Text::with_min(253, 0))
    }
}

pub(super) struct KeyName;

impl Parameter for KeyName {
    fn metadata(&self) -> Value {
        Field::Name.metadata()
    }
}

impl Input for KeyName {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.required_str(name, &Text::new(128))
    }
}

pub(super) struct Description;

impl Parameter for Description {
    fn metadata(&self) -> Value {
        Field::Description.metadata()
    }
}

impl Input for Description {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(context.optional_str(name, "", &Text::with_min(1024, 0))?.unwrap_or_default())
    }
}

pub(super) struct Scopes;

impl Parameter for Scopes {
    fn metadata(&self) -> Value {
        Field::Scopes.metadata()
    }
}

impl Input for Scopes {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let state = context.state.clone();
        let Some(scopes) = &state.project_scopes else {
            return Err(refuse(context, Unported::Scopes));
        };
        let ids: Vec<&str> = scopes.iter().map(|scope| scope.id()).collect();
        let value = context.required(name, &ArrayList::new(WhiteList::strict(&ids), 200))?;

        Ok(php::array_values(&value).filter_map(php::to_string).collect())
    }
}

/// Null is no expiry.
pub(super) struct Expiry;

impl Parameter for Expiry {
    fn metadata(&self) -> Value {
        Field::Expiry.metadata()
    }
}

impl Input for Expiry {
    type Output = Option<Timestamp>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let Some(text) = nullable(context, name, Date)? else {
            return Ok(None);
        };
        // A date the database cannot hold must not become a key without an expiry.
        Timestamp::parse(&text).map(Some).ok_or_else(|| Error::invalid_param(name, &Date.description()))
    }
}

struct Date;

impl Validator for Date {
    fn description(&self) -> String {
        Datetime::default().description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        Datetime::default().is_valid(&utopia_database::Value::from_json(value))
    }
}

pub(super) struct VariableKey;

impl Parameter for VariableKey {
    fn metadata(&self) -> Value {
        Field::VariableKey.metadata()
    }
}

impl Input for VariableKey {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.required_str(name, &VariableName)
    }
}

pub(super) struct UpdatedVariableKey;

impl Parameter for UpdatedVariableKey {
    fn metadata(&self) -> Value {
        Field::UpdatedVariableKey.metadata()
    }
}

impl Input for UpdatedVariableKey {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        nullable(context, name, VariableName)
    }
}

struct VariableName;

impl Validator for VariableName {
    fn description(&self) -> String {
        "Value must contain only letters, digits and underscores and must not start with a digit, and be at most 255 chars."
            .to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        let Some(name) = value.as_str() else { return false };
        (1..=255).contains(&name.len())
            && !name.starts_with(|first: char| first.is_ascii_digit())
            && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    }
}

pub(super) struct VariableValue;

impl Parameter for VariableValue {
    fn metadata(&self) -> Value {
        Field::VariableValue.metadata()
    }
}

impl Input for VariableValue {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.required_str(name, &Text::with_min(8192, 0))
    }
}

pub(super) struct Secret;

impl Parameter for Secret {
    fn metadata(&self) -> Value {
        Field::Secret.metadata()
    }
}

impl Input for Secret {
    type Output = bool;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(php::truthy(&context.optional(name, Value::Bool(true), &Boolean::default())?))
    }
}

/// Null keeps the stored value.
pub(super) struct UpdatedFlag;

impl Parameter for UpdatedFlag {
    fn metadata(&self) -> Value {
        Field::NullableFlag.metadata()
    }
}

impl Input for UpdatedFlag {
    type Output = Option<bool>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Boolean::default()))?;
        Ok((!value.is_null()).then(|| php::truthy(&value)))
    }
}

pub(super) struct NewPhone;

impl Parameter for NewPhone {
    fn metadata(&self) -> Value {
        Field::Phone.metadata()
    }
}

impl Input for NewPhone {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.required_str(name, &Phone::default())
    }
}

pub(super) struct Otp;

impl Parameter for Otp {
    fn metadata(&self) -> Value {
        Field::Otp.metadata()
    }
}

impl Input for Otp {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        context.required_str(name, &Text::with_min(6, 6).with_allow_list(Text::NUMBERS))
    }
}

/// A phone number in the address, where its `+` may have been lost.
pub(super) struct MockPhone;

impl Parameter for MockPhone {
    fn metadata(&self) -> Value {
        Field::NormalizedPhone.metadata()
    }
}

impl Input for MockPhone {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(normalized_phone(&context.required_str(name, &DamagedPhone)?))
    }
}

struct DamagedPhone;

impl Validator for DamagedPhone {
    fn description(&self) -> String {
        Phone::default().description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(|number| Phone::default().is_valid(&json!(normalized_phone(number))))
    }
}

fn normalized_phone(number: &str) -> String {
    let number = utopia_validators::object::Phone::normalize(number.as_bytes());
    String::from_utf8_lossy(&number).into_owned()
}

/// Seconds before an ephemeral key expires.
pub(super) struct KeyDuration;

impl Parameter for KeyDuration {
    fn metadata(&self) -> Value {
        Field::Duration.metadata()
    }
}

impl Input for KeyDuration {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Size(1, 3600).read(context, name)
    }
}
