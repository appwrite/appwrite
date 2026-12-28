//! [`OpenTelemetry`]: the OpenTelemetry SDK's meter provider, exporting OTLP over HTTP.

mod exporter;
mod proto;

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use opentelemetry::metrics::{Meter, MeterProvider as _};
use opentelemetry::{InstrumentationScope, KeyValue};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::exporter::PushMetricExporter;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};

pub use exporter::OtlpExporter;

use crate::{
    Attributes, BoxFuture, Callback, Counter, Gauge, Histogram, Number, ObservableGauge, Observe, Record, Telemetry,
    UpDownCounter, Value,
};

/// The PHP SDK's default explicit-bucket boundaries.
const DEFAULT_BOUNDARIES: [f64; 10] = [0.0, 5.0, 10.0, 25.0, 50.0, 75.0, 100.0, 250.0, 500.0, 1000.0];

const SCHEMA_URL: &str = "https://opentelemetry.io/schemas/1.32.0";

const SCOPE: &str = "cloud";

/// How often what was recorded is exported.
pub const EXPORT_INTERVAL: Duration = Duration::from_secs(60);

/// Instruments on an [`SdkMeterProvider`] whose periodic reader exports every
/// [`EXPORT_INTERVAL`], under a resource of `service.namespace`, `service.name` and
/// `service.instance.id`.
///
/// ```
/// use utopia_telemetry::{OpenTelemetry, Telemetry, Value};
///
/// let telemetry = OpenTelemetry::new("http://collector:4318/v1/metrics", "edge", "edge-databases", "instance")?;
/// telemetry.counter("http.requests", Some("{request}"), None).add(1, &[("route", Value::from("/v1/health"))]);
/// # Ok::<(), utopia_telemetry::Error>(())
/// ```
///
/// ```php
/// use Utopia\Telemetry\Adapter\OpenTelemetry;
///
/// $telemetry = new OpenTelemetry('http://collector:4318/v1/metrics', 'edge', 'edge-databases', 'instance');
/// $telemetry->createCounter('http.requests', '{request}')->add(1, ['route' => '/v1/health']);
/// ```
///
/// PHP: `Utopia\Telemetry\Adapter\OpenTelemetry`.
#[derive(Clone)]
pub struct OpenTelemetry {
    inner: Arc<Inner>,
}

struct Inner {
    provider: SdkMeterProvider,
    meter: Meter,
    /// Runs the async gauge callbacks, which may need its I/O, from the reader's thread.
    runtime: Option<utopia_async::Handle>,
    instruments: Mutex<Vec<(Kind, String, Instrument)>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Counter,
    UpDownCounter,
    Histogram,
    Gauge,
    ObservableGauge,
}

#[derive(Clone)]
enum Instrument {
    Counter(Counter),
    UpDownCounter(UpDownCounter),
    Histogram(Histogram),
    Gauge(Gauge),
    ObservableGauge(ObservableGauge),
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn key_value(key: &str, value: &Value<'_>) -> KeyValue {
    let key = key.to_owned();
    match value {
        Value::Str(s) => KeyValue::new(key, s.to_string()),
        Value::Int(i) => KeyValue::new(key, *i),
        Value::Float(f) => KeyValue::new(key, *f),
        Value::Bool(b) => KeyValue::new(key, *b),
    }
}

fn key_values(attributes: Attributes<'_>) -> Vec<KeyValue> {
    attributes.iter().map(|(k, v)| key_value(k, v)).collect()
}

struct Sum(opentelemetry::metrics::Counter<f64>);
struct UpDown(opentelemetry::metrics::UpDownCounter<f64>);
struct Distribution(opentelemetry::metrics::Histogram<f64>);
struct LastValue(opentelemetry::metrics::Gauge<f64>);

impl Record for Sum {
    fn record(&self, value: Number, attributes: Attributes<'_>) {
        self.0.add(value.as_f64(), &key_values(attributes));
    }
}

impl Record for UpDown {
    fn record(&self, value: Number, attributes: Attributes<'_>) {
        self.0.add(value.as_f64(), &key_values(attributes));
    }
}

impl Record for Distribution {
    fn record(&self, value: Number, attributes: Attributes<'_>) {
        self.0.record(value.as_f64(), &key_values(attributes));
    }
}

impl Record for LastValue {
    fn record(&self, value: Number, attributes: Attributes<'_>) {
        self.0.record(value.as_f64(), &key_values(attributes));
    }
}

/// One SDK observable gauge per name; every callback added reports into it.
struct Observed {
    callbacks: Arc<Mutex<Vec<Callback>>>,
    _gauge: opentelemetry::metrics::ObservableGauge<f64>,
}

impl Observe for Observed {
    fn observe(&self, callback: Callback) {
        lock(&self.callbacks).push(callback);
    }
}

impl OpenTelemetry {
    /// Exports to the OTLP/HTTP `endpoint` (`http://collector:4318/v1/metrics`).
    ///
    /// Fails with [`crate::Error::InvalidArgument`] when the endpoint is not a URL.
    ///
    /// PHP: `new OpenTelemetry($endpoint, $serviceNamespace, $serviceName, $serviceInstanceId)`.
    pub fn new(
        endpoint: &str,
        service_namespace: &str,
        service_name: &str,
        service_instance_id: &str,
    ) -> Result<Self, crate::Error> {
        let exporter = OtlpExporter::new(endpoint)?;
        Ok(Self::with_exporter(exporter, service_namespace, service_name, service_instance_id))
    }

