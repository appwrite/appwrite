use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use appwrite_compute::artifacts::Artifact;
use appwrite_core::database::documents::Attributes;
use appwrite_core::device::{self, Code};
use appwrite_core::{Error, Result};
use utopia_database::Document;
use utopia_span::Span;
use utopia_storage::{Device, DeviceType};

use crate::state::{self, resource_type};

pub struct Storage {
    pub builds: Arc<dyn Device>,
    pub source: Arc<dyn Device>,
}

impl Storage {
    pub fn new(project: &str, deployment: &Document) -> Result<Self> {
        let kind = if resource_type(deployment) == "sites" { Code::Sites } else { Code::Functions };
        Ok(Self {
            builds: device::code(Code::Builds, project).map_err(storage_error)?,
            source: device::code(kind, project).map_err(storage_error)?,
        })
    }

    pub fn source_path(&self, deployment: &str) -> String {
        self.source.path(&format!("{deployment}.gz"))
    }

    pub async fn wait(&self, path: &str) -> Result<bool> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if Artifact::open(self.builds.clone(), path).await?.is_some() {
                return Ok(true);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(false);
            }
            tokio::time::sleep(remaining.min(Duration::from_millis(250))).await;
        }
    }

    pub async fn delete_directory(builds: &dyn Device, deployment_id: &str) -> Result<()> {
        if builds.kind() == DeviceType::Local {
            let directory = builds.path(deployment_id);
            match tokio::fs::symlink_metadata(&directory).await {
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
                Err(error) => return Err(storage_error(error)),
                Ok(_) => {}
            }
            if !canonical(&directory).await {
                return Err(Error::internal("Cannot delete the build directory of a deleted deployment."));
            }
        }
        if !builds.delete_path(deployment_id).await.map_err(storage_error)? {
            return Err(Error::internal("Failed to delete the build directory of a deleted deployment."));
        }
        Ok(())
    }

    pub async fn staged_source(&self, deployment: &Document, span: &Span) -> Option<String> {
        let size = state::size(deployment, "sourceSize");
        if self.builds.kind() != DeviceType::Local || size <= 0 {
            return None;
        }
        let path = self.builds.path(&format!("{}/source.tar.gz", deployment.id()));
        match tokio::fs::symlink_metadata(&path).await {
            Err(error) if error.kind() == ErrorKind::NotFound => return None,
            Err(error) => {
                span.set("source.error", error.to_string());
                return None;
            }
            Ok(_) => {}
        }
        let source = self.write_staged(deployment, &path, size as u64).await;
        if let Some(directory) = Path::new(&path).parent().and_then(Path::to_str)
            && canonical(directory).await
            && let Err(error) = self.builds.delete(&path, false).await
        {
            span.set("source.error", error.to_string());
        }
        match source {
            Ok(path) => path,
            Err(error) => {
                span.set("source.error", error.to_string());
                None
            }
        }
    }

    async fn write_staged(&self, deployment: &Document, path: &str, size: u64) -> Result<Option<String>> {
        if !deployment.string_or_empty("sourcePath").is_empty() {
            return Err(Error::internal("Staged source refused"));
        }
        let artifact = Artifact::open(self.builds.clone(), path).await?.filter(|file| file.size() == size);
        let Some(body) = artifact.and_then(Artifact::local_body) else {
            return Err(Error::internal("Staged source refused"));
        };
        let source = self.source_path(deployment.id());
        self.source.write(&source, body, "application/gzip").await.map_err(storage_error)?;
        Ok(Some(source))
    }
}

async fn canonical(path: &str) -> bool {
    tokio::fs::canonicalize(path).await.is_ok_and(|real| real == Path::new(path))
}

pub fn storage_error(error: impl std::fmt::Display) -> Error {
    Error::internal(error.to_string())
}
