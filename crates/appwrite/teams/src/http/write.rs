//! SDK validators specific to the PHP write contracts. PHP validates the live request.
use serde_json::{Value, json};

use appwrite_core::platform::params::Parameter;
use appwrite_core::validators::{LIMIT_ARRAY_PARAMS_SIZE, LIMIT_ROLE_LENGTH};

pub(super) enum Field {
    CustomId,
    Name,
    OwnerRoles,
    MembershipRoles,
    Assoc,
    OptionalEmail,
    OptionalUid,
    OptionalPhone,
    OptionalRedirect,
    OptionalCustomId,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::CustomId => json!({"validator": "CustomId", "default": ""}),
            Self::Name => json!({"validator": "Text", "max": 128, "default": null}),
            Self::OwnerRoles => json!({
                "validator": "Roles", "max": LIMIT_ARRAY_PARAMS_SIZE, "length": LIMIT_ROLE_LENGTH,
                "default": ["owner"], "optional": true,
            }),
            Self::MembershipRoles => json!({
                "validator": "Roles", "max": LIMIT_ARRAY_PARAMS_SIZE, "length": LIMIT_ROLE_LENGTH,
                "default": [], "injections": ["project"], "example": r#"["editor"]"#,
            }),
            Self::Assoc => json!({"validator": "Assoc", "default": ""}),
            Self::OptionalEmail => json!({"validator": "Email", "default": "", "optional": true}),
            Self::OptionalUid => json!({"validator": "UID", "default": "", "optional": true}),
            Self::OptionalPhone => json!({"validator": "Phone", "default": "", "optional": true}),
            Self::OptionalRedirect => json!({
                "validator": "Redirect", "default": "", "optional": true, "injections": ["redirectValidator"],
            }),
            Self::OptionalCustomId => json!({"validator": "CustomId", "default": "", "optional": true}),
        }
    }
}
