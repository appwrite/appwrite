//! The preview's response cache, as PHP keeps it: the entry's key
//! (`Appwrite\Utopia\Request::cacheIdentifier()`), its bytes where the
//! `responseCache` resource puts them (`app/init/resources/request.php`), and
//! its record in the project's `cache` collection
//! (`app/controllers/shared/api.php`, the `api` group's init and shutdown).
//!
//! PHP keeps an entry on the device of `_APP_CONNECTIONS_STORAGE_CACHE` when
//! that is set (and the key falls under `_APP_STORAGE_CACHE_PERCENT`), as one
//! object holding the bytes (`Utopia\Cache\Adapter\Storage`), and otherwise on
//! the filesystem under `APP_STORAGE_CACHE`; an entry the device misses is
//! read from the filesystem and copied over. Core's own `cache` hooks read the
//! filesystem only, so the preview, whose entries Cloud keeps on the device,
//! keeps them here.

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

use appwrite_core::database::documents::Attributes;

/// `APP_CACHE_BUSTER`.
const BUSTER: i64 = 4327;
/// How long an entry is served: 180 days (`$timestamp` of the init hook).
pub const TTL: i64 = 60 * 60 * 24 * 180;
/// `APP_CACHE_UPDATE`: an entry's access time is refreshed once a day.
pub const UPDATE: i64 = 24 * 60 * 60;
/// What the device stores an entry as.
const CONTENT_TYPE: &str = "application/octet-stream";

/// `$request->cacheIdentifier()`: the MD5 of the URI, the PHP serialization of the
/// request's params (only `allowed`, when a route names them, the `X-Appwrite-Project` header as `project` unless a
/// param sets it, sorted by key) and the cache buster, joined by `*`. Core's
/// `cache_write::identifier`, which this must stay equal to.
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

/// The params `cacheIdentifier()` keys on: a negotiated param by the value it resolved to
/// (so it shares entries with explicit requests), or left out when it resolved to nothing.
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
    pub fn of(root: &Path, project_id: &str, key: &str) -> appwrite_core::Result<Store> {
        let filesystem = Cache::new(Filesystem::new(root.join(format!("app-{project_id}"))));
        let device = match crate::device::cache(project_id) {
            Some(device) if crc32fast::hash(key.as_bytes()) % 100 < percent() => {
                Some(device.map_err(|error| appwrite_core::Error::internal(error.to_string()))?)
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
            tracing::warn!(error = %error, "preview cache write failed");
        }
    }

    /// `$cache->purge($key)`, and with a device its filesystem fallback too: PHP purges only the
    /// device, so a superseded entry left on the filesystem could be copied back and served on
    /// the device's next miss.
    pub async fn purge(&self, key: &str) -> appwrite_core::Result<()> {
        let failed =
            |error: String| appwrite_core::Error::with_message(appwrite_core::ErrorType::GeneralUnknown, error);
        let Some(device) = &self.device else {
            return self.filesystem.purge(key, "").await.map(|_| ()).map_err(|e| failed(e.to_string()));
        };
        device.delete(&device.path(key), false).await.map_err(|e| failed(e.to_string()))?;
        // The fallback is best effort, as PHP never purges it: a failure is logged, not answered.
        if let Err(error) = self.filesystem.purge(key, "").await {
            tracing::warn!(error = %error, "preview cache fallback purge failed");
        }
        Ok(())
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

/// The shutdown's write of a rendered preview (`$response->getPayload()`): the first request
/// records the entry and saves the payload; later ones refresh the access time once per
/// [`UPDATE`] and save the payload again when it is stale, missed or changed. `db` skips
/// authorization.
pub async fn write(
    db: &Database,
    store: &Store,
    key: &str,
    resource: &str,
    resource_type: &str,
    mime: &str,
    payload: &Bytes,
) {
    let signature = hex::encode(Md5::digest(payload));
    let now = Timestamp::now();
    let mut log = db.get_document("cache", key, Vec::new(), false).await.unwrap_or_default();
    if log.is_empty() {
        let mut document = Document::default();
        document.put("$id", utopia_database::Value::from(key));
        document.put("resource", utopia_database::Value::from(resource));
        document.put("resourceType", utopia_database::Value::from(resource_type));
        document.put("mimeType", utopia_database::Value::from(mime));
        document.put("accessedAt", now.into());
        document.put("signature", utopia_database::Value::from(signature.as_str()));
        match db.create_document("cache", document).await {
            Ok(_) => {
                store.save(key, payload).await;
                return;
            }
            // Another request created it first.
            Err(e) if e.is_a(Kind::Duplicate) => {
                log = db.get_document("cache", key, Vec::new(), false).await.unwrap_or_default();
            }
            Err(e) => {
                tracing::warn!(error = %e, "preview cache entry write failed");
                return;
            }
        }
    }
    let stale = log.datetime("accessedAt").is_none_or(|at| now.add_seconds(-UPDATE) > at);
    if stale {
        let mut update = Document::default();
        update.put("accessedAt", now.into());
        if let Err(e) = db.update_document("cache", log.id(), update).await {
            tracing::warn!(error = %e, "preview cache entry update failed");
        }
    }
    // The init hook missed the entry, so the payload is saved again: an emptied store refills.
    store.save(key, payload).await;
}
