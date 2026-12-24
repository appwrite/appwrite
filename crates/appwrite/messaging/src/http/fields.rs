//! Fields topics and providers share, and those of the writes PHP validates.

use serde_json::{Value, json};
use utopia_validators::object::{Nullable, Range};

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};

pub(super) const MAX_QOS: i64 = 1;
/// `APP_PUSH_LEDGER_RETENTION` in `app/init/constants.php`.
pub(super) const PUSH_LEDGER_RETENTION: i64 = 60 * 60 * 24 * 7;

/// A number up to a maximum, or null for the default. The outer `None` is one that was not sent.
pub(super) struct Setting(pub i64);
impl Parameter for Setting {
    fn metadata(&self) -> Value {
        json!({"validator": "Range", "min": 0, "max": self.0, "default": null, "optional": true, "nullable": true})
    }
}
impl Input for Setting {
    type Output = Option<Option<i64>>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Range::new(0, self.0)))?;
        Ok(context.param(name).is_some().then(|| Range::value(&value)))
    }
}

pub(super) fn integer(value: Option<i64>) -> utopia_database::Value {
    value.map(utopia_database::Value::Int).unwrap_or(utopia_database::Value::Null)
}

pub(super) enum Field {
    ProjectCustomId,
    Domain,
    NullableBool,
    AutoTls,
    DisplayName,
    Email,
    Fcm,
    Sandbox,
    Phone { allow_empty: bool },
    Port,
    NullablePort,
    Password,
    Encryption,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::ProjectCustomId => json!({"validator": "CustomId", "default": "", "injections": ["dbForProject"]}),
            Self::Domain => {
                json!({"validator": "Text", "max": 0, "default": "", "optional": true, "example": "example.com"})
            }
            Self::AutoTls => json!({"validator": "Boolean", "default": true, "optional": true, "loose": false}),
            Self::NullableBool => {
                json!({"validator": "Boolean", "default": null, "optional": true, "nullable": true, "loose": false})
            }
            Self::DisplayName => json!({"validator": "Text", "max": 128, "min": 0, "default": "", "optional": true}),
            Self::Phone { allow_empty } => json!({
                "validator": "Phone", "default": "", "optional": true, "allowEmpty": allow_empty,
            }),
            Self::Fcm => json!({"validator": "FCM", "default": null, "optional": true, "nullable": true}),
            Self::Sandbox => json!({"validator": "Boolean", "default": false, "optional": true, "loose": false}),
            Self::Email => json!({"validator": "Email", "default": "", "optional": true}),
            Self::Port => {
                json!({"validator": "Range", "min": 1, "max": 65535, "default": 587, "optional": true, "example": "587"})
            }
            Self::NullablePort => {
                json!({"validator": "Range", "min": 1, "max": 65535, "default": null, "optional": true, "nullable": true})
            }
            Self::Password => json!({"validator": "PasswordFormat", "max": 0, "default": "", "optional": true}),
            Self::Encryption => json!({
                "validator": "WhiteList", "strict": false, "values": ["none", "ssl", "tls"], "default": "", "optional": true,
                "enum": {"name": "SmtpEncryption"},
            }),
        }
    }
}
