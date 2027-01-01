//! The metrics the workers export.

use std::sync::Arc;
use std::time::Duration;

use opentelemetry::KeyValue;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use utopia_span::Failure;
use utopia_telemetry::{NoTelemetry, OpenTelemetry, OtlpExporter, Telemetry};

use crate::Config;

/// How often the recorded metrics are exported.
const INTERVAL: Duration = Duration::from_secs(60);

/// The meter provider the workers' libraries record into, exporting as the PHP workers'
/// telemetry does (`app/worker.php`): OTLP over HTTP once a minute, as `service` in the
/// namespace of the edition (`_APP_EDITION`). Without an endpoint in `config` nothing is
/// installed and the metrics are no-ops.
///
/// Called outside the async runtime: the exporter runs its own. Shutting the provider down
/// exports what was recorded since the last export.
pub fn meters(config: &Config, service: &'static str) -> Result<Option<SdkMeterProvider>, Failure> {
    let Some(endpoint) = config.metrics.as_deref() else {
        return Ok(None);
    };
    let exporter = OtlpExporter::new(endpoint).map_err(|error| Failure::from_error(&error))?;
    let meters = SdkMeterProvider::builder()
        .with_resource(resource(config, service))
        .with_reader(PeriodicReader::builder(exporter).with_interval(INTERVAL).build())
        .build();
    opentelemetry::global::set_meter_provider(meters.clone());
    Ok(Some(meters))
}

/// Uses the worker's provider for explicit Appwrite metrics as well as global instruments.
pub fn telemetry(provider: Option<&SdkMeterProvider>) -> Arc<dyn Telemetry> {
    match provider {
        Some(provider) => Arc::new(OpenTelemetry::from_provider(provider.clone())),
        None => Arc::new(NoTelemetry),
    }
}

/// What the metrics of `service` are exported as.
fn resource(config: &Config, service: &'static str) -> Resource {
    let mut resource = Resource::builder_empty()
        .with_service_name(service)
        .with_attribute(KeyValue::new("service.namespace", config.edition.clone()));
    if let Some(host) = config.hostname.clone() {
        resource = resource.with_attribute(KeyValue::new("service.instance.id", host));
    }
    resource.build()
}

#[cfg(test)]
mod tests {
    use opentelemetry::{Key, Value};
    use utopia_config::{Config as _, Environment};

    use super::{meters, resource};
    use crate::Config;

    #[test]
    fn metrics_are_named_by_service_edition_and_host() {
        let config =
            Config::load(&[&Environment::from_iter([("_APP_EDITION", "cloud"), ("HOSTNAME", "worker-mails-abc")])])
                .unwrap();

        let resource = resource(&config, "mails");
        let get = |key: &'static str| resource.get(&Key::from_static_str(key));
        assert_eq!(get("service.name"), Some(Value::from("mails")));
        assert_eq!(get("service.namespace"), Some(Value::from("cloud")));
        assert_eq!(get("service.instance.id"), Some(Value::from("worker-mails-abc")));
    }

    #[test]
    fn nothing_is_installed_without_an_endpoint_and_a_bad_one_fails() {
        let config = Config::load(&[&Environment::from_iter([("", ""); 0])]).unwrap();
        assert!(meters(&config, "mails").unwrap().is_none());

        let config =
            Config::load(&[&Environment::from_iter([("_APP_TELEMETRY_ENDPOINT_METRICS", "not a url")])]).unwrap();
        assert!(meters(&config, "mails").is_err());
    }
}
