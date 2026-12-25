//! What a message is made of. The `New*` ones are an update's: left out or null keeps the stored value.

use serde_json::{Value, json};
use utopia_database::validator::datetime::{Datetime, Precision, default_max, default_min};
use utopia_database::value::Array;
use utopia_emails::EmailValidator;
use utopia_validators::object::json::Object;
use utopia_validators::object::{
    ArrayList, Boolean, Integer, Nullable, Text as TextValidator, Type, Validator, WhiteList,
};

use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::{Error, Result, validators};

/// `CompoundUID`: a bucket ID and a file ID, separated by a colon.
struct Compound;

impl Validator for Compound {
    fn description(&self) -> String {
        "Must consist of multiple UIDs separated by a colon. Each UID must contain at most 36 chars. Valid chars are a-z, A-Z, 0-9, and underscore. Can't start with a special char.".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        let Some(text) = value.as_str() else { return false };
        let ids: Vec<&str> = text.split(':').collect();
        ids.len() > 1 && ids.into_iter().all(|id| Validator::is_valid(&validators::uid(), &Value::from(id)))
    }

    fn kind(&self) -> Type {
        Type::String
    }
}

fn uids(context: &mut Context) -> Result<ArrayList<utopia_database::validator::uid::Uid>> {
    Ok(ArrayList::new(validators::uid_for(&context.db()?), 0))
}

fn priorities() -> WhiteList {
    WhiteList::new(&["normal", "high"])
}

fn list(value: &Value) -> Option<Vec<String>> {
    let items: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(items) => items.values().collect(),
        _ => return None,
    };
    Some(items.into_iter().filter_map(Value::as_str).map(str::to_owned).collect())
}

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

/// One field twice: as a new message takes it, with its default, and as an update does.
macro_rules! fields {
    ($(
        $created:ident, $changed:ident $(($argument:ident: $kind:ty $(, $more:ident: $other:ty)*))? => $output:ty {
            metadata: $metadata:expr,
            validator: |$context:ident| $validator:expr,
            value: $value:expr,
        }
    )*) => {$(
        pub(super) struct $created $((pub $kind $(, pub $other)*))?;

        impl Parameter for $created {
            fn metadata(&self) -> Value {
                let Self $(($argument $(, $more)*))? = self;
                let mut metadata = $metadata;
                metadata["optional"] = true.into();
                metadata
            }
        }

        impl Input for $created {
            type Output = $output;
            fn read(&self, $context: &mut Context, name: &str) -> Result<Self::Output> {
                let Self $(($argument $(, $more)*))? = self;
                let default = self.metadata()["default"].take();
                let validator = $validator;
                let value = $context.optional(name, default, &validator)?;
                Ok($value(&value).unwrap_or_default())
            }
        }

        pub(super) struct $changed $((pub $kind $(, pub $other)*))?;

        impl Parameter for $changed {
            fn metadata(&self) -> Value {
                let Self $(($argument $(, $more)*))? = self;
                let mut metadata = $metadata;
                metadata["optional"] = true.into();
                metadata["default"] = Value::Null;
                metadata["nullable"] = true.into();
                metadata
            }
        }

        impl Input for $changed {
            type Output = Option<$output>;
            fn read(&self, $context: &mut Context, name: &str) -> Result<Self::Output> {
                let Self $(($argument $(, $more)*))? = self;
                let validator = Nullable($validator);
                let value = $context.optional(name, Value::Null, &validator)?;
                Ok($value(&value))
            }
        }
    )*};
}

fields! {
    Ids, NewIds => Vec<String> {
        metadata: json!({"validator": "UID", "arrayMax": 0, "default": [], "injections": ["dbForProject"]}),
        validator: |context| uids(context)?,
        value: list,
    }
    Emails, NewEmails => Vec<String> {
        metadata: json!({"validator": "Email", "arrayMax": 0, "default": []}),
        validator: |context| ArrayList::new(EmailValidator::default(), 0),
        value: list,
    }
    Flag, NewFlag => bool {
        metadata: json!({"validator": "Boolean", "loose": false, "default": false}),
        validator: |context| Boolean::STRICT,
        value: Value::as_bool,
    }
    ReplyTo, NewReplyTo => String {
        metadata: json!({"validator": "Email", "allowEmpty": true, "default": ""}),
        validator: |context| EmailValidator::new(true),
        value: text,
    }
    ImageId, NewImageId => String {
        metadata: json!({"validator": "CompoundUID", "default": ""}),
        validator: |context| Compound,
        value: text,
    }
    Badge, NewBadge => i64 {
        metadata: json!({"validator": "Integer", "default": -1, "example": "1"}),
        validator: |context| Integer::default(),
        value: Value::as_i64,
    }
    Priority, NewPriority => String {
        metadata: json!({
            "validator": "WhiteList", "strict": false, "values": ["normal", "high"],
            "default": "high", "enum": {"name": "MessagePriority"},
        }),
        validator: |context| priorities(),
        value: text,
    }
    Text, NewText(max: usize, min: usize) => String {
        metadata: json!({"validator": "Text", "max": max, "min": min, "default": ""}),
        validator: |context| TextValidator::with_min(*max, *min),
        value: text,
    }
}

/// Files as `<BUCKET_ID>:<FILE_ID>`. A new message keeps an explicit null.
pub(super) struct Attachments;
impl Parameter for Attachments {
    fn metadata(&self) -> Value {
        json!({"validator": "CompoundUID", "arrayMax": 0, "default": [], "nullable": true, "optional": true})
    }
}
impl Input for Attachments {
    type Output = Option<Vec<String>>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(list(&context.optional(name, json!([]), &Nullable(ArrayList::new(Compound, 0)))?))
    }
}

pub(super) struct NewAttachments;
impl Parameter for NewAttachments {
    fn metadata(&self) -> Value {
        json!({"validator": "CompoundUID", "arrayMax": 0, "default": null, "nullable": true, "optional": true})
    }
}
impl Input for NewAttachments {
    type Output = Option<Vec<String>>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(list(&context.optional(name, Value::Null, &Nullable(ArrayList::new(Compound, 0)))?))
    }
}

/// A date in the future.
pub(super) struct ScheduledAt;
impl Parameter for ScheduledAt {
    fn metadata(&self) -> Value {
        json!({"validator": "FutureDatetime", "default": null, "nullable": true, "optional": true})
    }
}
impl Input for ScheduledAt {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let future = Datetime::new(default_min(), default_max(), true, Precision::Any, 0)?;
        Ok(text(&context.optional(name, Value::Null, &Nullable(future))?))
    }
}

/// A push's own data: a JSON object or its text.
pub(super) struct Data;
impl Parameter for Data {
    fn metadata(&self) -> Value {
        json!({"validator": "JSONObject", "default": null, "nullable": true, "optional": true})
    }
}
impl Input for Data {
    type Output = Option<utopia_database::Value>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let validator = Nullable(Object::default());
        let invalid = |_| Error::invalid_param(name, &validator.description());
        let value = match context.optional(name, Value::Null, &validator)? {
            Value::Null => return Ok(None),
            Value::String(text) => serde_json::from_str(&text).map_err(invalid)?,
            value => value,
        };
        Ok(Some(match value {
            // Stored as an empty array, as PHP does. A nested empty object stays an object.
            Value::Object(fields) if fields.is_empty() => Array::new().into(),
            value => utopia_database::Value::from_json(&value),
        }))
    }
}
