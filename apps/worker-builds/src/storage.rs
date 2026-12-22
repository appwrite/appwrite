//! Storage device factory (`getDevice()` parity) and `Deployments::objectUrl()` / `storage()`
//! planning on top of `utopia-storage`.

use std::sync::Arc;

use utopia_dsn::Dsn;
use utopia_storage::{Body, Device, DeviceType, Local, S3};

use crate::config::Config;
use crate::jobs::{ArchiveFormat, StoragePlan, cache_key};

pub const APP_STORAGE_BUILDS: &str = "/storage/builds";
pub const APP_STORAGE_FUNCTIONS: &str = "/storage/functions";
pub const APP_STORAGE_SITES: &str = "/storage/sites";

/// Builds a `utopia-storage` device rooted at `root`, mirroring `app/init/resources.php::getDevice()`.
pub fn open_device(config: &Config, root: &str) -> Result<Arc<dyn Device>, String> {
    let st = &config.storage;
    let configured = parse_device_type(&st.device);
    let s3_key = st.s3_access_key.expose();
    let s3_secret = st.s3_secret.expose();
    let s3_bucket = st.s3_bucket.as_str();
    let has_s3 = !s3_key.is_empty() && !s3_secret.is_empty() && !s3_bucket.is_empty();

    let connection =
        if !matches!(configured, DeviceType::S3 | DeviceType::AwsS3) || !has_s3 { st.connection.expose() } else { "" };

    let (kind, access_key, access_secret, bucket, region) = if !connection.is_empty() {
        let dsn = Dsn::parse(connection).map_err(|e| format!("Invalid _APP_CONNECTIONS_STORAGE DSN: {e}"))?;
        let kind = parse_device_type(dsn.scheme());
        let user = String::from_utf8_lossy(dsn.user().unwrap_or_default()).into_owned();
        let pass = String::from_utf8_lossy(dsn.password().unwrap_or_default()).into_owned();
        let bucket = String::from_utf8_lossy(dsn.path()).trim_matches('/').to_owned();
        let region =
            dsn.param("region").ok().flatten().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        (kind, user, pass, bucket, region)
    } else if configured == DeviceType::Local {
        (DeviceType::Local, String::new(), String::new(), String::new(), String::new())
    } else if matches!(configured, DeviceType::S3 | DeviceType::AwsS3) || has_s3 {
        (configured, s3_key.to_owned(), s3_secret.to_owned(), s3_bucket.to_owned(), st.s3_region.clone())
    } else {
        match configured {
            DeviceType::DoSpaces => (
                configured,
                st.do_access_key.expose().to_owned(),
                st.do_secret.expose().to_owned(),
                st.do_bucket.clone(),
                st.do_region.clone(),
            ),
            DeviceType::Backblaze => (
                configured,
                st.backblaze_access_key.expose().to_owned(),
                st.backblaze_secret.expose().to_owned(),
                st.backblaze_bucket.clone(),
                st.backblaze_region.clone(),
            ),
            DeviceType::Linode => (
                configured,
                st.linode_access_key.expose().to_owned(),
                st.linode_secret.expose().to_owned(),
                st.linode_bucket.clone(),
                st.linode_region.clone(),
            ),
            DeviceType::Wasabi => (
                configured,
                st.wasabi_access_key.expose().to_owned(),
                st.wasabi_secret.expose().to_owned(),
                st.wasabi_bucket.clone(),
                st.wasabi_region.clone(),
            ),
            _ => (DeviceType::Local, String::new(), String::new(), String::new(), String::new()),
        }
    };

    match kind {
        DeviceType::Local => Ok(Arc::new(Local::new(root))),
        DeviceType::S3 | DeviceType::AwsS3 => {
            if !st.s3_endpoint.is_empty() {
                // Paths on an endpoint carry the bucket, which may itself carry a key prefix
                // (`bucket/prefix`): the bucket is its first segment.
                let root = root.trim_start_matches('/');
                let root = if bucket.is_empty() { root.to_owned() } else { format!("{bucket}/{root}") };
                let name = bucket.trim_matches('/').split('/').next().unwrap_or_default();
                let mut s3 = S3::new(root, access_key, access_secret, &st.s3_endpoint, region)
                    .map_err(|e| format!("Failed configuring S3 device: {e}"))?;
                if !name.is_empty() {
                    s3 = s3.with_bucket(name).map_err(|e| format!("Invalid S3 bucket: {e}"))?;
                }
                let path_style = match st.s3_path_style.as_str() {
                    "enabled" => Some(true),
                    "disabled" => Some(false),
                    _ => None,
                };
                if path_style.is_some() {
                    s3 = s3.with_path_style(path_style).map_err(|e| format!("Invalid S3 path style: {e}"))?;
                }
                Ok(Arc::new(s3))
            } else {
                let s3 = S3::aws(root, access_key, access_secret, &bucket, &region)
                    .map_err(|e| format!("Failed configuring AWS S3 device: {e}"))?;
                Ok(Arc::new(s3))
            }
        }
        DeviceType::DoSpaces => {
            let s3 = S3::do_spaces(root, access_key, access_secret, &bucket, &region)
                .map_err(|e| format!("Failed configuring DO Spaces device: {e}"))?;
            Ok(Arc::new(s3))
        }
        DeviceType::Backblaze => {
            let s3 = S3::backblaze(root, access_key, access_secret, &bucket, &region)
                .map_err(|e| format!("Failed configuring Backblaze device: {e}"))?;
            Ok(Arc::new(s3))
        }
        DeviceType::Linode => {
            let s3 = S3::linode(root, access_key, access_secret, &bucket, &region)
                .map_err(|e| format!("Failed configuring Linode device: {e}"))?;
            Ok(Arc::new(s3))
        }
        DeviceType::Wasabi => {
            let s3 = S3::wasabi(root, access_key, access_secret, &bucket, &region)
                .map_err(|e| format!("Failed configuring Wasabi device: {e}"))?;
            Ok(Arc::new(s3))
        }
    }
}

