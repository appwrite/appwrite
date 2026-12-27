//! Token actions in registration order.
use crate::model::Token;
use appwrite_core::database::{collections, documents::Attributes};
use appwrite_core::platform::params::{Bool, Input, Parameter, ProjectUid, QueryList};
use appwrite_core::platform::{ActionContext, Audit, Context, Group, Labels, Limit, Part, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use serde_json::{Value, json};
use utopia_database::validator::datetime::{Datetime, Precision, default_max, default_min};
use utopia_database::{Database, Document};
use utopia_http::Method;
use utopia_validators::object::Nullable;

struct Expiry;
impl Parameter for Expiry {
    fn metadata(&self) -> Value {
        json!({"validator":"Datetime","future":true,"nullable":true,"optional":true,"default":null})
    }
}

impl Input for Expiry {
    type Output = Option<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let future = Datetime::new(default_min(), default_max(), true, Precision::Any, 0)?;
        Ok(context.optional(name, Value::Null, &Nullable(future))?.as_str().map(str::to_owned))
    }
}

params! { Create {
    bucket_id: param!("bucketId", ProjectUid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    file_id: param!("fileId", ProjectUid, "File unique ID."),
    expire: param!("expire", Expiry, "Token expiry date"),
} }
params! { List {
    bucket_id: param!("bucketId", ProjectUid, "Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket)."),
    file_id: param!("fileId", ProjectUid, "File unique ID."),
    queries: param!("queries", QueryList(&collections::FILE_TOKENS, "FileTokens"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: expire"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { ById {
    token_id: param!("tokenId", ProjectUid, "Token ID."),
} }
params! { Update {
    token_id: param!("tokenId", ProjectUid, "Token unique ID."),
    expire: param!("expire", Expiry, "File token expiry date"),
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

const COLLECTION: &str = "resourceTokens";
const FILE_PATH: &str = "bucket/{request.bucketId}/file/{request.fileId}";

async fn load(ctx: &mut ActionContext<'_>, db: &Database, id: &str) -> Result<Document> {
    let row = db.get_document(COLLECTION, id, Vec::new(), false).await?;
    if row.is_empty() {
        return Err(Error::new(ErrorType::TokenNotFound));
    }
    if row.string_or_empty("resourceType") == "files"
        && let Some((bucket, file)) = row.string_or_empty("resourceId").split_once(':')
        && !bucket.is_empty()
        && !file.is_empty()
    {
        ctx.usage_path(format!("bucket/{bucket}/file/{file}"));
    }
    Ok(row)
}
