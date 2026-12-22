//! PHP validates message writes. Creation supplies defaults and updates accept null.
use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

pub(super) enum Field {
    Recipients,
    Attachments,
    Emails,
    Flag,
    ReplyTo,
    Image,
    Badge,
    Priority,
    Text(usize, usize),
    ScheduledAt,
    Data,
}

pub(super) struct Create(pub Field);
pub(super) struct Update(pub Field);

impl Parameter for Create {
    fn metadata(&self) -> Value {
        self.0.declaration(false)
    }
}

impl Parameter for Update {
    fn metadata(&self) -> Value {
        self.0.declaration(true)
    }
}

impl Field {
    fn declaration(&self, update: bool) -> Value {
        let mut field = match self {
            Self::Recipients => json!({
                "validator": "UID", "arrayMax": 0, "default": [], "injections": ["dbForProject"],
            }),
            Self::Attachments => json!({"validator": "CompoundUID", "arrayMax": 0, "default": [], "nullable": true}),
            Self::Emails => json!({"validator": "Email", "arrayMax": 0, "default": []}),
            Self::Flag => json!({"validator": "Boolean", "loose": false, "default": false}),
            Self::ReplyTo => json!({"validator": "Email", "allowEmpty": true, "default": ""}),
            Self::Image => json!({"validator": "CompoundUID", "default": ""}),
            Self::Badge => json!({"validator": "Integer", "default": -1, "example": "1"}),
            Self::Priority => json!({
                "validator": "WhiteList", "strict": false, "values": ["normal", "high"],
                "default": "high", "enum": {"name": "MessagePriority"},
            }),
            Self::Text(max, min) => json!({"validator": "Text", "max": max, "min": min, "default": ""}),
            Self::ScheduledAt => json!({"validator": "FutureDatetime", "default": null, "nullable": true}),
            Self::Data => json!({"validator": "JSONObject", "default": null, "nullable": true}),
        };
        field["optional"] = true.into();
        if update {
            field["default"] = Value::Null;
            field["nullable"] = true.into();
        }
        field
    }
}
