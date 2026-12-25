//! What a provider is made of. An update keeps what is stored for a field left out, null or empty.

use serde_json::{Value, json};
use utopia_validators::object::json::Fcm;
use utopia_validators::object::{Boolean, Nullable, Range, Text, Validator, WhiteList};

use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::{Error, Result, validators};

/// `true`, `false`, or null for neither.
pub(super) struct Choice;
impl Parameter for Choice {
    fn metadata(&self) -> Value {
        json!({"validator": "Boolean", "default": null, "optional": true, "nullable": true, "loose": false})
    }
}
impl Input for Choice {
    type Output = Option<bool>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(context.optional(name, Value::Null, &Nullable(Boolean::STRICT))?.as_bool())
    }
}

pub(super) struct Switch(pub bool);
impl Parameter for Switch {
    fn metadata(&self) -> Value {
        json!({"validator": "Boolean", "default": self.0, "optional": true, "loose": false})
    }
}
impl Input for Switch {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(context.optional(name, Value::Bool(self.0), &Boolean::STRICT)?.as_bool().unwrap_or(self.0))
    }
}

pub(super) struct Domain;
impl Parameter for Domain {
    fn metadata(&self) -> Value {
        json!({"validator": "Text", "max": 0, "default": "", "optional": true, "example": "example.com"})
    }
}
impl Input for Domain {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::new(0))?.unwrap_or_default())
    }
}

/// The name beside an address, which may be sent empty.
pub(super) struct DisplayName;
impl Parameter for DisplayName {
    fn metadata(&self) -> Value {
        json!({"validator": "Text", "max": 128, "min": 0, "default": "", "optional": true})
    }
}
impl Input for DisplayName {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(128, 0))?.unwrap_or_default())
    }
}

/// A number with its country code. An update may send it empty.
pub(super) struct Phone(pub bool);
impl Parameter for Phone {
    fn metadata(&self) -> Value {
        json!({"validator": "Phone", "default": "", "optional": true, "allowEmpty": self.0})
    }
}
impl Input for Phone {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let validator = validators::Phone { allow_empty: self.0 };
        Ok(context.optional_str(name, "", &validator)?.unwrap_or_default())
    }
}

pub(super) struct Port;
impl Parameter for Port {
    fn metadata(&self) -> Value {
        json!({"validator": "Range", "min": 1, "max": 65535, "default": 587, "optional": true, "example": "587"})
    }
}
impl Input for Port {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let value = context.optional(name, json!(587), &Range::new(1, 65535))?;
        Ok(Range::value(&value).unwrap_or(587))
    }
}

pub(super) struct NewPort;
impl Parameter for NewPort {
    fn metadata(&self) -> Value {
        json!({"validator": "Range", "min": 1, "max": 65535, "default": null, "optional": true, "nullable": true})
    }
}
impl Input for NewPort {
    type Output = Option<i64>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(Range::value(&context.optional(name, Value::Null, &Nullable(Range::new(1, 65535)))?))
    }
}

pub(super) struct Password;
impl Parameter for Password {
    fn metadata(&self) -> Value {
        json!({"validator": "PasswordFormat", "max": 0, "default": "", "optional": true})
    }
}
impl Input for Password {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::new(0))?.unwrap_or_default())
    }
}

pub(super) struct Encryption;
impl Parameter for Encryption {
    fn metadata(&self) -> Value {
        json!({
            "validator": "WhiteList", "strict": false, "values": ["none", "ssl", "tls"], "default": "",
            "optional": true, "enum": {"name": "SmtpEncryption"},
        })
    }
}
impl Input for Encryption {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &WhiteList::new(&["none", "ssl", "tls"]))?.unwrap_or_default())
    }
}

/// A Google service account: a JSON object or its text.
pub(super) struct ServiceAccount;
impl Parameter for ServiceAccount {
    fn metadata(&self) -> Value {
        json!({"validator": "FCM", "default": null, "optional": true, "nullable": true})
    }
}
impl Input for ServiceAccount {
    type Output = Option<utopia_database::Value>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let validator = Nullable(Fcm);
        let value = match context.optional(name, Value::Null, &validator)? {
            Value::Null => return Ok(None),
            Value::String(text) => php_std::json::decode_value(text.as_bytes(), 512, php_std::json::Flags::NONE)
                .map_err(|_| Error::invalid_param(name, &validator.description()))?,
            value => value,
        };
        Ok(Some(utopia_database::Value::from_json(&value)))
    }
}
