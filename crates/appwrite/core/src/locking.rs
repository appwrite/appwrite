//! Appwrite's lock policy (`src/Appwrite/Locking/Lock.php`) on top of
//! `utopia_lock::Distributed`: a Redis outage never blocks a request (the
//! section runs without the lock), and `_APP_LOCKING_ENABLED=disabled` turns
//! locking off. Telemetry counters and error reports of the PHP class are
//! not emitted yet.

use std::future::Future;
use std::time::Duration;

use utopia_cache::redis::aio::ConnectionManager;
use utopia_lock::{Distributed, Error, Lock, Wait};

use crate::resend::Resend;

/// TTL of a lease taken by [`Locking::try_with_key`].
const SKIP_TTL_SECONDS: i64 = 5;

#[derive(Clone)]
pub struct Locking {
    connection: ConnectionManager,
    enabled: bool,
}

impl Locking {
    pub fn new(connection: ConnectionManager) -> Self {
        let enabled = utopia_system::env_or("_APP_LOCKING_ENABLED", "enabled") != "disabled";
        Self { connection, enabled }
    }

    /// The `lock` pool's Redis, for what PHP keeps there besides leases
    /// (`Appwrite\Storage\Uploads`).
    pub fn redis(&self) -> &ConnectionManager {
        &self.connection
    }

    /// [`Locking::redis`] for a lease that a request fails without: the first one after an outage
    /// is taken on a new connection.
    pub fn leases(&self) -> Resend {
        Resend::new(self.connection.clone())
    }

    /// `Lock::tryWithKey`: runs `section` when the lock on `key` is free,
    /// without waiting. Returns `None` when another holder has it. A Redis
    /// failure runs `section` unlocked.
    pub async fn try_with_key<F, T>(&self, key: &str, section: F) -> Option<T>
    where
        F: Future<Output = T> + Send,
        T: Send,
    {
        if !self.enabled {
            return Some(section.await);
        }
        let lock = Distributed::new(self.leases(), key, SKIP_TTL_SECONDS);
        match lock.acquire(Wait::None).await {
            Ok(true) => {
                let result = section.await;
                if let Err(e) = lock.release().await {
                    tracing::warn!(key, error = %e, "lock release_error");
                }
                Some(result)
            }
            Ok(false) => None,
            Err(e @ Error::Redis(_)) => {
                tracing::warn!(key, error = %e, "lock backend_error");
                Some(section.await)
            }
            Err(e) => {
                tracing::warn!(key, error = %e, "lock error");
                Some(section.await)
            }
        }
    }
    /// `Locks::using`: runs `section` under the lease `key`, kept for `ttl` seconds at most, once
    /// it is free. `None` when it is still held after `wait`. Unlike the locks above, a Redis
    /// failure is an error, and `_APP_LOCKING_ENABLED` does not turn it off.
    pub async fn with_key<F, T>(&self, key: &str, ttl: i64, wait: Duration, section: F) -> crate::Result<Option<T>>
    where
        F: Future<Output = T> + Send,
        T: Send,
    {
        match Distributed::new(self.connection.clone(), key, ttl).with_lock(Wait::For(wait), section).await {
            Ok(result) => Ok(Some(result)),
            Err(Error::Contention(_)) => Ok(None),
            Err(error) => Err(crate::Error::internal(error.to_string())),
        }
    }
}
