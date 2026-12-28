//! Storage device resolution and PNG persistence for `worker-screenshots`.
//!
//! Mirrors `getDevice(APP_STORAGE_UPLOADS . '/app-' . $project->getId())` in
//! `app/init/resources.php` and `Screenshots.php`'s upload + rollback logic.

use std::sync::Arc;

use async_trait::async_trait;
use bytes::Bytes;
use utopia_dsn::Dsn;
use utopia_storage::{Body, Device, DeviceType, Local, S3};

use crate::config::Storage as StorageConfig;

/// `APP_STORAGE_UPLOADS` (`app/init/constants.php`).
pub const APP_STORAGE_UPLOADS: &str = "/storage/uploads";

/// Metadata produced when a screenshot PNG is written to storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFile {
    pub path: String,
    pub signature: String,
    pub size_original: u64,
    pub size_actual: u64,
}

/// Abstract storage backend so `ScreenshotRunner` can be unit-tested without disk or network I/O.
#[async_trait]
pub trait ScreenshotStorage: Send + Sync {
    async fn write_png(
        &self,
        project_id: &str,
        bucket_id: &str,
        file_id: &str,
        png: Vec<u8>,
    ) -> Result<StoredFile, String>;

    /// Deletes `path` and returns `Ok(true)` if the object is gone (either `delete` returned `true`
    /// or `exists` returns `false`), matching PHP `Screenshots::deleteScreenshots()`.
    async fn delete_if_exists(&self, project_id: &str, path: &str) -> Result<bool, String>;
}

/// Production storage adapter backed by a single shared `utopia-storage` [`Device`] rooted at
/// [`APP_STORAGE_UPLOADS`]. Reusing one device across projects avoids rebuilding `S3`'s
/// `HttpClient` (`rustls::RootCertStore` + `hyper` connection pool) on every upload.
#[derive(Clone)]
pub struct UtopiaScreenshotStorage {
    device: Arc<dyn Device>,
}

impl UtopiaScreenshotStorage {
    pub fn new(config: &StorageConfig) -> Result<Self, String> {
        let device = build_device(config, APP_STORAGE_UPLOADS)?;
        Ok(Self { device })
    }
}

#[async_trait]
impl ScreenshotStorage for UtopiaScreenshotStorage {
    async fn write_png(
        &self,
        project_id: &str,
        bucket_id: &str,
        file_id: &str,
        png: Vec<u8>,
    ) -> Result<StoredFile, String> {
        write_png_to_device(self.device.as_ref(), project_id, bucket_id, file_id, png).await
    }

    async fn delete_if_exists(&self, _project_id: &str, path: &str) -> Result<bool, String> {
        let deleted = self.device.delete(path, false).await.map_err(|e| e.to_string())?;
        if deleted {
            return Ok(true);
        }
        let still_exists = self.device.exists(path).await.map_err(|e| e.to_string())?;
        Ok(!still_exists)
    }
}

/// Writes `png` to `device` and returns its path, ETag/MD5 signature, and byte size.
///
/// `Device::write` returns the stored object's unquoted ETag/MD5 directly, and screenshots are
/// stored uncompressed (`algorithm = "none"`), so no follow-up `file_hash`/`file_size` roundtrips
/// are needed and no post-write metadata failure can leave an untracked object behind.
async fn write_png_to_device(
    device: &dyn Device,
    project_id: &str,
    bucket_id: &str,
    file_id: &str,
    png: Vec<u8>,
) -> Result<StoredFile, String> {
    let file_name = format!("{file_id}.png");
    let path = project_bucket_file_path(device, project_id, bucket_id, &file_name);
    let size = png.len() as u64;

    let signature = device
        .write(&path, Body::from(Bytes::from(png)), "image/png")
        .await
        .map_err(|e| format!("Screenshot failed to save: {e}"))?;

    Ok(StoredFile { path, signature, size_original: size, size_actual: size })
}

/// Inserts `app-{project_id}/{bucket_id}` right after `device.root()` in `device.path(file_name)`,
/// matching PHP's `getDevice(APP_STORAGE_UPLOADS . '/app-' . $projectId)` combined with
/// `str_ireplace($device->getRoot(), $device->getRoot() . '/' . $bucket->getId(), $device->getPath($fileName))`.
pub fn project_bucket_file_path(device: &dyn Device, project_id: &str, bucket_id: &str, file_name: &str) -> String {
    let raw_path = device.path(file_name);
    let root = device.root();
    if root.is_empty() {
        return raw_path;
    }
    let replacement = format!("{root}/app-{project_id}/{bucket_id}");
    replace_ascii_case_insensitive(&raw_path, root, &replacement)
}

fn replace_ascii_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_owned();
    }
    let hay_lower = haystack.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(haystack.len() + replacement.len());
    let mut cursor = 0;
    while let Some(pos) = hay_lower[cursor..].find(&needle_lower) {
        let abs = cursor + pos;
        out.push_str(&haystack[cursor..abs]);
        out.push_str(replacement);
        cursor = abs + needle.len();
    }
    out.push_str(&haystack[cursor..]);
    out
}

