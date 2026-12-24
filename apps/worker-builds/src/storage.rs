//! Where a build's source, output and cache are stored (`Deployments::storage()`).

use std::sync::Arc;

use appwrite_core::storage::Settings;
use utopia_storage::s3::{Client, HttpClient, Retry, RetryStrategy};
use utopia_storage::{Body, Device, DeviceType, Local};

use crate::config::Config;
use crate::jobs::{ArchiveFormat, StoragePlan, cache_key};
use crate::payload::ResourcePayload;

pub const APP_STORAGE_BUILDS: &str = "/storage/builds";
pub const APP_STORAGE_FUNCTIONS: &str = "/storage/functions";
pub const APP_STORAGE_SITES: &str = "/storage/sites";

/// The devices of function and site code, which share one HTTP client.
pub struct Storage {
    settings: Settings,
    client: Arc<dyn Client>,
}

impl Storage {
    /// `settings` are the API's; code may have a connection of its own in them.
    pub fn new(settings: &Settings) -> Result<Self, String> {
        let client = Arc::new(Retry::new(HttpClient::new(), RetryStrategy::default()));
        Ok(Self { settings: settings.code()?, client })
    }

    fn device(&self, folder: &str, project_id: &str) -> Result<Arc<dyn Device>, String> {
        self.settings
            .device(&format!("{folder}/app-{project_id}"), self.client.clone())
            .map_err(|e| format!("Failed configuring the storage device: {e}"))
    }

    /// The device of a resource's sources.
    fn sources(&self, resource: &ResourcePayload, project_id: &str) -> Result<Arc<dyn Device>, String> {
        self.device(if resource.is_site() { APP_STORAGE_SITES } else { APP_STORAGE_FUNCTIONS }, project_id)
    }

    /// Uploads a flat `.tar.gz` source archive to the resource's storage device (`functions` or `sites`)
    /// and returns `(source_path, size_bytes)`.
    pub async fn upload_source(
        &self,
        project_id: &str,
        resource: &ResourcePayload,
        deployment_id: &str,
        tar_gz_bytes: Vec<u8>,
    ) -> Result<(String, u64), String> {
        let device = self.sources(resource, project_id)?;
        let source_path = device.path(&format!("{deployment_id}.gz"));
        let size = tar_gz_bytes.len() as u64;
        device
            .write(&source_path, Body::from(tar_gz_bytes), "application/gzip")
            .await
            .map_err(|e| format!("Failed to store the packed source: {e}"))?;
        Ok((source_path, size))
    }

    /// Computes `buildPath` and the `StoragePlan` for a deployment submission.
    pub async fn plan(
        &self,
        config: &Config,
        project_id: &str,
        resource: &ResourcePayload,
        deployment_id: &str,
        runtime_image: &str,
        remote_source: bool,
    ) -> Result<(String, StoragePlan), String> {
        let builds_device = self.device(APP_STORAGE_BUILDS, project_id)?;
        let artifact = artifact_filename(config)?;
        let build_path = builds_device.path(&format!("{deployment_id}/{artifact}"));
        let ck = cache_key(project_id, &resource.id, runtime_image);
        let cache_path = builds_device.path(&format!("cache/{ck}.sqfs"));

        let source_upload_url = if remote_source && builds_device.kind() != DeviceType::Local {
            let source_path = self.sources(resource, project_id)?.path(&format!("{deployment_id}.gz"));
            Some(self.settings.object_url(&source_path))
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
            let staged_source_path =
                remote_source.then(|| builds_device.path(&format!("{deployment_id}/source.tar.gz")));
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
        let output_url = self.settings.object_url(&build_path);
        let cache_url = self.settings.object_url(&cache_path);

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
