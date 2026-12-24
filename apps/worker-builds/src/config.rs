//! Configuration for `worker-builds`, matching the PHP workers' environment variables.

use appwrite_core::config::Config as CoreConfig;
use utopia_config::Secret;
use utopia_validators::{Range, Text};

/// All configuration `worker-builds` reads from environment variables (or optional YAML).
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Config {
    #[config]
    pub queue: Queue,
    #[config]
    pub redis: Redis,
    #[config]
    pub jobs: Jobs,
    #[config]
    pub storage: Storage,
    #[config]
    pub vcs: Vcs,

    /// Default build timeout in seconds when `BuildMessage.timeout` is absent.
    #[key(env = "_APP_COMPUTE_BUILD_TIMEOUT", path = "build.timeout", Range::new(1, 86400), default = 900)]
    pub build_timeout: i64,

    /// Sidecar archive format (`squashfs`, `erofs`, or `tar`) when S3 sidecar mode is active.
    #[key(env = "_APP_COMPUTE_BUILD_FORMAT", path = "build.format")]
    pub build_format: Option<String>,

    /// CE build compression (`gzip`, `squashfs`, `none`, or `skip` for sidecar packing).
    #[key(env = "_APP_COMPUTE_BUILD_COMPRESSION", path = "build.compression", default = "gzip")]
    pub build_compression: String,

    /// Node File Trace flag passed to `build.sh`.
    #[key(env = "_APP_OPEN_RUNTIMES_NFT", path = "build.nft", default = "enabled")]
    pub open_runtimes_nft: String,

    /// Docker volume name for CE local-storage builds.
    #[key(env = "_APP_BUILDS_VOLUME", path = "build.volume", default = "appwrite-builds")]
    pub builds_volume: String,

    /// Maximum concurrent builds processed by this pod (mirrors `_APP_WORKER_MAX_COROUTINES`).
    #[key(env = "_APP_WORKER_MAX_COROUTINES", path = "worker.concurrency", Range::new(1, 1024), default = 30)]
    pub max_concurrency: i64,

    /// Controls `http` vs `https` in VCS comment links. As in PHP, only `disabled` means `http`.
    #[key(env = "_APP_OPTIONS_FORCE_HTTPS", path = "force_https", default = "")]
    pub force_https: String,

    /// Whether the router serving preview domains forces HTTPS.
    #[key(env = "_APP_OPTIONS_ROUTER_FORCE_HTTPS", path = "router_force_https", default = "disabled")]
    pub router_force_https: String,

    /// Platform database namespace ([`Config::core`] has the default).
    #[key(env = "_APP_DATABASE_PLATFORM_NAMESPACE", path = "database.platform_namespace")]
    pub platform_namespace: Option<String>,

    /// Database cache key prefix ([`Config::core`] has the default).
    #[key(env = "_APP_CACHE_NAMESPACE", path = "cache.namespace")]
    pub cache_namespace: Option<String>,

    /// OTLP HTTP metrics endpoint. Without it metrics are not exported.
    #[key(env = "_APP_TELEMETRY_ENDPOINT_METRICS", path = "telemetry.metrics")]
    pub metrics: Option<String>,

    /// Pod hostname for `service.instance.id`.
    #[key(env = "HOSTNAME")]
    pub hostname: Option<String>,

    /// Region tag attached to spans.
    #[key(env = "_APP_REGION", path = "region")]
    pub region: Option<String>,

    /// Edition (`cloud` or `self-hosted`). On `cloud`, S3 sidecar packing (`skip` compression +
    /// `ArchiveArtifact` + `npm_config_audit=false`) is used.
    #[key(env = "_APP_EDITION", path = "edition", default = "self-hosted")]
    pub edition: String,
}

impl Config {
    pub fn is_cloud(&self) -> bool {
        self.edition.eq_ignore_ascii_case("cloud")
    }