/// Maps a device path to its `s3://bucket/key` URL matching `Deployments::objectUrl()`.
pub fn object_url(config: &Config, device: &dyn Device, path: &str) -> String {
    let st = &config.storage;
    let kind = device.kind();
    let configured = parse_device_type(&st.device);
    let has_s3 = !st.s3_access_key.expose().is_empty() && !st.s3_secret.expose().is_empty() && !st.s3_bucket.is_empty();
    let conn = st.connection.expose();
    let uses_s3 = has_s3 && (conn.is_empty() || matches!(configured, DeviceType::S3 | DeviceType::AwsS3));

    let bucket: String = if uses_s3 && matches!(kind, DeviceType::S3 | DeviceType::AwsS3) && !st.s3_endpoint.is_empty()
    {
        String::new()
    } else if !uses_s3 && !conn.is_empty() {
        Dsn::parse(conn)
            .ok()
            .map(|d| String::from_utf8_lossy(d.path()).trim_matches('/').to_owned())
            .unwrap_or_default()
    } else if uses_s3 {
        st.s3_bucket.clone()
    } else {
        match kind {
            DeviceType::DoSpaces => st.do_bucket.clone(),
            DeviceType::Backblaze => st.backblaze_bucket.clone(),
            DeviceType::Linode => st.linode_bucket.clone(),
            DeviceType::Wasabi => st.wasabi_bucket.clone(),
            DeviceType::S3 | DeviceType::AwsS3 | DeviceType::Local => String::new(),
        }
    };

    let joined = if bucket.is_empty() { path.to_owned() } else { format!("/{bucket}{path}") };
    format!("s3://{}", joined.trim_start_matches('/'))
}

/// Artifact filename for the active configuration.
pub fn artifact_filename(config: &Config) -> Result<String, String> {
    if config.is_cloud() {
        let fmt = ArchiveFormat::parse(config.build_format.as_deref().unwrap_or("squashfs"))?;
        Ok(fmt.artifact_name().to_owned())
    } else {
        Ok(match config.build_compression.as_str() {
            "none" => "code.tar".to_owned(),
            "squashfs" => "code.sqfs".to_owned(),
            _ => "code.tar.gz".to_owned(),
        })
    }
}