    /// Exports through `exporter`.
    pub fn with_exporter(
        exporter: impl PushMetricExporter,
        service_namespace: &str,
        service_name: &str,
        service_instance_id: &str,
    ) -> Self {
        let resource = Resource::builder_empty()
            .with_schema_url(
                [
                    KeyValue::new("service.namespace", service_namespace.to_owned()),
                    KeyValue::new("service.name", service_name.to_owned()),
                    KeyValue::new("service.instance.id", service_instance_id.to_owned()),
                ],
                SCHEMA_URL,
            )
            .build();
        let provider = SdkMeterProvider::builder()
            .with_resource(resource)
            .with_reader(PeriodicReader::builder(exporter).with_interval(EXPORT_INTERVAL).build())
            .build();
        Self::from_provider(provider)
    }

    /// Shares an existing meter provider and its readers. The caller that owns
    /// the provider remains responsible for installing it and shutting it down.
    pub fn from_provider(provider: SdkMeterProvider) -> Self {
        let meter = provider.meter_with_scope(InstrumentationScope::builder(SCOPE).build());
        OpenTelemetry {
            inner: Arc::new(Inner {
                provider,
                meter,
                runtime: utopia_async::Handle::current(),
                instruments: Mutex::new(Vec::new()),
            }),
        }
    }

    /// Makes this the process's meter provider, so libraries that record into the global one
    /// export here too. Instruments a library made earlier stay where they were.
    pub fn install(&self) {
        opentelemetry::global::set_meter_provider(self.inner.provider.clone());
    }

    /// Exports what is left and stops the reader. Returns whether the export succeeded.
    pub fn shutdown(&self) -> bool {
        self.inner.provider.shutdown().is_ok()
    }

    fn instrument(&self, kind: Kind, name: &str, create: impl FnOnce(&Meter) -> Instrument) -> Instrument {
        let mut instruments = lock(&self.inner.instruments);
        if let Some((_, _, i)) = instruments.iter().find(|(k, n, _)| *k == kind && n == name) {
            return i.clone();
        }
        let instrument = create(&self.inner.meter);
        instruments.push((kind, name.to_owned(), instrument.clone()));
        instrument
    }
}

/// Runs `future` from the reader's thread, on `runtime` when there is one.
fn wait<T>(runtime: Option<&utopia_async::Handle>, future: BoxFuture<'static, T>) -> T {
    match runtime {
        Some(runtime) => runtime.block_on(future),
        None => futures_executor::block_on(future),
    }
}

macro_rules! described {
    ($builder:expr, $unit:expr, $description:expr) => {{
        let mut builder = $builder;
        if let Some(unit) = $unit.filter(|u: &&str| !u.is_empty()) {
            builder = builder.with_unit(unit.to_owned());
        }
        if let Some(description) = $description.filter(|d: &&str| !d.is_empty()) {
            builder = builder.with_description(description.to_owned());
        }
        builder
    }};
}

impl Telemetry for OpenTelemetry {
    fn counter(&self, name: &str, unit: Option<&str>, description: Option<&str>) -> Counter {
        let created = self.instrument(Kind::Counter, name, |meter| {
            let counter = described!(meter.f64_counter(name.to_owned()), unit, description).build();
            Instrument::Counter(Counter::new(Arc::new(Sum(counter))))
        });
        match created {
            Instrument::Counter(c) => c,
            _ => unreachable!("instruments are cached by kind"),
        }
    }

