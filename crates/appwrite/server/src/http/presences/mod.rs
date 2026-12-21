//! PHP-served Presences SDK declarations in service order.
use appwrite_core::platform::params::SdkParameter::{Optional, Required};
use appwrite_core::platform::params::{Bool, Parameter, ProjectUid, SdkMethod, SdkOptions};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::http::StaticQueries;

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

params! { spec ById {
    param!("presenceId", ProjectUid, "Presence unique ID."),
} }

pub mod delete;
pub mod get;
pub mod list;
pub mod update;
pub mod upsert;

pub(crate) const ROUTES: &[Route] = &[upsert::ROUTE, get::ROUTE, list::ROUTE, update::ROUTE, delete::ROUTE];
