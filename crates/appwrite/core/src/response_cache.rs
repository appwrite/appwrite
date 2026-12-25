//! The response cache: each entry's key (`Appwrite\Utopia\Request::cacheIdentifier()`)
//! and where it is kept, the `responseCache` resource
//! (`app/init/resources/request.php`).
//!
//! PHP keeps an entry on the device of `_APP_CONNECTIONS_STORAGE_CACHE` when
//! that is set (and the key falls under `_APP_STORAGE_CACHE_PERCENT`), as one
//! object holding the bytes (`Utopia\Cache\Adapter\Storage`), and otherwise on
//! the filesystem under `APP_STORAGE_CACHE`; an entry the device misses is
//! read from the filesystem and copied over.

use std::path::Path;
use std::sync::Arc;

use bytes::Bytes;
use md5::{Digest, Md5};
use php_std::sort::{SortFlags, ksort};
use php_std::{Array, ArrayKey, Str};
use serde_json::{Map, Value};
use utopia_cache::{Cache, Filesystem};
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, Kind};
use utopia_storage::Device;

use crate::database::documents::Attributes;

/// How long an entry is served: 180 days (`$timestamp` of the init hook).
pub const TTL: i64 = 60 * 60 * 24 * 180;
/// `APP_CACHE_UPDATE`: an entry's access time is refreshed once a day.
pub const UPDATE: i64 = 24 * 60 * 60;
/// `storage-outputs-auto`: the image formats `auto` picks from the `Accept` header, in order.
pub const NEGOTIATED: &[(&str, &str)] = &[("avif", "image/avif"), ("webp", "image/webp")];
/// What the device stores an entry as.
const CONTENT_TYPE: &str = "application/octet-stream";

/// `APP_CACHE_BUSTER`.
const BUSTER: i64 = 4327;

/// `$request->cacheIdentifier()`: the MD5 of the URI, the PHP serialization
/// of the request's params (only `cache.params` when the route lists them,
/// the `X-Appwrite-Project` header as `project` unless a param sets it,
/// sorted by key) and the cache buster, joined by `*`.
pub fn identifier(uri: &str, params: &Map<String, Value>, allowed: Option<&[&str]>, project_header: &str) -> String {
    let mut array: Array = Array::new();
    for (key, value) in params {
        if allowed.is_some_and(|allowed| !allowed.contains(&key.as_str())) {
            continue;
        }
        array.set(ArrayKey::normalize(Str::from(key.as_str())), php_std::Value::from_json(value));
    }
    // `isset()`: a `null` param counts as missing.
    let project = ArrayKey::normalize(Str::from("project"));
    if array.get(&project).is_none_or(|v| matches!(v, php_std::Value::Null)) {
        array.set(project, php_std::Value::Str(Str::from(project_header)));
    }
    ksort(&mut array, SortFlags::Regular);
    let mut input = uri.as_bytes().to_vec();
    input.push(b'*');
    input.extend(php_std::serialize::serialize(&php_std::Value::Array(array)));
    input.push(b'*');
    input.extend(BUSTER.to_string().as_bytes());
    hex::encode(Md5::digest(&input))
}

/// The params `cacheIdentifier()` keys on: a negotiated param by the value
/// it resolved to (so it shares entries with explicit requests), or left
/// out when it resolved to nothing.
pub fn keyed(params: &Map<String, Value>, negotiated: &[(String, String)]) -> Map<String, Value> {
    let mut params = params.clone();
    for (param, value) in negotiated {
        if value.is_empty() {
            params.remove(param);
        } else {
            params.insert(param.clone(), Value::String(value.clone()));
        }
    }
    params
}

/// Where one key's entry is: `[$cache, $fallback]` of `$responseCache($key)`.
pub struct Store {
    filesystem: Cache<Filesystem>,
    /// The device, when the key lives there; the filesystem is then its fallback.
    device: Option<Arc<dyn Device>>,
}

impl Store {
    /// `$responseCache($key)` for project `project_id`, with the filesystem under `root`.
    pub fn of(root: &Path, project_id: &str, key: &str) -> crate::Result<Store> {
        let filesystem = Cache::new(Filesystem::new(root.join(format!("app-{project_id}"))));
        let device = match crate::device::cache(project_id) {
            Some(device) if crc32fast::hash(key.as_bytes()) % 100 < percent() => {
                Some(device.map_err(|error| crate::Error::internal(error.to_string()))?)
            }
            _ => None,
        };
        Ok(Store { filesystem, device })
    }

