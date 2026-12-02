//! `_APP_RUST_FILTERS_PATH`: an image that installs server-ce elsewhere
//! (Cloud's, under `vendor/appwrite/server-ce`) gives the filters PHP's
//! signatures there, so document cache keys match its PHP's. Its own test
//! binary: the path is read once per process.

use std::sync::Arc;

use appwrite_core::database::filters;
use utopia_database::Database;

const CLOUD: &str = "/usr/src/code/vendor/appwrite/server-ce/app/init/database/filters.php";

/// Recorded from Cloud's layout with real PHP (utopia-php/database 10.3.9):
/// `Database::getCacheKeys('users', 'u1')` on a database named `appwrite`
/// under namespace `_1`, with server-ce's `filters.php` loaded from
/// [`CLOUD`].
#[utopia_async::test]
async fn cache_keys_match_cloud_php() {
    // SAFETY: set before anything reads the environment, in a process of
    // this one test.
    unsafe { std::env::set_var("_APP_RUST_FILTERS_PATH", CLOUD) };
    assert_eq!(filters::filters_php(), CLOUD);
    filters::register();
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
    let db = Database::new(Arc::new(utopia_database::adapter::memory::Memory::new()), cache);
    db.set_database("appwrite");
    db.set_namespace("_1");
    let (_, _, key) = db.cache_keys("users", Some("u1"), &[]).await.unwrap();
    assert_eq!(key, "default-cache-:appwrite:_1::collection:users:u1:587e11645fcb649a8d29190efb96709a");
}
