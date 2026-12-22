//! Presences routes in service order. PHP serves the writes.
use appwrite_core::platform::params::SdkParameter::{Optional, Required};
use appwrite_core::platform::params::{Bool, Input, Parameter, ProjectUid, SdkMethod, SdkOptions};
use appwrite_core::platform::{ActionContext, Context, Group, Labels, Reply, Route};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{Error, ErrorType, Result, ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;
use utopia_validators::object::Range;

use crate::model::Presence;

const PRESENCES: &str = "presenceLogs";

const GROUPS: &[Group] = &[Group::Api, Group::Presences];

enum Field {
    User,
    Status,
    NewStatus,
    Expiry,
    Permissions,
    Metadata,
    NewMetadata,
    Ttl,
}
impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::User => json!({"validator":"UID","default":null,"optional":true}),
            Self::Status => json!({"validator":"Text","default":"","max":255}),
            Self::NewStatus => json!({"validator":"Text","default":null,"max":255,"optional":true}),
            Self::Expiry => json!({"validator":"PresenceExpiry","default":null,"optional":true}),
            Self::Permissions => {
                json!({"validator":"Permissions","default":null,"optional":true,"max":LIMIT_ARRAY_PARAMS_SIZE,"allowed":["read","update","delete","write"]})
            }
            Self::Metadata => json!({"validator":"JSONObject","default":[],"optional":true}),
            Self::NewMetadata => json!({"validator":"JSONObject","default":null,"optional":true}),
            Self::Ttl => json!({"validator":"Range","default":0,"min":0,"max":86400,"optional":true}),
        }
    }
}

/// How long a list may be served from the cache, in seconds. Zero reads the database.
struct CacheTtl;
impl Parameter for CacheTtl {
    fn metadata(&self) -> Value {
        Field::Ttl.metadata()
    }
}
impl Input for CacheTtl {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let ttl = context.optional(name, Value::from(0), &Range::new(0, 86400))?;
        Ok(Range::value(&ttl).unwrap_or(0))
    }
}

params! { spec ById {
    param!("presenceId", ProjectUid, "Presence unique ID."),
} }

pub mod delete;
pub mod get;
pub mod list;
pub mod update;
pub mod upsert;

pub(crate) const ROUTES: &[Route] = &[upsert::ROUTE, get::ROUTE, list::ROUTE, update::ROUTE, delete::ROUTE];