    /// `$cache->load($key, TTL)`, then on a device's miss the filesystem's entry, copied to
    /// the device. `None` for a miss and for what PHP's `empty()` holds empty.
    pub async fn load(&self, key: &str) -> Option<Bytes> {
        let Some(device) = &self.device else {
            return self.load_filesystem(key).await;
        };
        let since = time::OffsetDateTime::now_utc() - time::Duration::seconds(TTL);
        // `Storage::load()`: a device failure reads as a miss.
        let read = match device.read(&device.path(key), 0, None, None, Some(since)).await {
            Ok(body) => body.bytes().await.ok(),
            Err(_) => None,
        };
        if let Some(data) = read.filter(|data| present(data)) {
            return Some(data);
        }
        let data = self.load_filesystem(key).await?;
        // A key that just moved to the device: copied across instead of regenerated.
        let _ = device.write(&device.path(key), data.clone().into(), CONTENT_TYPE).await;
        Some(data)
    }

    async fn load_filesystem(&self, key: &str) -> Option<Bytes> {
        match self.filesystem.load(key, TTL, "").await {
            Ok(Some(php_std::Value::Str(data))) if present(data.as_bytes()) => {
                Some(Bytes::copy_from_slice(data.as_bytes()))
            }
            _ => None,
        }
    }

    /// `$cache->save($key, $data)`. A failure is logged: the response is already decided.
    pub async fn save(&self, key: &str, data: &Bytes) {
        let saved = match &self.device {
            Some(device) => device
                .write(&device.path(key), data.clone().into(), CONTENT_TYPE)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
            None => {
                let value = php_std::Value::Str(Str::from(data.to_vec()));
                self.filesystem.save(key, &value, "", 0).await.map(|_| ()).map_err(|e| e.to_string())
            }
        };
        if let Err(error) = saved {
            tracing::warn!(error = %error, "cache write failed");
        }
    }

    /// `$cache->purge($key)`, and with a device its filesystem fallback too: PHP purges only the
    /// device, so a superseded entry left on the filesystem could be copied back and served on
    /// the device's next miss.
    pub async fn purge(&self, key: &str) -> crate::Result<()> {
        let failed = |error: String| crate::Error::with_message(crate::ErrorType::GeneralUnknown, error);
        let Some(device) = &self.device else {
            return self.filesystem.purge(key, "").await.map(|_| ()).map_err(|e| failed(e.to_string()));
        };
        device.delete(&device.path(key), false).await.map_err(|e| failed(e.to_string()))?;
        // The fallback is best effort, as PHP never purges it: a failure is logged, not answered.
        if let Err(error) = self.filesystem.purge(key, "").await {
            tracing::warn!(error = %error, "cache fallback purge failed");
        }
        Ok(())
    }
}

/// What a response writes to the cache.
#[derive(Clone)]
pub struct Entry {
    /// [`identifier`].
    pub key: String,
    /// What the deletes worker finds the entry by (`cacheByResource`).
    pub resource: Option<String>,
    pub resource_type: Option<String>,
    pub mime_type: String,
    pub payload: Bytes,
    /// The request found no bytes for the key, though it may have a record: the payload is saved
    /// again, so an emptied store refills.
    pub missed: bool,
}

impl Entry {
    /// The shutdown (`app/controllers/shared/api.php`): the first request records the entry and
    /// saves the payload; later ones refresh the access time once per [`UPDATE`] and save the
    /// payload again when it is stale, missed or changed. `db` skips authorization.
    pub async fn write(&self, db: &Database, store: &Store) {
        let text = |value: Option<&str>| value.map_or(utopia_database::Value::Null, utopia_database::Value::from);
        let signature = hex::encode(Md5::digest(&self.payload));
        let now = Timestamp::now();
        let mut log = db.get_document("cache", &self.key, Vec::new(), false).await.unwrap_or_default();
        if log.is_empty() {
            let mut document = Document::default();
            document.put("$id", text(Some(&self.key)));
            document.put("resource", text(self.resource.as_deref()));
            document.put("resourceType", text(self.resource_type.as_deref()));
            document.put("mimeType", text(Some(&self.mime_type)));
            document.put("accessedAt", now.into());
            document.put("signature", text(Some(&signature)));
            match db.create_document("cache", document).await {
                Ok(_) => {
                    store.save(&self.key, &self.payload).await;
                    return;
                }
                // Another request created it first.
                Err(e) if e.is_a(Kind::Duplicate) => {
                    log = db.get_document("cache", &self.key, Vec::new(), false).await.unwrap_or_default();
                }
                Err(e) => {
                    tracing::warn!(error = %e, "cache entry write failed");
                    return;
                }
            }
        }
        let stale = log.datetime("accessedAt").is_none_or(|at| now.add_seconds(-UPDATE) > at);
        if stale {
            let mut update = Document::default();
            update.put("accessedAt", now.into());
            if let Err(e) = db.update_document("cache", log.id(), update).await {
                tracing::warn!(error = %e, "cache entry update failed");
            }
        }
        if stale || self.missed || log.string_or_empty("signature") != signature {
            store.save(&self.key, &self.payload).await;
        }
    }
}