    fn up_down_counter(&self, name: &str, unit: Option<&str>, description: Option<&str>) -> UpDownCounter {
        let created = self.instrument(Kind::UpDownCounter, name, |meter| {
            let counter = described!(meter.f64_up_down_counter(name.to_owned()), unit, description).build();
            Instrument::UpDownCounter(UpDownCounter::new(Arc::new(UpDown(counter))))
        });
        match created {
            Instrument::UpDownCounter(c) => c,
            _ => unreachable!("instruments are cached by kind"),
        }
    }

    fn histogram(
        &self,
        name: &str,
        unit: Option<&str>,
        description: Option<&str>,
        boundaries: Option<&[f64]>,
    ) -> Histogram {
        let created = self.instrument(Kind::Histogram, name, |meter| {
            let boundaries = boundaries.map_or_else(|| DEFAULT_BOUNDARIES.to_vec(), <[f64]>::to_vec);
            let histogram =
                described!(meter.f64_histogram(name.to_owned()), unit, description).with_boundaries(boundaries).build();
            Instrument::Histogram(Histogram::new(Arc::new(Distribution(histogram))))
        });
        match created {
            Instrument::Histogram(h) => h,
            _ => unreachable!("instruments are cached by kind"),
        }
    }

    fn gauge(&self, name: &str, unit: Option<&str>, description: Option<&str>) -> Gauge {
        let created = self.instrument(Kind::Gauge, name, |meter| {
            let gauge = described!(meter.f64_gauge(name.to_owned()), unit, description).build();
            Instrument::Gauge(Gauge::new(Arc::new(LastValue(gauge))))
        });
        match created {
            Instrument::Gauge(g) => g,
            _ => unreachable!("instruments are cached by kind"),
        }
    }

    fn observable_gauge(&self, name: &str, unit: Option<&str>, description: Option<&str>) -> ObservableGauge {
        let runtime = self.inner.runtime.clone();
        let created = self.instrument(Kind::ObservableGauge, name, |meter| {
            let callbacks: Arc<Mutex<Vec<Callback>>> = Arc::default();
            let reported = callbacks.clone();
            let gauge = described!(meter.f64_observable_gauge(name.to_owned()), unit, description)
                .with_callback(move |observer| {
                    let callbacks: Vec<Callback> = lock(&reported).clone();
                    for callback in callbacks {
                        for observation in wait(runtime.as_ref(), callback()) {
                            let attributes: Vec<KeyValue> =
                                observation.attributes.iter().map(|(k, v)| key_value(k, v)).collect();
                            observer.observe(observation.value.as_f64(), &attributes);
                        }
                    }
                })
                .build();
            Instrument::ObservableGauge(ObservableGauge::new(Arc::new(Observed { callbacks, _gauge: gauge })))
        });
        match created {
            Instrument::ObservableGauge(g) => g,
            _ => unreachable!("instruments are cached by kind"),
        }
    }