    pub fn protocol(&self) -> &'static str {
        if self.force_https == "disabled" { "http" } else { "https" }
    }

    /// The scheme of a preview domain (`GitAction::previewUrl()`): the router serves it, so it is
    /// HTTPS when either the API or the router forces HTTPS.
    pub fn preview_protocol(&self) -> &'static str {
        if self.router_force_https == "enabled" { "https" } else { self.protocol() }
    }

    pub fn builds_queue_dsn(&self) -> String {
        self.queue_dsn(self.queue.dsn.as_ref())
    }

    pub fn usage_queue_dsn(&self) -> String {
        self.queue_dsn(self.queue.usage_dsn.as_ref())
    }

    /// A queue's own DSN, else the shared broker it names (`queue` by default), else Redis.
    fn queue_dsn(&self, own: Option<&Secret<String>>) -> String {
        let own = own.map_or("", |dsn| utopia_dsn::list::unnamed(dsn.expose()));
        if own.contains("://") {
            return own.to_owned();
        }
        let name = if own.is_empty() { "queue" } else { own };
        match self.queue.fallback.as_ref().map_or("", |list| utopia_dsn::list::named(list.expose(), name)) {
            "" => {
                let encode = |s: &str| php_std::encoding::rawurlencode(s.as_bytes());
                let Redis { host, port, user, pass } = &self.redis;
                match (user.as_str(), pass.expose().as_str()) {
                    ("", "") => format!("redis://{host}:{port}"),
                    (user, pass) => format!("redis://{}:{}@{host}:{port}", encode(user), encode(pass)),
                }
            }
            dsn => dsn.to_owned(),
        }
    }

    /// The configuration of the databases, cache and queues shared with the API.
    ///
    /// Cloud's PHP hard-codes some of it: the platform tables' namespace, the cache prefix, and
    /// cache keys that carry the host of a database's DSN instead of its pool's name. A worker that
    /// differs reads no platform tables and leaves PHP serving the documents it changed from cache.
    pub fn core(&self) -> CoreConfig {
        let mut core = CoreConfig::from_env();
        if self.is_cloud() {
            let or = |value: &Option<String>, default: &str| {
                value.clone().filter(|v| !v.is_empty() && v != "0").unwrap_or_else(|| default.to_owned())
            };
            core.platform_namespace = or(&self.platform_namespace, "console15x");
            core.cache_namespace = or(&self.cache_namespace, "v2:");
            core.connection_hostnames = true;
            core.filters_path = "/usr/src/code/vendor/appwrite/server-ce/app/init/database/filters.php".to_owned();
        }
        core
    }
}

/// The queue this worker consumes, the one it publishes failed builds' usage to, and their brokers.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Queue {
    #[key(env = ["_APP_BUILDS_QUEUE_NAME", "_APP_QUEUE_NAME"], path = "queue.name", Text::new(256), default = "v1-builds")]
    pub name: String,
    #[key(env = "_APP_STATS_USAGE_QUEUE_NAME", path = "queue.stats_usage", Text::new(256), default = "v1-stats-usage")]
    pub usage_name: String,
    /// The broker of `name`: a DSN, or the name of an `_APP_CONNECTIONS_QUEUE` entry.
    #[key(env = "_APP_CONNECTIONS_QUEUE_BUILDS", path = "queue.dsn")]
    pub dsn: Option<Secret<String>>,
    /// The broker of `usage_name`, given as `dsn` is.
    #[key(env = "_APP_CONNECTIONS_QUEUE_STATS_USAGE", path = "queue.stats_usage_dsn")]
    pub usage_dsn: Option<Secret<String>>,
    /// Shared brokers, as `name=dsn` entries.
    #[key(env = "_APP_CONNECTIONS_QUEUE", path = "connections.queue")]
    pub fallback: Option<Secret<String>>,
}

/// The Redis server of queues without a broker of their own.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Redis {
    #[key(env = "_APP_REDIS_HOST", path = "redis.host", default = "redis")]
    pub host: String,
    #[key(env = "_APP_REDIS_PORT", path = "redis.port", Range::new(1, 65535), default = 6379)]
    pub port: i64,
    #[key(env = "_APP_REDIS_USER", path = "redis.user", default = "")]
    pub user: String,
    #[key(env = "_APP_REDIS_PASS", default = "")]
    pub pass: Secret<String>,
}

