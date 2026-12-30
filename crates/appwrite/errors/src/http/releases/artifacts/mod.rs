//! The source maps of a release, kept on the errors device (`_APP_CONNECTIONS_STORAGE_ERRORS`).
use appwrite_core::database::documents::Attributes;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Database, Document};
use utopia_storage::Device;

use crate::model::ARTIFACTS;

pub mod create;
pub mod delete;
pub mod get;
pub mod list;

async fn find(db: &Database, release: &str, id: &str) -> Result<Document> {
    let artifact = db.get_document(ARTIFACTS, id, Vec::new(), false).await?;
    if artifact.is_empty() || artifact.string("releaseId").as_deref() != Some(release) {
        return Err(Error::new(ErrorType::ErrorsArtifactNotFound));
    }
    Ok(artifact)
}

/// Where the file `file` of a release's artifact is kept.
pub fn path(device: &dyn Device, release: &str, file: &str) -> String {
    device.path(&format!("{release}/{file}"))
}
