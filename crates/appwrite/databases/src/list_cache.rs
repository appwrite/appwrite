//! The list cache PHP shares through Redis: `Appwrite\Utopia\Cache\ListCache`, and the key and
//! fields `Modules/Databases/Http/Databases/Action.php` names a collection's cached list
//! responses by (`getListCacheKey()`, `getListCacheField()`).
//!
//! Every key, field and value here is byte for byte what PHP writes, so either runtime serves
//! what the other cached: `tests/list_cache.rs` checks them against what PHP computed.

use utopia_database::value::{Array, Str};
use utopia_database::{Database, Document, Query, Value};

pub use appwrite_core::database::list_cache::{
    HEADER, ListCache, cached_documents, cached_total, documents_value, total_value,
};
use appwrite_core::database::list_cache::{json, md5, queries_json};

use crate::api::Api;

/// `LIST_CACHE_FIELD_DOCUMENTS`: the documents of a list, as their `getArrayCopy()`, with encrypted
/// values as they are stored. A server from before that reads and writes `documents`.
pub const DOCUMENTS: &str = "documents:2";
/// `LIST_CACHE_FIELD_TOTAL`: the total of a list, as a string.
pub const TOTAL: &str = "total";
/// `LIST_CACHE_FIELD_OPERATIONS`: the operations each listed document is metered for.
pub const OPERATIONS: &str = "operations:2";

/// `sprintf('%s', $value)` of a tenant or a sequence: `null` is empty.
fn segment(value: &Value) -> String {
    if matches!(value, Value::Null) { String::new() } else { utopia_database::value::to_text(value) }
}

/// `getListCacheKey()`: `<cacheName>-cache:<hostname>:<namespace>:<tenant>:database:<sequence>:collection:<id>`,
/// of the project's database.
pub async fn key(db: &Database, database: &Document, collection_id: &str) -> String {
    // `getHostname() ?? ''`: an adapter that cannot tell answers `''` in PHP.
    let hostname = db.hostname().await.ok().flatten().unwrap_or_default();
    format!(
        "{}-cache:{}:{}:{}:database:{}:collection:{}",
        db.cache_name(),
        hostname,
        db.namespace(),
        segment(&db.tenant()),
        segment(database.get("$sequence").unwrap_or(&Value::Null)),
        collection_id
    )
}

/// `getListCacheField()`: the type of the API, the md5 of the collection's schema, permissions and
/// document security, of the caller's roles and of the queries, then `kind`.
pub fn field(api: Api, collection: &Document, roles: &[Value], queries: &[Query], kind: &str) -> String {
    let empty = Value::Array(Array::new());
    let schema = [
        json(collection.get("attributes").unwrap_or(&empty)),
        json(collection.get("indexes").unwrap_or(&empty)),
        json(&permissions(collection)),
        json(collection.get("documentSecurity").unwrap_or(&Value::Bool(false))),
    ]
    .concat();
    format!(
        "{}:{}:{}:{}:{kind}",
        api.database_type(),
        md5(&schema),
        md5(&json(&Value::Array(roles.iter().cloned().collect()))),
        md5(&queries_json(queries)),
    )
}

/// `json_encode($collection->getPermissions())`'s argument.
fn permissions(collection: &Document) -> Value {
    let permissions = collection.permissions().unwrap_or_default();
    Value::Array(permissions.into_iter().map(|p| Value::Str(Str::from(p))).collect())
}

/// The operations of a list as PHP caches them: `Operations::counts()`, a list of integers.
pub fn operations_value(counts: &[i64]) -> php_std::Value {
    php_std::Value::Array(counts.iter().map(|c| php_std::Value::Int(*c)).collect())
}

/// `recordCachedOperations()`: the cached counts when they are a list of positive integers, one
/// per document; `None` otherwise (each document then counts one).
pub fn cached_operations(value: Option<php_std::Value>, documents: usize) -> Option<Vec<i64>> {
    let php_std::Value::Array(counts) = value? else { return None };
    if !counts.is_list() || counts.len() != documents {
        return None;
    }
    let mut list = Vec::with_capacity(documents);
    for count in counts.values() {
        match count {
            php_std::Value::Int(n) if *n >= 1 => list.push(*n),
            _ => return None,
        }
    }
    Some(list)
}
