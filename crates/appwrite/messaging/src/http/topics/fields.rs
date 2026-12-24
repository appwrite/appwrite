//! What a topic is made of. The `New*` ones are an update's: left out or null keeps the stored value.

use serde_json::{Value, json};
use utopia_database::validator::roles::{ROLES, Roles};
use utopia_validators::object::{Nullable, Range, Text};

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;

pub(super) const MAX_QOS: i64 = 1;
/// `APP_PUSH_LEDGER_RETENTION` in `app/init/constants.php`.
pub(super) const PUSH_LEDGER_RETENTION: i64 = 60 * 60 * 24 * 7;

const MAX_NAME: usize = 128;
const MAX_DESCRIPTION: usize = 1024;

fn roles() -> Roles {
    Roles::new(LIMIT_ARRAY_PARAMS_SIZE as i64, ROLES.iter().map(|role| (*role).to_owned()).collect())
}

fn list(value: &Value) -> Option<Vec<String>> {
    let items: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(items) => items.values().collect(),
        _ => return None,
    };
    Some(items.into_iter().filter_map(Value::as_str).map(str::to_owned).collect())
}

pub(super) struct Subscribe;
impl Parameter for Subscribe {
    fn metadata(&self) -> Value {
        json!({
            "validator": "SubscriptionRoles", "max": LIMIT_ARRAY_PARAMS_SIZE,
            "default": ["users"], "optional": true, "nullable": false,
        })
    }
}
impl Input for Subscribe {
    type Output = Vec<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(list(&context.optional(name, json!(["users"]), &roles())?).unwrap_or_default())
    }
}

pub(super) struct NewSubscribe;
impl Parameter for NewSubscribe {
    fn metadata(&self) -> Value {
        json!({
            "validator": "SubscriptionRoles", "max": LIMIT_ARRAY_PARAMS_SIZE,
            "default": null, "optional": true, "nullable": true,
        })
    }
}
impl Input for NewSubscribe {
    type Output = Option<Vec<String>>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(list(&context.optional(name, Value::Null, &Nullable(roles()))?))
    }
}

pub(super) struct NewName;
impl Parameter for NewName {
    fn metadata(&self) -> Value {
        json!({"validator": "Text", "max": MAX_NAME, "default": null, "optional": true, "nullable": true})
    }
}
impl Input for NewName {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Text::new(MAX_NAME)))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

pub(super) struct Description;
impl Parameter for Description {
    fn metadata(&self) -> Value {
        json!({"validator": "Text", "max": MAX_DESCRIPTION, "min": 0, "default": "", "optional": true})
    }
}
impl Input for Description {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(MAX_DESCRIPTION, 0))?.unwrap_or_default())
    }
}

pub(super) struct NewDescription;
impl Parameter for NewDescription {
    fn metadata(&self) -> Value {
        json!({
            "validator": "Text", "max": MAX_DESCRIPTION, "min": 0, "default": null, "optional": true, "nullable": true,
        })
    }
}
impl Input for NewDescription {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Text::with_min(MAX_DESCRIPTION, 0)))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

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
