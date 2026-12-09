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

/// Production storage adapter backed by `utopia-storage`.
#[derive(Debug, Clone)]
pub struct UtopiaScreenshotStorage {
    config: StorageConfig,
}

impl UtopiaScreenshotStorage {
    pub fn new(config: StorageConfig) -> Self {
        Self { config }
    }

    fn device_for_project(&self, project_id: &str) -> Result<Arc<dyn Device>, String> {
        let root = uploads_root(project_id);
        build_device(&self.config, &root)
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
        let device = self.device_for_project(project_id)?;
        write_png_to_device(device.as_ref(), bucket_id, file_id, png).await
    }

    async fn delete_if_exists(&self, project_id: &str, path: &str) -> Result<bool, String> {
        let device = self.device_for_project(project_id)?;
        let deleted = device.delete(path, false).await.map_err(|e| e.to_string())?;
        if deleted {
            return Ok(true);
        }
        let still_exists = device.exists(path).await.map_err(|e| e.to_string())?;
        Ok(!still_exists)
    }
}

/// Writes `png` to `device` and reads its hash + actual size, deleting the uploaded object if a
/// subsequent metadata call fails so retries never leave an unindexed orphan behind.
async fn write_png_to_device(
    device: &dyn Device,
    bucket_id: &str,
    file_id: &str,
    png: Vec<u8>,
) -> Result<StoredFile, String> {
    let file_name = format!("{file_id}.png");
    let path = bucket_file_path(device, bucket_id, &file_name);
    let size_original = png.len() as u64;

    device
        .write(&path, Body::from(Bytes::from(png)), "image/png")
        .await
        .map_err(|e| format!("Screenshot failed to save: {e}"))?;

    let signature = match device.file_hash(&path).await {
        Ok(hash) => hash,
        Err(e) => {
            let _ = device.delete(&path, false).await;
            return Err(format!("Failed to read screenshot hash: {e}"));
        }
    };
    let size_actual = match device.file_size(&path).await {
        Ok(size) => size,
        Err(e) => {
            let _ = device.delete(&path, false).await;
            return Err(format!("Failed to read screenshot size: {e}"));
        }
    };

    Ok(StoredFile { path, signature, size_original, size_actual })
}

/// `APP_STORAGE_UPLOADS . '/app-' . $projectId`.
pub fn uploads_root(project_id: &str) -> String {
    format!("{APP_STORAGE_UPLOADS}/app-{project_id}")
}