/// OpenRuntimes jobs-service connection & callback settings.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Jobs {
    #[key(env = "_APP_JOBS_HOST", path = "jobs.host", default = "")]
    pub host: String,
    #[key(env = "_APP_JOBS_SECRET", path = "jobs.secret", default = "")]
    pub secret: Secret<String>,
    /// Internal Appwrite API base URL reached by the build sidecar & callbacks.
    #[key(env = "_APP_JOBS_ENDPOINT", path = "jobs.endpoint")]
    pub endpoint: Option<String>,
}

/// Storage configuration matching `getDevice()` and `Deployments::objectUrl()`.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Storage {
    #[key(env = "_APP_STORAGE_DEVICE", path = "storage.device", default = "local")]
    pub device: String,
    #[key(env = "_APP_CONNECTIONS_STORAGE", path = "storage.dsn", default = "")]
    pub connection: Secret<String>,
    /// The device of function and site code, sources and builds alike, when it has one of its own.
    #[key(env = "_APP_CONNECTIONS_STORAGE_CODE", path = "storage.code_dsn", default = "")]
    pub code_connection: Secret<String>,
    /// Where code is also looked up while it moves to another bucket. This worker only writes, and a
    /// build is given one bucket, so it is checked but never opened.
    #[key(env = "_APP_CONNECTIONS_STORAGE_CODE_FALLBACK", path = "storage.code_fallback_dsn", default = "")]
    pub code_fallback: Secret<String>,
    #[key(env = "_APP_STORAGE_S3_ACCESS_KEY", path = "storage.s3.access_key", default = "")]
    pub s3_access_key: Secret<String>,
    #[key(env = "_APP_STORAGE_S3_SECRET", path = "storage.s3.secret", default = "")]
    pub s3_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_S3_REGION", path = "storage.s3.region", default = "us-east-1")]
    pub s3_region: String,
    #[key(env = "_APP_STORAGE_S3_BUCKET", path = "storage.s3.bucket", default = "")]
    pub s3_bucket: String,
    #[key(env = "_APP_STORAGE_S3_ENDPOINT", path = "storage.s3.endpoint", default = "")]
    pub s3_endpoint: String,
    /// `enabled` or `disabled`; anything else infers it from the endpoint and bucket.
    #[key(env = "_APP_STORAGE_S3_PATH_STYLE", path = "storage.s3.path_style", default = "")]
    pub s3_path_style: String,
    #[key(env = "_APP_STORAGE_DO_SPACES_ACCESS_KEY", default = "")]
    pub do_access_key: Secret<String>,
    #[key(env = "_APP_STORAGE_DO_SPACES_SECRET", default = "")]
    pub do_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_DO_SPACES_REGION", default = "")]
    pub do_region: String,
    #[key(env = "_APP_STORAGE_DO_SPACES_BUCKET", default = "")]
    pub do_bucket: String,
    #[key(env = "_APP_STORAGE_BACKBLAZE_ACCESS_KEY", default = "")]
    pub backblaze_access_key: Secret<String>,
    #[key(env = "_APP_STORAGE_BACKBLAZE_SECRET", default = "")]
    pub backblaze_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_BACKBLAZE_REGION", default = "")]
    pub backblaze_region: String,
    #[key(env = "_APP_STORAGE_BACKBLAZE_BUCKET", default = "")]
    pub backblaze_bucket: String,
    #[key(env = "_APP_STORAGE_LINODE_ACCESS_KEY", default = "")]
    pub linode_access_key: Secret<String>,
    #[key(env = "_APP_STORAGE_LINODE_SECRET", default = "")]
    pub linode_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_LINODE_REGION", default = "")]
    pub linode_region: String,
    #[key(env = "_APP_STORAGE_LINODE_BUCKET", default = "")]
    pub linode_bucket: String,
    #[key(env = "_APP_STORAGE_WASABI_ACCESS_KEY", default = "")]
    pub wasabi_access_key: Secret<String>,
    #[key(env = "_APP_STORAGE_WASABI_SECRET", default = "")]
    pub wasabi_secret: Secret<String>,
    #[key(env = "_APP_STORAGE_WASABI_REGION", default = "")]
    pub wasabi_region: String,
    #[key(env = "_APP_STORAGE_WASABI_BUCKET", default = "")]
    pub wasabi_bucket: String,
}

