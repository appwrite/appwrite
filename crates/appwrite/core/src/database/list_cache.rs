//! `Appwrite\Utopia\Cache\ListCache`: the cached list responses of a collection, which PHP and
//! Rust share through Redis.

use std::sync::Arc;

use utopia_cache::{Cache, Fields};
use utopia_database::value::Str;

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
