//! PHP validates provider writes. These fields describe its SDK validators.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub(super) enum Field {
    ProviderId,
    Domain,
    NullableBool,
    AutoTls,
    DisplayName,
    Email,
    Fcm,
    Sandbox,
    Qos,
    Expiry,
    Phone { allow_empty: bool },
    Port,
    NullablePort,
    Password,
    Encryption,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::ProviderId => json!({"validator": "CustomId", "default": "", "injections": ["dbForProject"]}),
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
            Self::Qos => {
                json!({"validator": "Range", "min": 0, "max": 1, "default": null, "optional": true, "nullable": true})
            }
            // APP_PUSH_LEDGER_RETENTION in app/init/constants.php.
            Self::Expiry => json!({
                "validator": "Range", "min": 0, "max": 60 * 60 * 24 * 7,
                "default": null, "optional": true, "nullable": true,
            }),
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