    /// Exports now. Returns whether the export succeeded.
    fn collect(&self) -> BoxFuture<'_, bool> {
        let provider = self.inner.provider.clone();
        Box::pin(async move {
            if utopia_async::Handle::current().is_some() {
                utopia_async::spawn_blocking(move || provider.force_flush().is_ok()).await.unwrap_or(false)
            } else {
                provider.force_flush().is_ok()
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use opentelemetry_sdk::metrics::data::{AggregatedMetrics, Metric, MetricData, ResourceMetrics};
    use opentelemetry_sdk::metrics::{InMemoryMetricExporter, Temporality};

    use super::*;
    use crate::Observation;

    fn telemetry() -> (OpenTelemetry, InMemoryMetricExporter) {
        let exporter = InMemoryMetricExporter::default();
        (OpenTelemetry::with_exporter(exporter.clone(), "edge", "edge-databases", "instance"), exporter)
    }

    fn exported(telemetry: &OpenTelemetry, exporter: &InMemoryMetricExporter) -> Vec<ResourceMetrics> {
        assert!(futures_executor::block_on(telemetry.collect()));
        exporter.get_finished_metrics().unwrap()
    }

    fn metric<'a>(exported: &'a [ResourceMetrics], name: &str) -> &'a Metric {
        exported
            .iter()
            .flat_map(|r| r.scope_metrics())
            .flat_map(|s| s.metrics())
            .find(|m| m.name() == name)
            .unwrap_or_else(|| panic!("{name} was not exported"))
    }

    #[test]
    fn exports_under_the_service_s_resource_and_php_s_scope() {
        let (telemetry, exporter) = telemetry();
        telemetry.counter("http.requests", Some("{request}"), None).add(2, &[("route", Value::from("/v1/health"))]);
        let exported = exported(&telemetry, &exporter);
        let resource = exported[0].resource();
        for (key, value) in
            [("service.namespace", "edge"), ("service.name", "edge-databases"), ("service.instance.id", "instance")]
        {
            let found = resource.get(&opentelemetry::Key::from_static_str(key)).map(|v| v.to_string());
            assert_eq!(found.as_deref(), Some(value));
        }
        assert_eq!(exported[0].scope_metrics().next().unwrap().scope().name(), "cloud");
        let counter = metric(&exported, "http.requests");
        assert_eq!(counter.unit(), "{request}");
        let AggregatedMetrics::F64(MetricData::Sum(sum)) = counter.data() else { panic!("not a sum") };
        assert!(sum.is_monotonic());
        assert_eq!(sum.temporality(), Temporality::Cumulative);
        assert_eq!(sum.data_points().next().unwrap().value(), 2.0);
    }

    #[test]
    fn a_histogram_without_boundaries_takes_php_s_default() {
        let (telemetry, exporter) = telemetry();
        telemetry.histogram("latency", Some("ms"), None, None).record(7, &[]);
        let exported = exported(&telemetry, &exporter);
        let AggregatedMetrics::F64(MetricData::Histogram(histogram)) = metric(&exported, "latency").data() else {
            panic!("not a histogram")
        };
        let point = histogram.data_points().next().unwrap();
        assert_eq!(point.bounds().collect::<Vec<_>>(), DEFAULT_BOUNDARIES.to_vec());
        assert_eq!(point.count(), 1);
    }

    #[test]
    fn one_instrument_per_name_and_kind() {
        let (telemetry, exporter) = telemetry();
        telemetry.up_down_counter("active", None, None).add(1, &[]);
        telemetry.up_down_counter("active", None, None).add(-1, &[]);
        let exported = exported(&telemetry, &exporter);
        let AggregatedMetrics::F64(MetricData::Sum(sum)) = metric(&exported, "active").data() else { panic!() };
        assert!(!sum.is_monotonic());
        assert_eq!(sum.data_points().next().unwrap().value(), 0.0);
    }

    #[test]
    fn every_callback_of_an_observable_gauge_reports_its_own_series() {
        let (telemetry, exporter) = telemetry();
        for pool in ["console", "database_db_main"] {
            telemetry.observable_gauge("pool.connection.idle.count", None, None).observe(move |observer| {
                observer.observe(Number::Int(3), &[("pool", Value::from(pool))]);
            });
        }
        let exported = exported(&telemetry, &exporter);
        let AggregatedMetrics::F64(MetricData::Gauge(gauge)) = metric(&exported, "pool.connection.idle.count").data()
        else {
            panic!("not a gauge")
        };
        assert_eq!(gauge.data_points().count(), 2);
    }

    #[test]
    fn an_async_callback_runs_on_the_runtime_the_backend_was_made_in() {
        let runtime = utopia_async::Runtime::new().unwrap();
        let (telemetry, exporter) = runtime.block_on(async { telemetry() });
        telemetry.observable_gauge("queue.depth", None, None).observe_async(|| async {
            // A timer needs the runtime's driver.
            utopia_async::sleep(Duration::from_millis(1)).await;
            vec![Observation { value: Number::Int(5), attributes: Vec::new() }]
        });
        let exported = exported(&telemetry, &exporter);
        let AggregatedMetrics::F64(MetricData::Gauge(gauge)) = metric(&exported, "queue.depth").data() else {
            panic!("not a gauge")
        };
        assert_eq!(gauge.data_points().next().unwrap().value(), 5.0);
    }

    #[test]
    fn an_endpoint_that_is_not_a_url_is_refused() {
        let error = OpenTelemetry::new("not a url", "edge", "edge-databases", "instance").err().unwrap();
        assert_eq!(error.php_class(), "InvalidArgumentException");
    }
}
