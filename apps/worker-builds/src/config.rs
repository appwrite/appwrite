//! Configuration for `worker-builds`, matching the PHP workers' environment variables.

use utopia_config::Secret;
use utopia_validators::{Range, Text};

/// All configuration `worker-builds` reads from environment variables (or optional YAML).
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Config {
    #[config]
    pub queue: Queue,
    #[config]
    pub usage_queue: UsageQueue,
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

    /// Controls `http` vs `https` in VCS comment preview/QR URLs.
    #[key(env = "_APP_OPTIONS_FORCE_HTTPS", path = "force_https", default = "disabled")]
    pub force_https: String,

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
}

/// The `v1-builds` queue this worker consumes.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Queue {
    #[key(env = ["_APP_BUILDS_QUEUE_NAME", "_APP_QUEUE_NAME"], path = "queue.name", Text::new(256), default = "v1-builds")]
    pub name: String,
    #[key(env = ["_APP_CONNECTIONS_QUEUE_BUILDS", "_APP_CONNECTIONS_QUEUE"], path = "queue.dsn", default = "redis://redis:6379")]
    pub dsn: Secret<String>,
}

/// The `v1-stats-usage` queue this worker publishes failed build usage to.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct UsageQueue {
    #[key(env = "_APP_STATS_USAGE_QUEUE_NAME", path = "usage_queue.name", Text::new(256), default = "v1-stats-usage")]
    pub name: String,
    #[key(env = ["_APP_CONNECTIONS_QUEUE_USAGE", "_APP_CONNECTIONS_QUEUE"], path = "usage_queue.dsn", default = "redis://redis:6379")]
    pub dsn: Secret<String>,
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
}