/// Inserts `bucket_id` right after `device.root()` in `device.path(file_name)`, matching PHP's
/// `str_ireplace($device->getRoot(), $device->getRoot() . '/' . $bucket->getId(), $device->getPath($fileName))`.
pub fn bucket_file_path(device: &dyn Device, bucket_id: &str, file_name: &str) -> String {
    let raw_path = device.path(file_name);
    let root = device.root();
    if root.is_empty() {
        return raw_path;
    }
    let replacement = format!("{root}/{bucket_id}");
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
        let dev = build_device(&cfg.storage, "/storage/uploads/app-proj1").unwrap();
        assert_eq!(dev.kind(), DeviceType::S3);
        assert_eq!(dev.root(), "storage/storage/uploads/app-proj1");
        let path = bucket_file_path(dev.as_ref(), "screenshots", "abc123.png");
        assert!(path.starts_with("storage/storage/uploads/app-proj1/screenshots/"), "path={path}");
        assert!(path.ends_with("abc123.png"), "path={path}");

        // Cloud production style: _APP_CONNECTIONS_STORAGE DSN with dospaces://.
        let prod_cfg = Config::load(&[&Environment::from_iter([(
            "_APP_CONNECTIONS_STORAGE",
            "dospaces://key:secret@digitalocean/cloud-fra1-prod-storage?region=fra1",
        )])])
        .unwrap();
        let prod_dev = build_device(&prod_cfg.storage, "/storage/uploads/app-proj1").unwrap();
        assert_eq!(prod_dev.kind(), DeviceType::DoSpaces);
        assert_eq!(prod_dev.root(), "/storage/uploads/app-proj1");
        let prod_path = bucket_file_path(prod_dev.as_ref(), "screenshots", "def456.png");
        assert!(prod_path.starts_with("/storage/uploads/app-proj1/screenshots/"), "prod_path={prod_path}");
    }

    #[tokio::test]
    async fn local_device_roundtrips_write_hash_size_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_str().unwrap();
        let dev = Local::new(root);
        let path = bucket_file_path(&dev, "screenshots", "file1.png");
        let png = b"\x89PNG\r\n\x1a\nhello".to_vec();

        dev.write(&path, Body::from(Bytes::from(png.clone())), "image/png").await.unwrap();
        assert!(dev.exists(&path).await.unwrap());
        assert_eq!(dev.file_size(&path).await.unwrap(), png.len() as u64);
        let hash = dev.file_hash(&path).await.unwrap();
        assert_eq!(hash.len(), 32);

        assert!(dev.delete(&path, false).await.unwrap());
        assert!(!dev.exists(&path).await.unwrap());
    }

    #[tokio::test]
    async fn write_png_cleans_up_object_when_metadata_read_fails() {
        use std::any::Any;
        use time::OffsetDateTime;
        use utopia_storage::{Error as StorageError, FileInfo, FileList, Metadata, Result as StorageResult};

        struct FailHashDevice(Local);

        #[async_trait]
        impl Device for FailHashDevice {
            fn kind(&self) -> DeviceType {
                self.0.kind()
            }
            fn root(&self) -> &str {
                self.0.root()
            }
            fn path(&self, filename: &str) -> String {
                self.0.path(filename)
            }
            async fn prepare(&self, p: &str, ct: &str, c: i64, m: &mut Metadata) -> StorageResult<()> {
                self.0.prepare(p, ct, c, m).await
            }
            async fn upload_chunk(&self, d: Body, p: &str, ch: i64, cs: i64, m: &mut Metadata) -> StorageResult<i64> {
                self.0.upload_chunk(d, p, ch, cs, m).await
            }
            async fn finalize(&self, p: &str, cs: i64, m: &mut Metadata) -> StorageResult<bool> {
                self.0.finalize(p, cs, m).await
            }
            async fn abort(&self, p: &str, u: &str) -> StorageResult<bool> {
                self.0.abort(p, u).await
            }
            async fn read(
                &self,
                p: &str,
                o: u64,
                l: Option<u64>,
                e: Option<&str>,
                ms: Option<OffsetDateTime>,
            ) -> StorageResult<Body> {
                self.0.read(p, o, l, e, ms).await
            }
            async fn write(&self, p: &str, d: Body, ct: &str) -> StorageResult<String> {
                self.0.write(p, d, ct).await
            }
            async fn create(&self, p: &str, d: Body, ct: &str) -> StorageResult<String> {
                self.0.create(p, d, ct).await
            }
            async fn replace(&self, p: &str, d: Body, e: &str, ct: &str) -> StorageResult<String> {
                self.0.replace(p, d, e, ct).await
            }
            async fn copy(&self, s: &str, t: &str, to: Option<&dyn Device>, cs: i64) -> StorageResult<bool> {
                self.0.copy(s, t, to, cs).await
            }
            async fn move_file(&self, s: &str, t: &str) -> StorageResult<bool> {
                self.0.move_file(s, t).await
            }
            async fn delete(&self, p: &str, r: bool) -> StorageResult<bool> {
                self.0.delete(p, r).await
            }
            async fn delete_path(&self, p: &str) -> StorageResult<bool> {
                self.0.delete_path(p).await
            }
            async fn exists(&self, p: &str) -> StorageResult<bool> {
                self.0.exists(p).await
            }
            async fn list_files(&self, p: &str, m: i64, c: Option<&str>) -> StorageResult<FileList> {
                self.0.list_files(p, m, c).await
            }
            async fn file_info(&self, p: &str) -> StorageResult<FileInfo> {
                self.0.file_info(p).await
            }
            async fn file_size(&self, p: &str) -> StorageResult<u64> {
                self.0.file_size(p).await
            }
            async fn file_mime_type(&self, p: &str) -> StorageResult<String> {
                self.0.file_mime_type(p).await
            }
            async fn file_hash(&self, _p: &str) -> StorageResult<String> {
                Err(StorageError::NotFound { message: "simulated hash failure".into(), code: 404 })
            }
            fn as_any(&self) -> &dyn Any {
                self
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let dev = FailHashDevice(Local::new(dir.path().to_str().unwrap()));
        let expected_path = bucket_file_path(&dev, "screenshots", "orphan.png");

        let err = write_png_to_device(&dev, "screenshots", "orphan", b"png-bytes".to_vec()).await.unwrap_err();
        assert!(err.contains("Failed to read screenshot hash"), "err={err}");
        // File written before file_hash failed must have been deleted so no orphan remains.
        assert!(!dev.exists(&expected_path).await.unwrap());
    }
}
