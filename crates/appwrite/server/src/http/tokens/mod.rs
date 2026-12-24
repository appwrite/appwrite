//! PHP-served Tokens SDK declarations in registration order.
use appwrite_core::platform::params::{Bool, Parameter, ProjectUid};
use appwrite_core::platform::{Group, Labels, Limit, Part, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

struct Expiry;
impl Parameter for Expiry {
    fn metadata(&self) -> Value {
        json!({"validator":"Datetime","future":true,"nullable":true,"optional":true,"default":null})
    }
}

struct FileTokens;
impl Parameter for FileTokens {
    fn metadata(&self) -> Value {
        json!({"validator":"FileTokens","default":[],"optional":true})
    }
}

macro_rules! file_params {
    ($name:ident, $($field:expr),+ $(,)?) => {
        params! { spec $name {
            param!("bucketId", ProjectUid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
            param!("fileId", ProjectUid, "File unique ID."),
            $($field,)+
        } }
    };
}

file_params!(Create, param!("expire", Expiry, "Token expiry date"));
file_params!(
    List,
    param!(
        "queries",
        FileTokens,
        "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: expire"
    ),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
);
params! { spec ById {
    param!("tokenId", ProjectUid, "Token ID."),
} }
params! { spec Update {
    param!("tokenId", ProjectUid, "Token unique ID."),
    param!("expire", Expiry, "File token expiry date"),
} }

const WRITE: Labels =
    Labels { abuse: &[Limit::attempts(&[Part::Ip, Part::Method, Part::Url, Part::UserId], 60, 60)], ..Labels::NONE };
const GROUPS: &[Group] = &[Group::Api, Group::Tokens];
const AUTH: &[&str] = &["Admin", "Key"];

pub mod buckets;
pub mod delete;
pub mod get;
pub mod update;

pub(crate) const ROUTES: &[Route] =
    &[buckets::files::create::ROUTE, get::ROUTE, buckets::files::list::ROUTE, update::ROUTE, delete::ROUTE];