/// `(int) _APP_STORAGE_CACHE_PERCENT` (100 when unset): the share of keys on the device.
fn percent() -> u32 {
    static PERCENT: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *PERCENT.get_or_init(|| {
        let value = utopia_system::env("_APP_STORAGE_CACHE_PERCENT").unwrap_or_else(|| "100".to_owned());
        let value = php_std::format::str_to_float(value.trim().as_bytes());
        value.clamp(0.0, 1000.0) as u32
    })
}

/// Not `empty()`: neither `""` nor `"0"`.
fn present(data: &[u8]) -> bool {
    !data.is_empty() && data != b"0"
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn params(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    /// The storage preview's `cache.params`.
    const PREVIEW: &[&str] = &[
        "width",
        "height",
        "gravity",
        "quality",
        "borderWidth",
        "borderColor",
        "borderRadius",
        "opacity",
        "rotation",
        "background",
        "output",
        "project",
    ];

    /// Keys PHP computes on the oracle (`docker exec appwrite php`) for the
    /// same URI, params and header: `Request::cacheIdentifier()`.
    #[test]
    fn keys_match_php() {
        let uri = "/v1/storage/buckets/b1/files/f1/preview";
        // A preview's query: strings, filtered to `cache.params`, sorted;
        // the project from the header.
        let query = params(json!({"width": "100", "output": "webp", "token": "x", "height": "50"}));
        assert_eq!(identifier(uri, &query, Some(PREVIEW), "p1"), "a53008527c1737a1f3ddb41e785ca852");
        // The `project` param wins over the header.
        let query = params(json!({"project": "p2", "width": "100"}));
        assert_eq!(identifier(uri, &query, Some(PREVIEW), "p1"), "0b3281b8340f99794c63a2e5ff575928");
        // Every param when the route lists none; typed JSON values, nested
        // arrays and numeric keys.
        let body = params(json!({"b": 1, "a": [1, "x", true, null, 1.5], "10": {"k": "v"}, "2": false}));
        assert_eq!(identifier("/v1/avatars/image", &body, None, ""), "a64c1d1b29a02e54c5046cbcfd75eb23");
        // Every query param when the route lists none.
        let query = params(json!({"width": "100", "output": "webp", "token": "x", "height": "50"}));
        assert_eq!(identifier(uri, &query, None, "p1"), "70d009a32f65524ae922f20cd636908f");
        // The entry PHP's API wrote for `GET /v1/avatars/flags/us?width=10&height=10`
        // on the console (`/storage/cache/app-console/<key>`).
        let query = params(json!({"width": "10", "height": "10"}));
        assert_eq!(identifier("/v1/avatars/flags/us", &query, None, "console"), "ff6e5e9378c6d6a3d5ff9ccde7e29382");
    }

    /// `Request::cacheIdentifier()`, by PHP:
    /// `md5($uri . '*' . serialize($params) . '*' . APP_CACHE_BUSTER)`.
    #[test]
    fn cache_identifier_matches_php() {
        let flags = params(json!({"width": "100", "height": "50"}));
        assert_eq!(identifier("/v1/avatars/flags/us", &flags, None, "p1"), "b7170e084d342dfbca17eb415a94a5a2");
        let preview = params(json!({"width": "100", "token": "x", "project": "p2", "5": "a"}));
        assert_eq!(
            identifier("/v1/storage/buckets/b/files/f/preview", &preview, Some(&["width", "project"]), "p1"),
            "faf402ff8bd061a60af429200a4d86d7"
        );
        let numeric = params(json!({"name": "A B", "10": "x", "9": "y", "b": "z"}));
        assert_eq!(identifier("/v1/avatars/initials", &numeric, None, ""), "7f301db9ba4c392d96602a02b688431a");
    }
}