/// Builds a `utopia-storage` [`Device`] for `root`, mirroring `getDevice()` in `app/init/resources.php`.
pub fn build_device(cfg: &StorageConfig, root: &str) -> Result<Arc<dyn Device>, String> {
    let configured = parse_device_type(&cfg.device);
    let s3_access_key = cfg.s3_access_key.trim();
    let s3_secret = cfg.s3_secret.expose().trim();
    let s3_region = cfg.s3_region.trim();
    let s3_bucket = cfg.s3_bucket.trim();
    let has_s3_config = !s3_access_key.is_empty() && !s3_secret.is_empty() && !s3_bucket.is_empty();

    let connection = if !matches!(configured, DeviceType::S3 | DeviceType::AwsS3) || !has_s3_config {
        cfg.connection.as_ref().map(|s| s.expose().trim()).filter(|s| !s.is_empty())
    } else {
        None
    };

    let (device_type, access_key, access_secret, bucket, region) = if let Some(conn) = connection {
        match Dsn::parse(conn) {
            Ok(dsn) => {
                let dtype = parse_device_type(dsn.scheme());
                let user = dsn.user().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
                let pass = dsn.password().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
                let path = String::from_utf8_lossy(dsn.path()).trim_start_matches('/').to_owned();
                let reg = match dsn.param("region") {
                    Ok(Some(v)) => String::from_utf8_lossy(v).into_owned(),
                    _ => String::new(),
                };
                (dtype, user, pass, path, reg)
            }
            Err(_) => (DeviceType::Local, String::new(), String::new(), String::new(), String::new()),
        }
    } else {
        match configured {
            DeviceType::Local => (DeviceType::Local, String::new(), String::new(), String::new(), String::new()),
            DeviceType::S3 | DeviceType::AwsS3 => {
                (configured, s3_access_key.to_owned(), s3_secret.to_owned(), s3_bucket.to_owned(), s3_region.to_owned())
            }
            DeviceType::DoSpaces if has_s3_config => (
                DeviceType::DoSpaces,
                s3_access_key.to_owned(),
                s3_secret.to_owned(),
                s3_bucket.to_owned(),
                s3_region.to_owned(),
            ),
            DeviceType::DoSpaces => (
                DeviceType::DoSpaces,
                cfg.do_spaces_access_key.trim().to_owned(),
                cfg.do_spaces_secret.expose().trim().to_owned(),
                cfg.do_spaces_bucket.trim().to_owned(),
                cfg.do_spaces_region.trim().to_owned(),
            ),
            DeviceType::Backblaze if has_s3_config => (
                DeviceType::Backblaze,
                s3_access_key.to_owned(),
                s3_secret.to_owned(),
                s3_bucket.to_owned(),
                s3_region.to_owned(),
            ),
            DeviceType::Backblaze => (
                DeviceType::Backblaze,
                cfg.backblaze_access_key.trim().to_owned(),
                cfg.backblaze_secret.expose().trim().to_owned(),
                cfg.backblaze_bucket.trim().to_owned(),
                cfg.backblaze_region.trim().to_owned(),
            ),
            DeviceType::Linode if has_s3_config => (
                DeviceType::Linode,
                s3_access_key.to_owned(),
                s3_secret.to_owned(),
                s3_bucket.to_owned(),
                s3_region.to_owned(),
            ),
            DeviceType::Linode => (
                DeviceType::Linode,
                cfg.linode_access_key.trim().to_owned(),
                cfg.linode_secret.expose().trim().to_owned(),
                cfg.linode_bucket.trim().to_owned(),
                cfg.linode_region.trim().to_owned(),
            ),
            DeviceType::Wasabi if has_s3_config => (
                DeviceType::Wasabi,
                s3_access_key.to_owned(),
                s3_secret.to_owned(),
                s3_bucket.to_owned(),
                s3_region.to_owned(),
            ),
            DeviceType::Wasabi => (
                DeviceType::Wasabi,
                cfg.wasabi_access_key.trim().to_owned(),
                cfg.wasabi_secret.expose().trim().to_owned(),
                cfg.wasabi_bucket.trim().to_owned(),
                cfg.wasabi_region.trim().to_owned(),
            ),
        }
    };

    match device_type {
        DeviceType::Local => Ok(Arc::new(Local::new(root))),
        DeviceType::S3 | DeviceType::AwsS3 => {
            let endpoint = cfg.s3_endpoint.trim();
            if !endpoint.is_empty() {
                let bucket_root = if !bucket.is_empty() {
                    format!("{bucket}/{}", root.trim_start_matches('/'))
                } else {
                    root.trim_start_matches('/').to_owned()
                };
                let bucket_name = bucket.trim_matches('/').split('/').next().unwrap_or("");
                let mut s3 = S3::new(bucket_root, access_key, access_secret, endpoint, region)
                    .map_err(|e| format!("invalid S3 config: {e}"))?;
                if !bucket_name.is_empty() {
                    s3 = s3.with_bucket(bucket_name).map_err(|e| format!("invalid S3 bucket: {e}"))?;
                }
                let path_style = match cfg.s3_path_style.trim() {
                    "enabled" => Some(true),
                    "disabled" => Some(false),
                    _ => None,
                };
                if path_style.is_some() {
                    s3 = s3.with_path_style(path_style).map_err(|e| format!("invalid S3 path_style: {e}"))?;
                }
                Ok(Arc::new(s3))
            } else {
                let s3 = S3::aws(root, access_key, access_secret, bucket, region)
                    .map_err(|e| format!("invalid AWS S3 config: {e}"))?;
                Ok(Arc::new(s3))
            }
        }
        DeviceType::DoSpaces => {
            let s3 = S3::do_spaces(root, access_key, access_secret, bucket, region)
                .map_err(|e| format!("invalid DO Spaces config: {e}"))?;
            Ok(Arc::new(s3))
        }
        DeviceType::Backblaze => {
            let s3 = S3::backblaze(root, access_key, access_secret, bucket, region)
                .map_err(|e| format!("invalid Backblaze config: {e}"))?;
            Ok(Arc::new(s3))
        }
        DeviceType::Linode => {
            let s3 = S3::linode(root, access_key, access_secret, bucket, region)
                .map_err(|e| format!("invalid Linode config: {e}"))?;
            Ok(Arc::new(s3))
        }
        DeviceType::Wasabi => {
            let s3 = S3::wasabi(root, access_key, access_secret, bucket, region)
                .map_err(|e| format!("invalid Wasabi config: {e}"))?;
            Ok(Arc::new(s3))
        }
    }
}

