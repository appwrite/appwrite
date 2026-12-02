//! The API's metrics and its slow-request log.
//!
//! Metrics go where PHP's go: with `_APP_TELEMETRY_ENDPOINT_METRICS` set, an OTLP exporter
//! (`app/http.php` builds `OpenTelemetry($endpoint, <namespace>, <service>, <instance>)` in
//! each worker and collects every 60 seconds), and nowhere without it. The database pools,
//! the cache and the requests record into it under PHP's instrument names, so one dashboard
//! reads both, told apart by `service.name`.
//!
//! A request slower than `_APP_RUST_SLOW_REQUEST_MS` is logged once, with where its time
//! went as far as the pools can tell ([`utopia_pools::Timings`]).

use std::sync::Arc;
use std::time::Duration;

use utopia_telemetry::{Histogram, NoTelemetry, Telemetry, UpDownCounter, Value};

use crate::config::Config;

/// How often the exporter sends what was recorded: `Timer::tick(60_000, ...)` in `app/http.php`.
pub const COLLECT_INTERVAL: Duration = Duration::from_secs(60);

/// `http.server.request.duration` bucket boundaries, in seconds: utopia-php/http's.
const DURATION_BUCKETS: [f64; 14] = [0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0];

/// The exporter `config` names: OTLP to `telemetry_endpoint` under the configured namespace,
/// service and this host's name, or [`NoTelemetry`] without an endpoint or when the endpoint
/// does not parse (logged).
pub fn from_config(config: &Config) -> Arc<dyn Telemetry> {
    let Some(endpoint) = config.telemetry_endpoint.as_deref() else {
        return Arc::new(NoTelemetry);
    };
    let instance = utopia_system::env("HOSTNAME").unwrap_or_else(|| "localhost".to_owned());
    match utopia_telemetry::OpenTelemetry::new(
        endpoint,
        &config.telemetry_namespace,
        &config.telemetry_service,
        &instance,
    ) {
        Ok(telemetry) => {
            tracing::info!(
                endpoint,
                namespace = config.telemetry_namespace,
                service = config.telemetry_service,
                "exporting metrics"
            );
            Arc::new(telemetry)
        }
        Err(e) => {
            tracing::error!(endpoint, error = %e, "metrics endpoint refused: no metrics are exported");
            Arc::new(NoTelemetry)
        }
    }
}

/// Exports what `telemetry` recorded every [`COLLECT_INTERVAL`], for as long as the process
/// runs. A failed export is logged and retried on the next tick, as PHP's timer does.
pub fn collect_periodically(telemetry: Arc<dyn Telemetry>) {
    utopia_async::spawn(async move {
        loop {
            utopia_async::sleep(COLLECT_INTERVAL).await;
            if !telemetry.collect().await {
                tracing::warn!("metrics export failed");
            }
        }
    });
}

/// The HTTP server's instruments, as utopia-php/http's `setTelemetry()` creates them.
#[derive(Clone)]
pub struct HttpInstruments {
    request_duration: Histogram,
    active_requests: UpDownCounter,
    request_body_size: Histogram,
    response_body_size: Histogram,
}

/// What the request lifecycle resolved for a request, which the layer recording it reads from
/// the response's extensions.
#[derive(Clone)]
pub struct Matched {
    /// The matched route's path; `None` for a request no route matched.
    pub route: Option<&'static str>,
    /// The request's project's ID (empty when it has none).
    pub project: String,
}

/// What one request was, for its metrics and the slow-request log.
pub struct Served<'a> {
    pub method: &'a str,
    pub scheme: &'a str,
    /// The matched route's path; `None` for a request no route matched (utopia-php/http leaves
    /// `http.route` out for those).
    pub route: Option<&'static str>,
    pub status: u16,
    pub request_size: usize,
    pub response_size: usize,
    pub duration: Duration,
}

impl HttpInstruments {
    pub fn new(telemetry: &dyn Telemetry) -> Self {
        Self {
            request_duration: telemetry.histogram(
                "http.server.request.duration",
                Some("s"),
                None,
                Some(&DURATION_BUCKETS),
            ),
            active_requests: telemetry.up_down_counter("http.server.active_requests", Some("{request}"), None),
            request_body_size: telemetry.histogram("http.server.request.body.size", Some("By"), None, None),
            response_body_size: telemetry.histogram("http.server.response.body.size", Some("By"), None, None),
        }
    }

