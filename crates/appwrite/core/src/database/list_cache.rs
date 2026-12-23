//! `Appwrite\Utopia\Cache\ListCache`: the cached list responses of a collection, which PHP and
//! Rust share through Redis.

use std::sync::Arc;

use php_std::json::Flags;
use utopia_cache::{Cache, Fields};
use utopia_database::value::Str;
use utopia_database::{Database, Document, Query, Value};

/// `ListCache::VERSION_TTL`: seconds a version is read back for.
const VERSION_TTL: i64 = 86400;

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

    /// Purges the lists of `collection` after a write committed: a cache outage is logged, not
    /// returned.
    pub async fn purge_after_write(db: &Database, collection: &str) {
        let purge = async {
            let (key, _, _) = db.cache_keys(collection, None, &[]).await.map_err(|e| e.to_string())?;
            ListCache::new(db.cache(), key).purge().await.map_err(|e| e.to_string())
        };
        if let Err(error) = purge.await {
            tracing::warn!(%error, collection, "list cache purge failed");
        }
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

/// The response header that tells whether the documents were cached (`hit`) or read (`miss`).
pub const HEADER: &str = "x-appwrite-cache";

/// `json_encode($value)` with PHP's default flags; `""` when it fails (PHP's `false` in a
/// concatenation).
pub fn json(value: &Value) -> String {
    php_std::json::encode(value, Flags::NONE, php_std::json::DEFAULT_DEPTH).unwrap_or_default()
}

pub fn md5(text: &str) -> String {
    String::from_utf8_lossy(&php_std::string::md5_hex(text.as_bytes())).into_owned()
}

/// `json_encode(array_map(fn ($q) => $q->toArray(), $queries))`: each query as `toString()`
/// writes it, as a list; `""` when one cannot be written.
pub fn queries_json(queries: &[Query]) -> String {
    let mut parts = Vec::with_capacity(queries.len());
    for query in queries {
        match query.to_json() {
            Ok(json) => parts.push(json),
            Err(_) => return String::new(),
        }
    }
    format!("[{}]", parts.join(","))
}

/// The documents of a list as PHP caches them: each `getArrayCopy()`.
pub fn documents_value(documents: &[Document]) -> php_std::Value {
    php_std::Value::Array(documents.iter().map(|document| php_std::Value::Array(document.plain_copy())).collect())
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

/// `(int) $cachedTotal`, unless it is `null` or not cached.
pub fn cached_total(value: Option<php_std::Value>) -> Option<i64> {
    match value? {
        php_std::Value::Null | php_std::Value::Bool(false) => None,
        value => Some(utopia_database::value::to_long(&utopia_database::value::from_plain(value))),
    }
}
