//! The storage devices the worker reads sources from and writes renditions to, as `getDevice()`
//! in `app/init/resources.php` picks them.

use std::sync::Arc;

use utopia_dsn::Dsn;
use utopia_storage::{Device, DeviceType, Local, S3};

use crate::config::Storage as StorageConfig;

/// `APP_STORAGE_UPLOADS`: files uploaded to a project's buckets.
pub const UPLOADS: &str = "/storage/uploads";

/// `APP_STORAGE_VIDEOS`: renditions, captions and thumbnail timelines.
pub const VIDEOS: &str = "/storage/videos";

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

    fn device(environment: &[(&'static str, &'static str)]) -> Arc<dyn Device> {
        let config = Config::load(&[&Environment::from_iter(environment.iter().copied())]).unwrap();
        build_device(&config.storage, &format!("{VIDEOS}/app-p1")).unwrap()
    }

    #[test]
    fn a_project_has_its_own_root_on_every_device() {
        assert_eq!(device(&[]).kind(), DeviceType::Local);
        assert_eq!(device(&[]).root(), "/storage/videos/app-p1");

        let spaces = device(&[("_APP_CONNECTIONS_STORAGE", "dospaces://key:secret@digitalocean/videos?region=fra1")]);
        assert_eq!(spaces.kind(), DeviceType::DoSpaces);
        assert_eq!(spaces.path("v1"), "/storage/videos/app-p1/v1");

        let minio = device(&[
            ("_APP_STORAGE_DEVICE", "s3"),
            ("_APP_STORAGE_S3_ACCESS_KEY", "minio"),
            ("_APP_STORAGE_S3_SECRET", "minio"),
            ("_APP_STORAGE_S3_BUCKET", "storage"),
            ("_APP_STORAGE_S3_REGION", "us-east-1"),
            ("_APP_STORAGE_S3_ENDPOINT", "http://minio:9000"),
        ]);
        assert_eq!(minio.root(), "storage/storage/videos/app-p1");
    }
}
