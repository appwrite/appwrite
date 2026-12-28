//! PHP validates these fields at request time.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub(super) enum Field {
    IdTokenProvider,
    AccessTokenExpiry,
    PasskeyId,
    Credential,
    Redirect,
    QrTokenStatus,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::IdTokenProvider => json!({
                "validator": "WhiteList", "default": "",
                "values": ["apple", "google", "mock", "mock-unverified"],
                "enum": {"name": "IdTokenProvider", "exclude": ["mock", "mock-unverified"]},
            }),
            Self::AccessTokenExpiry => json!({
                "validator": "Range", "min": 0, "max": 31_536_000, "default": 0, "optional": true,
            }),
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