    /// A request started.
    pub fn started(&self, method: &str, scheme: &str) {
        self.active_requests.add(1, &active(method, scheme));
    }

    /// A request ended: it is no longer active, and its duration and sizes are recorded with
    /// utopia-php/http's attributes.
    pub fn ended(&self, served: &Served<'_>) {
        let mut attributes =
            vec![("url.scheme", Value::from(served.scheme)), ("http.request.method", Value::from(served.method))];
        if let Some(route) = served.route {
            attributes.push(("http.route", Value::from(route)));
        }
        attributes.push(("http.response.status_code", Value::Int(i64::from(served.status))));
        self.request_duration.record(served.duration.as_secs_f64(), &attributes);
        self.request_body_size.record(served.request_size as f64, &attributes);
        self.response_body_size.record(served.response_size as f64, &attributes);
        self.active_requests.add(-1, &active(served.method, served.scheme));
    }
}

fn active<'a>(method: &'a str, scheme: &'a str) -> [(&'static str, Value<'a>); 2] {
    [("http.request.method", Value::from(method)), ("url.scheme", Value::from(scheme))]
}

/// Logs `served` once when it took longer than `threshold` (never with a zero threshold):
/// its route, project and status, and how its time split between waiting for pooled database
/// connections, holding them, and the rest. No headers, parameters or bodies.
pub fn log_if_slow(threshold: Duration, served: &Served<'_>, project: &str, pools: &utopia_pools::Timings) {
    if threshold.is_zero() || served.duration <= threshold {
        return;
    }
    let total = served.duration;
    let wait = pools.wait();
    // A connection is out from when it is asked for: its wait is part of it.
    let database = pools.held().saturating_sub(wait);
    let other = total.saturating_sub(pools.held());
    tracing::warn!(
        method = served.method,
        route = served.route.unwrap_or(""),
        project,
        status = served.status,
        total_ms = millis(total),
        pool_wait_ms = millis(wait),
        database_ms = millis(database),
        other_ms = millis(other),
        connections = pools.pops(),
        "slow request"
    );
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use utopia_telemetry::{Kind, MemoryTelemetry};

    use super::*;

    fn served(route: Option<&'static str>) -> Served<'static> {
        Served {
            method: "GET",
            scheme: "http",
            route,
            status: 200,
            request_size: 0,
            response_size: 12,
            duration: Duration::from_millis(30),
        }
    }

    #[test]
    fn a_request_is_recorded_under_utopia_php_http_s_names_and_leaves_no_request_active() {
        let telemetry = MemoryTelemetry::new();
        let instruments = HttpInstruments::new(&telemetry);
        instruments.started("GET", "http");
        instruments.ended(&served(Some("/v1/users/:userId")));
        let durations = telemetry.points(Kind::Histogram, "http.server.request.duration").unwrap();
        assert_eq!(durations.len(), 1);
        let attributes: Vec<(String, String)> =
            durations[0].attributes.iter().map(|(k, v)| (k.clone(), format!("{v:?}"))).collect();
        let keys: Vec<&str> = attributes.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["url.scheme", "http.request.method", "http.route", "http.response.status_code"]);
        assert!(attributes[2].1.contains("/v1/users/:userId"), "{attributes:?}");
        let active: f64 = telemetry
            .values(Kind::UpDownCounter, "http.server.active_requests")
            .unwrap()
            .into_iter()
            .map(|n| n.as_f64())
            .sum();
        assert_eq!(active, 0.0);
        assert!(telemetry.values(Kind::Histogram, "http.server.response.body.size").is_some());
    }

    #[test]
    fn a_request_no_route_matched_has_no_route_attribute() {
        let telemetry = MemoryTelemetry::new();
        HttpInstruments::new(&telemetry).ended(&served(None));
        let durations = telemetry.points(Kind::Histogram, "http.server.request.duration").unwrap();
        assert!(durations[0].attributes.iter().all(|(k, _)| k != "http.route"));
    }
}
