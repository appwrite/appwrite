//! The package manager caches of builds, one for each resource and image (`Deployments::cachePath()`).
use appwrite_core::platform::ActionContext;
use appwrite_core::storage::{self, Code};
use sha2::{Digest, Sha256};

/// `$this->deleteStaleBuildCache()`: a resource that moved from the image `stale` to another one
/// leaves the cache of the old one behind. Best effort: a cache that stays costs storage only.
pub async fn delete(context: &ActionContext<'_>, resource_id: &str, stale: &str) {
    let project = &context.project().id;
    let key = hex::encode(Sha256::digest(format!("{project}:{resource_id}:{stale}")));
    let deleted = match storage::code(Code::Builds, project) {
        Ok(device) => device.delete(&device.path(&format!("cache/{}.sqfs", &key[..48])), false).await,
        Err(error) => Err(error),
    };
    if let Err(error) = deleted {
        tracing::warn!(resource = resource_id, %error, "a stale build cache stays");
    }
}