/// VCS provider credentials matching `app/config/vcs.php`.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Vcs {
    #[key(env = "_APP_VCS_GITHUB_APP_ID", default = "")]
    pub github_app_id: String,
    #[key(env = "_APP_VCS_GITHUB_PRIVATE_KEY", default = "")]
    pub github_private_key: Secret<String>,
    #[key(env = "_APP_VCS_GITLAB_ENDPOINT", default = "https://gitlab.com")]
    pub gitlab_endpoint: String,
    #[key(env = "_APP_VCS_GITEA_ENDPOINT", default = "")]
    pub gitea_endpoint: String,
    #[key(env = "_APP_VCS_ORIGIN_CLIENT_ID", default = "")]
    pub origin_client_id: String,
    #[key(env = "_APP_VCS_ORIGIN_PRIVATE_KEY", default = "")]
    pub origin_private_key: Secret<String>,
    #[key(env = "_APP_VCS_ENTIRE_PLUGIN", default = "")]
    pub entire_plugin: String,
    #[key(env = "_APP_VCS_ENTIRE_PRIVATE_KEY", default = "")]
    pub entire_private_key: Secret<String>,
    #[key(env = "_APP_VCS_ENTIRE_ISSUER", default = "")]
    pub entire_issuer: String,
    /// The jurisdiction to authenticate with.
    #[key(env = "_APP_VCS_ENTIRE_ENDPOINT", default = "")]
    pub entire_endpoint: String,
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::*;

    #[test]
    fn cloud_opens_the_databases_and_cache_its_php_does() {
        let core = Config::load(&[&Environment::from_iter([("_APP_EDITION", "cloud")])]).unwrap().core();
        assert_eq!((core.platform_namespace.as_str(), core.cache_namespace.as_str()), ("console15x", "v2:"));
        assert!(core.connection_hostnames);

        let core = Config::load(&[&Environment::from_iter([("_APP_EDITION", "self-hosted")])]).unwrap().core();
        assert_eq!((core.platform_namespace.as_str(), core.cache_namespace.as_str()), ("_console", ""));
        assert!(!core.connection_hostnames);
    }

    #[test]
    fn each_queue_reaches_the_broker_php_uses_for_it() {
        let dsns = |vars: &[(&str, &str)]| {
            let config = Config::load(&[&Environment::from_iter(vars.iter().copied())]).unwrap();
            (config.builds_queue_dsn(), config.usage_queue_dsn())
        };
        let redis = "redis://redis:6379".to_owned();
        assert_eq!(dsns(&[]), (redis.clone(), redis));

        let redis = "redis://:p%40ss@cache.internal:6380".to_owned();
        assert_eq!(
            dsns(&[("_APP_REDIS_HOST", "cache.internal"), ("_APP_REDIS_PORT", "6380"), ("_APP_REDIS_PASS", "p@ss")]),
            (redis.clone(), redis)
        );

        let shared = ("_APP_CONNECTIONS_QUEUE", "queue=nats://nats:4222?backoff=30,120,usage=nats://usage:4222");
        assert_eq!(
            dsns(&[shared, ("_APP_CONNECTIONS_QUEUE_BUILDS", "nats://builds:4222?ackWait=600&backoff=600,1800")]),
            ("nats://builds:4222?ackWait=600&backoff=600,1800".into(), "nats://nats:4222?backoff=30,120".into())
        );
        assert_eq!(
            dsns(&[shared, ("_APP_CONNECTIONS_QUEUE_STATS_USAGE", "usage")]),
            ("nats://nats:4222?backoff=30,120".into(), "nats://usage:4222".into())
        );
    }

    #[test]
    fn previews_are_https_unless_neither_the_api_nor_the_router_forces_it() {
        for (api, router, expected) in [
            (None, None, "https"),
            (Some("enabled"), None, "https"),
            (Some("disabled"), None, "http"),
            (Some("disabled"), Some("enabled"), "https"),
        ] {
            let vars = [("_APP_OPTIONS_FORCE_HTTPS", api), ("_APP_OPTIONS_ROUTER_FORCE_HTTPS", router)];
            let env = Environment::from_iter(vars.into_iter().filter_map(|(k, v)| Some((k, v?))));
            assert_eq!(Config::load(&[&env]).unwrap().preview_protocol(), expected, "{api:?} {router:?}");
        }
    }
}
