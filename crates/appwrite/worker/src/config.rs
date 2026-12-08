//! What every worker is configured with, and how a worker loads its own configuration.

use utopia_config::{Environment, Errors, File, Secret, Yaml};

/// The settings every worker shares. A worker nests it in its own configuration with `#[config]`.
#[derive(utopia_config::Config, Debug, Clone)]
pub struct Config {
    /// Where the workers' metrics are exported. Without it they are not.
    #[key(env = "_APP_TELEMETRY_ENDPOINT_METRICS", path = "telemetry.metrics")]
    pub metrics: Option<String>,
    /// The pod, the metrics' `service.instance.id` and Sentry's fallback `server_name`.
    #[key(env = "HOSTNAME")]
    pub hostname: Option<String>,
    /// The spans' `region`.
    #[key(env = "_APP_REGION", path = "region")]
    pub region: Option<String>,
    /// The metrics' `service.namespace`: `cloud` on Appwrite Cloud, `self-hosted` otherwise.
    #[key(env = "_APP_EDITION", path = "edition", default = "self-hosted")]
    pub edition: String,
    /// Sentry DSN in Appwrite's `sentry://PROJECT_ID:KEY@HOST/` format. Without it, errors go to stdout only.
    #[key(env = "_APP_LOGGING_CONFIG", path = "logging.config")]
    pub logging: Option<Secret<String>>,
    /// Appwrite environment (`production`, `staging`, `development`), mapped to Sentry's `environment`.
    #[key(env = "_APP_ENV", path = "env", default = "development")]
    pub environment: String,
    /// Release version tagged on Sentry events.
    #[key(env = "_APP_VERSION", path = "version", default = "UNKNOWN")]
    pub version: String,
    /// Server name tagged on Sentry events; falls back to `HOSTNAME`.
    #[key(env = "_APP_LOGGING_SERVICE_IDENTIFIER", path = "logging.service_identifier")]
    pub service_identifier: Option<String>,
}

/// A worker's configuration: the environment, over the YAML file named as the first argument,
/// if any. A value that is not valid, or a file that cannot be read, is an error that lists
/// every problem.
pub fn load<T: utopia_config::Config>() -> Result<T, Errors> {
    let environment = Environment::new();
    match std::env::args_os().nth(1) {
        Some(path) => T::load(&[&File::new(path, Yaml), &environment]),
        None => T::load(&[&environment]),
    }
}

#[cfg(test)]
mod tests {
    use utopia_config::{Config as _, Environment};

    use super::Config;

    #[test]
    fn the_edition_is_self_hosted_unless_the_environment_names_one() {
        let config = Config::load(&[&Environment::from_iter([("", ""); 0])]).unwrap();
        assert_eq!(config.edition, "self-hosted");

        let config = Config::load(&[&Environment::from_iter([("_APP_EDITION", "cloud")])]).unwrap();
        assert_eq!(config.edition, "cloud");
    }
}