fn parse_device_type(raw: &str) -> DeviceType {
    match raw.trim().to_ascii_lowercase().as_str() {
        "s3" => DeviceType::S3,
        "awss3" => DeviceType::AwsS3,
        "dospaces" => DeviceType::DoSpaces,
        "backblaze" => DeviceType::Backblaze,
        "linode" => DeviceType::Linode,
        "wasabi" => DeviceType::Wasabi,
        _ => DeviceType::Local,
    }
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::*;
    use crate::config::Config;

    #[test]
    fn builds_s3_endpoint_and_dospaces_devices_with_exact_bucket_paths() {
        // Kind / MinIO style: _APP_STORAGE_DEVICE=s3 + _APP_STORAGE_S3_* takes precedence over _APP_CONNECTIONS_STORAGE.
        let cfg = Config::load(&[&Environment::from_iter([
            ("_APP_STORAGE_DEVICE", "s3"),
            ("_APP_STORAGE_S3_ACCESS_KEY", "minioadmin"),
            ("_APP_STORAGE_S3_SECRET", "minioadmin"),
            ("_APP_STORAGE_S3_BUCKET", "storage"),
            ("_APP_STORAGE_S3_REGION", "us-east-1"),
            ("_APP_STORAGE_S3_ENDPOINT", "http://minio:9000"),
            ("_APP_CONNECTIONS_STORAGE", "local://localhost"),
        ])])
        .unwrap();
        let dev = build_device(&cfg.storage, APP_STORAGE_UPLOADS).unwrap();
        assert_eq!(dev.kind(), DeviceType::S3);
        assert_eq!(dev.root(), "storage/storage/uploads");
        let path = project_bucket_file_path(dev.as_ref(), "proj1", "screenshots", "abc123.png");
        assert_eq!(path, "storage/storage/uploads/app-proj1/screenshots/abc123.png");

        // Cloud production style: _APP_CONNECTIONS_STORAGE DSN with dospaces://.
        let prod_cfg = Config::load(&[&Environment::from_iter([(
            "_APP_CONNECTIONS_STORAGE",
            "dospaces://key:secret@digitalocean/cloud-fra1-prod-storage?region=fra1",
        )])])
        .unwrap();
        let prod_dev = build_device(&prod_cfg.storage, APP_STORAGE_UPLOADS).unwrap();
        assert_eq!(prod_dev.kind(), DeviceType::DoSpaces);
        assert_eq!(prod_dev.root(), "/storage/uploads");
        let prod_path = project_bucket_file_path(prod_dev.as_ref(), "proj1", "screenshots", "def456.png");
        assert_eq!(prod_path, "/storage/uploads/app-proj1/screenshots/def456.png");
    }

    #[tokio::test]
    async fn local_device_roundtrips_write_hash_size_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        let dev = Local::new(root);
        let png = b"\x89PNG\r\n\x1a\nhello".to_vec();

        let stored = write_png_to_device(&dev, "proj1", "screenshots", "file1", png.clone()).await.unwrap();
        assert!(stored.path.ends_with("/app-proj1/screenshots/file1.png"), "path={}", stored.path);
        assert!(dev.exists(&stored.path).await.unwrap());
        assert_eq!(stored.size_original, png.len() as u64);
        assert_eq!(stored.size_actual, dev.file_size(&stored.path).await.unwrap());
        assert_eq!(stored.signature, dev.file_hash(&stored.path).await.unwrap());

        assert!(dev.delete(&stored.path, false).await.unwrap());
        assert!(!dev.exists(&stored.path).await.unwrap());
    }
}
