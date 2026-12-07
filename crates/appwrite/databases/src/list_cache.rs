//! The list cache PHP shares through Redis: `Appwrite\Utopia\Cache\ListCache`, and the key and
//! fields `Modules/Databases/Http/Databases/Action.php` names a collection's cached list
//! responses by (`getListCacheKey()`, `getListCacheField()`).
//!
//! Every key, field and value here is byte for byte what PHP writes, so either runtime serves
//! what the other cached: `tests/list_cache.rs` checks them against what PHP computed.

use std::sync::Arc;

use php_std::json::Flags;
use utopia_cache::{Cache, Fields};
use utopia_database::value::{Array, Str, to_plain};
use utopia_database::{Database, Document, Query, Value};

/// `LIST_CACHE_FIELD_DOCUMENTS`: the documents of a list, as their `getArrayCopy()`.
pub const DOCUMENTS: &str = "documents";
/// `LIST_CACHE_FIELD_TOTAL`: the total of a list, as a string.
pub const TOTAL: &str = "total";
/// `LIST_CACHE_FIELD_OPERATIONS`: the operations each listed document is metered for.
pub const OPERATIONS: &str = "operations";

/// The response header that tells whether the documents were cached (`hit`) or read (`miss`).
pub const HEADER: &str = "x-appwrite-cache";

/// `ListCache::VERSION_TTL`: seconds a version is read back for.
const VERSION_TTL: i64 = 86400;

/// `json_encode($value)` with PHP's default flags; `""` when it fails (PHP's `false` in a
/// concatenation).
fn json(value: &Value) -> String {
    php_std::json::encode(value, Flags::NONE, php_std::json::DEFAULT_DEPTH).unwrap_or_default()
}

fn md5(text: &str) -> String {
    String::from_utf8_lossy(&php_std::string::md5_hex(text.as_bytes())).into_owned()
}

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

/// `getListCacheField()`: the md5 of the collection's schema, permissions and document
/// security, of the caller's roles and of the queries, then `kind`.
pub fn field(collection: &Document, roles: &[Value], queries: &[Query], kind: &str) -> String {
    let empty = Value::Array(Array::new());
    let schema = [
        json(collection.get("attributes").unwrap_or(&empty)),
        json(collection.get("indexes").unwrap_or(&empty)),
        json(&permissions(collection)),
        json(collection.get("documentSecurity").unwrap_or(&Value::Bool(false))),
    ]
    .concat();
    format!(
        "{}:{}:{}:{kind}",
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

/// `json_encode(array_map(fn ($q) => $q->toArray(), $queries))`: each query as `toString()`
/// writes it, as a list; `""` when one cannot be written.
fn queries_json(queries: &[Query]) -> String {
    let mut parts = Vec::with_capacity(queries.len());
    for query in queries {
        match query.to_json() {
            Ok(json) => parts.push(json),
            Err(_) => return String::new(),
        }
    }
    format!("[{}]", parts.join(","))
}

/// A collection's cached list responses: one cache hash (`key`), its fields named after the
/// version every purge changes.
///
/// PHP: `Appwrite\Utopia\Cache\ListCache`.
pub struct ListCache {
    cache: Arc<Cache>,
    key: String,
}

impl ListCache {
    pub fn new(cache: Arc<Cache>, key: String) -> Self {
        ListCache { cache, key }
    }

    /// The hash's key.
    pub fn key(&self) -> &str {
        &self.key
    }

    fn version_key(&self) -> String {
        format!("{}:version", self.key)
    }

    fn versioned(field: &str, version: &str) -> String {
        format!("{version}:{field}")
    }

    /// `purge()`: a new version, then the hash removed. Fails when the version cannot be
    /// changed.
    pub async fn purge(&self) -> utopia_cache::Result<bool> {
        let unavailable = || utopia_cache::Error::Unavailable {
            message: format!("Failed to change the version of the cached list responses of {}", self.key),
            previous: None,
        };
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|_| unavailable())?;
        let version = php_std::Value::Str(Str::from(php_std::encoding::bin2hex(&bytes)));
        if !self.cache.save(&self.version_key(), &version, "", VERSION_TTL).await? {
            return Err(unavailable());
        }
        self.cache.purge(&self.key, "").await
    }

    /// `getVersion()`: the version to save a list read under, taken before its query; `None`
    /// when the cache cannot tell, `""` when there is none yet.
    pub async fn version(&self) -> Option<String> {
        match self.cache.load(&self.version_key(), VERSION_TTL, "").await {
            Ok(Some(php_std::Value::Str(version))) => Some(String::from_utf8_lossy(version.as_bytes()).into_owned()),
            Ok(_) => Some(String::new()),
            Err(_) => None,
        }
    }

    /// `load()`: the value of a field cached under `version`, `None` when it is not cached.
    pub async fn load(&self, field: &str, ttl: i64, version: Option<&str>) -> Option<php_std::Value> {
        let version = version?;
        self.cache.load(&self.key, ttl, &Self::versioned(field, version)).await.ok().flatten()
    }

    /// `save()`: the fields under the version they were read at, unless a purge changed it.
    pub async fn save(&self, fields: Vec<(String, php_std::Value)>, version: Option<&str>) {
        let Some(version) = version else { return };
        if self.version().await.as_deref() != Some(version) {
            return;
        }
        let versioned: Fields =
            fields.into_iter().map(|(field, value)| (Self::versioned(&field, version), value)).collect();
        // PHP's `saveMany()` failure is swallowed, as is a cache that cannot be reached here.
        let _ = self.cache.save_many(&self.key, &versioned, 0).await;
    }
}

/// The documents of a list as PHP caches them: each `getArrayCopy()`.
pub fn documents_value(documents: &[Document]) -> php_std::Value {
    to_plain(&Value::Array(documents.iter().map(|d| Value::Array(d.array_copy())).collect()))
}

/// The operations of a list as PHP caches them: `Operations::counts()`, a list of integers.
pub fn operations_value(counts: &[i64]) -> php_std::Value {
    php_std::Value::Array(counts.iter().map(|c| php_std::Value::Int(*c)).collect())
}

/// The total of a list as PHP caches it: `(string) $total`.
pub fn total_value(total: i64) -> php_std::Value {
    php_std::Value::Str(Str::from(total.to_string()))
}

/// The documents a cached `documents` field holds, each `new Document($row)`; `None` when it
/// is not an array (`is_array()`), or a row is not one.
pub fn cached_documents(value: php_std::Value) -> Option<Vec<Document>> {
    let php_std::Value::Array(rows) = value else { return None };
    let mut documents = Vec::with_capacity(rows.len());
    for (_, row) in rows {
        let Value::Array(row) = utopia_database::value::from_plain(row) else { return None };
        documents.push(Document::new(row).ok()?);
    }
    Some(documents)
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

/// `(int) $cachedTotal`, unless it is `null` or not cached.
pub fn cached_total(value: Option<php_std::Value>) -> Option<i64> {
    match value? {
        php_std::Value::Null | php_std::Value::Bool(false) => None,
        value => Some(utopia_database::value::to_long(&utopia_database::value::from_plain(value))),
    }
}