/// Uploads a flat `.tar.gz` source archive to the resource's storage device (`functions` or `sites`)
/// and returns `(source_path, size_bytes)`.
pub async fn upload_source_archive(
    config: &Config,
    project_id: &str,
    resource_collection: &str,
    deployment_id: &str,
    tar_gz_bytes: Vec<u8>,
) -> Result<(String, u64), String> {
    let base = if resource_collection == "sites" { APP_STORAGE_SITES } else { APP_STORAGE_FUNCTIONS };
    let device = open_device(config, &format!("{base}/app-{project_id}"))?;
    let source_path = device.path(&format!("{deployment_id}.gz"));
    let size = tar_gz_bytes.len() as u64;
    device
        .write(&source_path, Body::from(tar_gz_bytes), "application/gzip")
        .await
        .map_err(|e| format!("Failed to store the packed source: {e}"))?;
    Ok((source_path, size))
}

/// Computes `buildPath` and the `StoragePlan` for a deployment submission.
pub async fn plan_build_storage(
    config: &Config,
    project_id: &str,
    resource_collection: &str,
    resource_id: &str,
    deployment_id: &str,
    runtime_image: &str,
    remote_source: bool,
) -> Result<(String, StoragePlan), String> {
    let builds_device = open_device(config, &format!("{APP_STORAGE_BUILDS}/app-{project_id}"))?;
    let artifact = artifact_filename(config)?;
    let build_path = builds_device.path(&format!("{deployment_id}/{artifact}"));
    let ck = cache_key(project_id, resource_id, runtime_image);
    let cache_path = builds_device.path(&format!("cache/{ck}.sqfs"));

    let source_upload_url = if remote_source && builds_device.kind() != DeviceType::Local {
        let base = if resource_collection == "sites" { APP_STORAGE_SITES } else { APP_STORAGE_FUNCTIONS };
        let src_device = open_device(config, &format!("{base}/app-{project_id}"))?;
        if src_device.kind() == DeviceType::Local {
            None
        } else {
            let src_path = src_device.path(&format!("{deployment_id}.gz"));
            Some(object_url(config, src_device.as_ref(), &src_path))
        }
    } else {
        None
    };

    if builds_device.kind() == DeviceType::Local {
        let output_dir = format!("{APP_STORAGE_BUILDS}/app-{project_id}/{deployment_id}");
        let cache_dir = std::path::Path::new(&cache_path)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{APP_STORAGE_BUILDS}/app-{project_id}/cache"));
        if let Some(local) = builds_device.as_any().downcast_ref::<Local>() {
            local.create_directory(&output_dir).await;
            local.create_directory(&cache_dir).await;
        }
        let staged_source_path = remote_source.then(|| builds_device.path(&format!("{deployment_id}/source.tar.gz")));
        return Ok((
            build_path,
            StoragePlan::LocalVolume {
                volume: config.builds_volume.clone(),
                compression: config.build_compression.clone(),
                project_id: project_id.to_owned(),
                deployment_id: deployment_id.to_owned(),
                output_dir,
                cache_dir,
                cache_path,
                staged_source_path,
            },
        ));
    }

    let cache_exists = builds_device.exists(&cache_path).await.unwrap_or(false);
    let output_url = object_url(config, builds_device.as_ref(), &build_path);
    let cache_url = object_url(config, builds_device.as_ref(), &cache_path);

    let plan = if config.is_cloud() {
        let format = ArchiveFormat::parse(config.build_format.as_deref().unwrap_or("squashfs"))?;
        StoragePlan::CloudS3 { format, cache_key: ck, output_url, cache_url, cache_exists, source_upload_url }
    } else {
        StoragePlan::CeS3 {
            compression: config.build_compression.clone(),
            artifact_name: artifact,
            cache_key: ck,
            output_url,
            cache_url,
            cache_exists,
            source_upload_url,
        }
    };

    Ok((build_path, plan))
}

fn parse_device_type(raw: &str) -> DeviceType {
    match raw.to_ascii_lowercase().as_str() {
        "s3" => DeviceType::S3,
        "aws-s3" | "awss3" => DeviceType::AwsS3,
        "do-spaces" | "dospaces" => DeviceType::DoSpaces,
        "backblaze" => DeviceType::Backblaze,
        "linode" => DeviceType::Linode,
        "wasabi" => DeviceType::Wasabi,
        _ => DeviceType::Local,
    }
}
