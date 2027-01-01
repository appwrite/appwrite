use std::borrow::Cow;

use appwrite_core::config::Config as PlatformConfig;
use utopia_config::Secret;
use utopia_dsn::list;

#[derive(Debug, Clone, utopia_config::Config)]
pub struct Config {
    #[config]
    pub worker: appwrite_worker::Config,
    #[key(env = "_APP_JOBS_QUEUE_NAME", path = "queue.name")]
    pub queue_name: Option<String>,
    #[key(env = "_APP_QUEUE_NAME")]
    pub deployed_queue_name: Option<String>,
    #[key(env = "_APP_CONNECTIONS_QUEUE_JOBS", path = "queue.connection")]
    pub queue_override: Option<Secret<String>>,
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "queue.connections")]
    pub queue_connections: Option<Secret<String>>,
    #[key(env = "_APP_WORKER_MAX_COROUTINES", path = "queue.concurrency", default = 8)]
    pub concurrency: usize,
    #[key(env = "_APP_WORKER_PREFETCH", path = "queue.prefetch")]
    pub prefetch: Option<usize>,
    #[key(env = "_APP_WORKER_MAX_IN_FLIGHT", path = "queue.max_in_flight")]
    pub max_in_flight: Option<usize>,
    #[key(env = "_APP_WORKER_SHUTDOWN_TIMEOUT_JOBS", path = "queue.shutdown_timeout", default = 30.0)]
    pub shutdown_timeout: f64,
}

impl Config {
    pub fn queue(&self) -> &str {
        self.queue_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .or_else(|| self.deployed_queue_name.as_deref().filter(|name| !name.is_empty()))
            .unwrap_or("v1-jobs")
    }

    pub fn dsn(&self, platform: &PlatformConfig) -> Result<Cow<'_, str>, &'static str> {
        let selection =
            self.queue_override.as_ref().map(Secret::expose).map(String::as_str).filter(|value| !value.is_empty());
        if let Some(dsn) = selection.and_then(standalone) {
            return Ok(Cow::Borrowed(dsn));
        }
        let connections = self.queue_connections.as_ref().map(Secret::expose).map(String::as_str).unwrap_or_default();
        if let Some(dsn) = standalone(connections) {
            return Ok(Cow::Borrowed(dsn));
        }
        if let Some(name) = selection {
            return list::find(connections, name)
                .map(Cow::Borrowed)
                .ok_or("The named jobs queue connection is missing");
        }
        let dsn = list::named(connections, "queue");
        if !dsn.is_empty() {
            return Ok(Cow::Borrowed(dsn));
        }
        Ok(Cow::Owned(platform.redis.queue.url()))
    }
}

fn standalone(value: &str) -> Option<&str> {
    let mut entries = list::entries(value);
    let dsn = list::unnamed(entries.next()?);
    let (scheme, address) = dsn.split_once("://")?;
    (entries.next().is_none() && matches!(scheme, "redis" | "rediss" | "nats" | "tls") && !address.is_empty())
        .then_some(dsn)
}
