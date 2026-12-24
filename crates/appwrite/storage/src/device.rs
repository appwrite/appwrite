//! The device a project's files are stored on: the `deviceForFiles`
//! resource (`app/init/resources/request.php`), `getDevice(APP_STORAGE_UPLOADS
//! . '/app-' . $project->getId())` of `app/init/resources.php`.
//!
//! The settings ([`Settings`]) are read once. Every S3-compatible device
//! shares one HTTP client, so its connections are kept alive across requests;
//! PHP builds a client per device.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

pub use appwrite_core::storage::{Credentials, Settings};
use utopia_storage::Device;
use utopia_storage::s3::{Client, HttpClient, Retry, RetryStrategy};
use utopia_system::env;

/// `APP_STORAGE_UPLOADS`.
pub const UPLOADS: &str = "/storage/uploads";

/// The settings and the shared S3 client, made on first use.
fn shared() -> &'static (Settings, Arc<dyn Client>) {
    static SHARED: OnceLock<(Settings, Arc<dyn Client>)> = OnceLock::new();
    SHARED.get_or_init(|| {
        let client: Arc<dyn Client> = Arc::new(Retry::new(HttpClient::new(), RetryStrategy::default()));
        (Settings::from_env(), client)
    })
}

/// `deviceForFiles` of project `project_id`.
pub fn files(project_id: &str) -> utopia_storage::Result<Arc<dyn Device>> {
    let (settings, client) = shared();
    let base = env("_APP_RUST_STORAGE_UPLOADS").filter(|root| !root.is_empty());
    let base = base.as_deref().unwrap_or(UPLOADS);
    settings.device(&format!("{base}/app-{project_id}"), client.clone())
}

/// `APP_STORAGE_CACHE`: the response cache's root, on its device as on the filesystem.
pub const CACHE: &str = "/storage/cache";

/// Short-timeout S3 client for the response cache (`cacheClient` in `app/init/resources.php`),
/// so a paused or unreachable cache device turns into a fast miss and falls back to the filesystem.
fn cache_client() -> &'static Arc<dyn Client> {
    static CLIENT: OnceLock<Arc<dyn Client>> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Arc::new(Retry::new(HttpClient::new().with_timeout(Duration::from_secs(1)), RetryStrategy::new(1, 0.05, 0.05)))
    })
}

/// The device of the response cache's entries of project `project_id`, `getDevice(APP_STORAGE_CACHE
/// . '/app-' . $project->getId(), $connection)` with `_APP_CONNECTIONS_STORAGE_CACHE`: `None`
/// when that is unset, so the entries stay on the filesystem. The connection is authoritative,
/// whatever `_APP_STORAGE_DEVICE` says.
pub fn cache(project_id: &str) -> Option<utopia_storage::Result<Arc<dyn Device>>> {
    static CONNECTION: OnceLock<String> = OnceLock::new();
    let connection = CONNECTION.get_or_init(|| env("_APP_CONNECTIONS_STORAGE_CACHE").unwrap_or_default());
    if connection.is_empty() {
        return None;
    }
    let (settings, _) = shared();
    Some(settings.connected(connection).device(&format!("{CACHE}/app-{project_id}"), cache_client().clone()))
}
