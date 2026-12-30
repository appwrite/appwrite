//! PHP validates these fields at request time.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub(super) enum Field {
    PasskeyId,
    Credential,
    Redirect,
    QrTokenStatus,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::PasskeyId => json!({"validator": "CustomId", "default": "unique()", "optional": true}),
            Self::Credential => json!({"validator": "Assoc", "default": []}),
            Self::Redirect => json!({"validator": "Redirect", "default": "", "injections": ["redirectValidator"]}),
            Self::QrTokenStatus => json!({
                "validator": "WhiteList", "default": "", "values": ["approved", "rejected"],
                "enum": {"name": "QRTokenStatus"},
            }),
        }
    }
}
