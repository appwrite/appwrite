//! Presences routes in service order.
use appwrite_core::platform::params::SdkParameter::{Optional, Required};
use appwrite_core::platform::params::{Bool, Input, Parameter, ProjectUid, RequiredText, SdkMethod, SdkOptions};
use appwrite_core::platform::{ActionContext, Audit, Context, Group, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route, validators};
use php_std::datetime::{DateTime, TzInfo};
use serde_json::{Value, json};
use utopia_database::validator::datetime::{Datetime, Precision};
use utopia_database::value::Array;
use utopia_http::Method;
use utopia_validators::object::json::Object;
use utopia_validators::object::{Range, Text, Type, Validator};

use crate::model::Presence;
use crate::permissions::Grants;
use crate::store::{self, PRESENCES};

const GROUPS: &[Group] = &[Group::Api, Group::Presences];

/// The user a key or a privileged user writes for.
struct Target;
impl Parameter for Target {
    fn metadata(&self) -> Value {
        json!({"validator":"UID","default":null,"optional":true})
    }
}
impl Input for Target {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        text(context, name, &validators::uid())
    }
}

struct NewStatus;
impl Parameter for NewStatus {
    fn metadata(&self) -> Value {
        json!({"validator":"Text","default":null,"max":255,"optional":true})
    }
}
impl Input for NewStatus {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        text(context, name, &Text::new(255))
    }
}

/// A date after now and within the next 30 days.
struct Expiry;
impl Parameter for Expiry {
    fn metadata(&self) -> Value {
        json!({"validator":"PresenceExpiry","default":null,"optional":true})
    }
}
impl Input for Expiry {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        text(context, name, &ExpiryValidator::new()?)
    }
}

struct ExpiryValidator(Datetime);
impl ExpiryValidator {
    fn new() -> Result<Self> {
        Ok(Self(Datetime::new(date("now")?, date("+30 days")?, true, Precision::Any, 0)?))
    }
}
impl Validator for ExpiryValidator {
    fn description(&self) -> String {
        self.0.description()
    }

    fn is_valid(&self, value: &Value) -> bool {
        self.0.is_valid(&utopia_database::Value::from_json(value))
    }

    fn kind(&self) -> Type {
        Type::String
    }
}

fn date(text: &str) -> Result<DateTime> {
    DateTime::new(text.as_bytes(), None, &TzInfo::utc()).map_err(|e| Error::internal(e.message().to_string()))
}

fn text(context: &Context, name: &str, validator: &dyn Validator) -> Result<Option<String>> {
    Ok(context.optional(name, Value::Null, validator)?.as_str().map(str::to_owned))
}

struct Metadata;
impl Parameter for Metadata {
    fn metadata(&self) -> Value {
        json!({"validator":"JSONObject","default":[],"optional":true})
    }
}
impl Input for Metadata {
    type Output = utopia_database::Value;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(NewMetadata.read(context, name)?.unwrap_or_else(|| Array::new().into()))
    }
}

struct NewMetadata;
impl Parameter for NewMetadata {
    fn metadata(&self) -> Value {
        json!({"validator":"JSONObject","default":null,"optional":true})
    }
}
impl Input for NewMetadata {
    type Output = Option<utopia_database::Value>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let validator = Object::default();
        match context.optional(name, Value::Null, &validator)? {
            Value::Null => Ok(None),
            // Stored as an empty array, as PHP does. A nested empty object stays an object.
            Value::Object(fields) if fields.is_empty() => Ok(Some(Array::new().into())),
            // The validator also takes an object's JSON text, which PHP's action then fails on.
            Value::String(_) => Err(Error::invalid_param(name, &validator.description())),
            metadata => Ok(Some(utopia_database::Value::from_json(&metadata))),
        }
    }
}

/// How long a list may be served from the cache, in seconds. Zero reads the database.
struct CacheTtl;
impl Parameter for CacheTtl {
    fn metadata(&self) -> Value {
        json!({"validator":"Range","default":0,"min":0,"max":86400,"optional":true})
    }
}
impl Input for CacheTtl {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let ttl = context.optional(name, Value::from(0), &Range::new(0, 86400))?;
        Ok(Range::value(&ttl).unwrap_or(0))
    }
}

const WRITE: Labels = Labels { dry_run: true, ..Labels::NONE };

/// The usage metric that counts the presences of a project.
const METRIC: &str = "users.presence";

/// Only a key or a privileged user names the user a presence is for.
fn check_target(ctx: &ActionContext<'_>, target: Option<&str>) -> Result<()> {
    if target.is_some_and(|id| id != "0") && !ctx.is_key() && !ctx.is_privileged() {
        return Err(Error::with_message(
            ErrorType::GeneralUnauthorizedScope,
            "userId is not allowed for non-API key and non-privileged users",
        ));
    }
    Ok(())
}

pub mod delete;
pub mod get;
pub mod list;
pub mod update;
pub mod upsert;

pub(crate) const ROUTES: &[Route] = &[upsert::ROUTE, get::ROUTE, list::ROUTE, update::ROUTE, delete::ROUTE];
