//! OTLP/HTTP protobuf [`PushMetricExporter`] backed by [`utopia_client::Client`].

use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use opentelemetry_sdk::error::{OTelSdkError, OTelSdkResult};
use opentelemetry_sdk::metrics::Temporality;
use opentelemetry_sdk::metrics::data::ResourceMetrics;
use opentelemetry_sdk::metrics::exporter::PushMetricExporter;
use utopia_client::{Bytes, Client, Method, Request, StatusCode, Uri};

use super::proto::encode_export_metrics_request;

/// Default total deadline for an OTLP export attempt sequence (matches the OTLP spec).
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_RETRIES: usize = 3;
const INITIAL_BACKOFF: Duration = Duration::from_millis(100);
const MAX_BACKOFF: Duration = Duration::from_millis(1600);
const MAX_RETRY_AFTER: Duration = Duration::from_secs(30);
/// OTLP/HTTP recommended request body ceiling (64 MiB).
const MAX_REQUEST_BODY_BYTES: usize = 64 * 1024 * 1024;
/// Upper bound on drained response bytes so a misbehaving server cannot stall or OOM exports.
const MAX_RESPONSE_BODY_BYTES: usize = 4 * 1024 * 1024;
const CONTENT_TYPE_PROTOBUF: &str = "application/x-protobuf";
const USER_AGENT: &str = concat!("utopia-telemetry/", env!("CARGO_PKG_VERSION"));

/// Exports OpenTelemetry [`ResourceMetrics`] as OTLP/HTTP protobuf
/// (`application/x-protobuf`) over [`utopia_client::Client`].
///
/// Works both inside a `utopia-async` runtime and from [`PeriodicReader`](opentelemetry_sdk::metrics::PeriodicReader)'s
/// plain OS thread (by lazily driving a single-threaded `utopia-async` runtime on that thread,
/// spawning no extra threads).
pub struct OtlpExporter {
    endpoint: Uri,
    client: Client,
    timeout: Duration,
    temporality: Temporality,
    shutdown: AtomicBool,
    /// Lazy single-threaded runtime used when `export()` is polled outside a `utopia-async`
    /// runtime (such as `PeriodicReader`'s background thread).
    runtime: Mutex<Option<utopia_async::Runtime>>,
}

impl fmt::Debug for OtlpExporter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OtlpExporter")
            .field("endpoint", &self.endpoint)
            .field("timeout", &self.timeout)
            .field("temporality", &self.temporality)
            .field("shutdown", &self.shutdown.load(Ordering::Relaxed))
            .finish()
    }
}

impl OtlpExporter {
    /// Creates an exporter targeting `endpoint` (e.g. `http://collector:4318/v1/metrics`).
    ///
    /// Fails with [`crate::Error::InvalidArgument`] when `endpoint` is not an absolute
    /// `http://` or `https://` URI with a host.
    pub fn new(endpoint: &str) -> Result<Self, crate::Error> {
        let uri = parse_endpoint(endpoint)?;
        Ok(Self {
            endpoint: uri,
            client: Client::new().with_timeout(DEFAULT_TIMEOUT),
            timeout: DEFAULT_TIMEOUT,
            temporality: Temporality::Cumulative,
            shutdown: AtomicBool::new(false),
            runtime: Mutex::new(None),
        })
    }

    /// Sets the [`Temporality`] advertised to the OpenTelemetry SDK (default: [`Temporality::Cumulative`]).
    pub fn with_temporality(mut self, temporality: Temporality) -> Self {
        self.temporality = temporality;
        self
    }

    /// Sets the export timeout covering transport and retries (default: 10 seconds).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self.client = self.client.with_timeout(timeout);
        self
    }

    /// Uses `client` for outgoing HTTP requests (for custom headers, TLS configuration, or test doubles).
    pub fn with_client(mut self, client: Client) -> Self {
        self.client = client;
        self
    }

    /// Runs one HTTP export attempt on a lazily created single-threaded runtime when called
    /// from a plain OS thread (e.g. `PeriodicReader`).
    fn send_blocking(&self, body: Bytes, remaining: Duration) -> Result<(), AttemptError> {
        let mut slot = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        let runtime = match slot.as_ref() {
            Some(rt) => rt,
            None => {
                let rt = utopia_async::Builder::current_thread().build().map_err(|error| {
                    AttemptError::non_retryable(format!("failed to start telemetry runtime: {error}"))
                })?;
                slot.insert(rt)
            }
        };
        runtime.block_on(send_with_deadline(&self.client, &self.endpoint, body, remaining))
    }
}

impl PushMetricExporter for OtlpExporter {
    fn export(&self, metrics: &ResourceMetrics) -> impl std::future::Future<Output = OTelSdkResult> + Send {
        let is_shutdown = self.shutdown.load(Ordering::Acquire);
        let payload = if is_shutdown { Vec::new() } else { encode_export_metrics_request(metrics) };

        async move {
            if is_shutdown {
                return Err(OTelSdkError::AlreadyShutdown);
            }
            if payload.len() > MAX_REQUEST_BODY_BYTES {
                return Err(OTelSdkError::InternalFailure(format!(
                    "OTLP metrics request body is {} bytes, exceeding the {MAX_REQUEST_BODY_BYTES} byte limit",
                    payload.len()
                )));
            }

            let body = Bytes::from(payload);
            let start = Instant::now();
            let mut delay = INITIAL_BACKOFF;
            let mut delay_cap = MAX_BACKOFF;
            let mut attempt = 0usize;

            loop {
                let remaining = self.timeout.saturating_sub(start.elapsed());
                if remaining.is_zero() {
                    return Err(OTelSdkError::InternalFailure("OTLP export deadline exceeded".to_owned()));
                }

                let result = if utopia_async::Handle::current().is_some() {
                    send_with_deadline(&self.client, &self.endpoint, body.clone(), remaining).await
                } else {
                    self.send_blocking(body.clone(), remaining)
                };

                match result {
                    Ok(()) => return Ok(()),
                    Err(err) => {
                        let wait = match err.kind {
                            FailureKind::NonRetryable => return Err(OTelSdkError::InternalFailure(err.message)),
                            FailureKind::Retryable if attempt < MAX_RETRIES => {
                                attempt += 1;
                                let sleep = delay.min(delay_cap);
                                delay = delay.saturating_mul(2).min(delay_cap);
                                sleep
                            }
                            FailureKind::Throttled(server_delay) if attempt < MAX_RETRIES => {
                                attempt += 1;
                                let capped = server_delay.min(MAX_RETRY_AFTER);
                                if capped > delay_cap {
                                    delay_cap = MAX_RETRY_AFTER;
                                }
                                if !capped.is_zero() {
                                    delay = delay.max(capped);
                                }
                                let sleep = delay.min(delay_cap);
                                delay = delay.saturating_mul(2).min(delay_cap);
                                sleep
                            }
                            _ => return Err(OTelSdkError::InternalFailure(err.message)),
                        };

                        let remaining = self.timeout.saturating_sub(start.elapsed());
                        if wait >= remaining {
                            return Err(OTelSdkError::InternalFailure(err.message));
                        }
                        sleep_for(wait).await;
                    }
                }
            }
        }
    }

    fn force_flush(&self) -> OTelSdkResult {
        if self.shutdown.load(Ordering::Acquire) {
            return Err(OTelSdkError::AlreadyShutdown);
        }
        Ok(())
    }

    fn shutdown_with_timeout(&self, _timeout: Duration) -> OTelSdkResult {
        self.shutdown.store(true, Ordering::Release);
        let mut slot = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        slot.take();
        Ok(())
    }

    fn temporality(&self) -> Temporality {
        self.temporality
    }
}

fn parse_endpoint(endpoint: &str) -> Result<Uri, crate::Error> {
    let uri: Uri = endpoint
        .parse()
        .map_err(|error| crate::Error::InvalidArgument(format!("Invalid telemetry endpoint '{endpoint}': {error}")))?;
    let scheme = uri.scheme_str().ok_or_else(|| {
        crate::Error::InvalidArgument(format!("Invalid telemetry endpoint '{endpoint}': missing URI scheme"))
    })?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(crate::Error::InvalidArgument(format!(
            "Invalid telemetry endpoint '{endpoint}': unsupported scheme '{scheme}'"
        )));
    }
    if uri.host().unwrap_or_default().is_empty() {
        return Err(crate::Error::InvalidArgument(format!("Invalid telemetry endpoint '{endpoint}': missing host")));
    }
    Ok(uri)
}

#[derive(Debug)]
enum FailureKind {
    NonRetryable,
    Retryable,
    Throttled(Duration),
}

#[derive(Debug)]
struct AttemptError {
    kind: FailureKind,
    message: String,
}

impl AttemptError {
    fn non_retryable(message: String) -> Self {
        Self { kind: FailureKind::NonRetryable, message }
    }

    fn retryable(message: String) -> Self {
        Self { kind: FailureKind::Retryable, message }
    }

    fn throttled(delay: Duration, message: String) -> Self {
        Self { kind: FailureKind::Throttled(delay), message }
    }
}

async fn send_with_deadline(
    client: &Client,
    endpoint: &Uri,
    body: Bytes,
    deadline: Duration,
) -> Result<(), AttemptError> {
    match utopia_async::timeout(deadline, send_once(client, endpoint, body)).await {
        Ok(result) => result,
        Err(_) => Err(AttemptError::retryable(format!("OTLP export timed out after {} ms", deadline.as_millis()))),
    }
}

async fn send_once(client: &Client, endpoint: &Uri, body: Bytes) -> Result<(), AttemptError> {
    let request = Request::builder()
        .method(Method::POST)
        .uri(endpoint.clone())
        .header("content-type", CONTENT_TYPE_PROTOBUF)
        .header("user-agent", USER_AGENT)
        .body(body)
        .map_err(|error| AttemptError::non_retryable(format!("failed to build OTLP request: {error}")))?;

    let mut received = 0usize;
    let response = client
        .stream(request, |chunk| {
            received = received.saturating_add(chunk.len());
            if received > MAX_RESPONSE_BODY_BYTES {
                return Err("OTLP response body exceeded 4 MiB limit".into());
            }
            Ok(())
        })
        .await
        .map_err(|error| {
            if error.is_retryable() {
                AttemptError::retryable(format!("OTLP export failed: {error}"))
            } else {
                AttemptError::non_retryable(format!("OTLP export failed: {error}"))
            }
        })?;

    let status = response.status();
    if status.is_success() {
        return Ok(());
    }

    let message = format!("OTLP export failed with HTTP status {}", status.as_u16());
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(Duration::from_secs);

    match status {
        StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => match retry_after {
            Some(delay) => Err(AttemptError::throttled(delay, message)),
            None => Err(AttemptError::retryable(message)),
        },
        StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT => Err(AttemptError::retryable(message)),
        _ => Err(AttemptError::non_retryable(message)),
    }
}

async fn sleep_for(duration: Duration) {
    if utopia_async::Handle::current().is_some() {
        utopia_async::sleep(duration).await;
    } else {
        std::thread::sleep(duration);
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use opentelemetry::KeyValue;
    use opentelemetry::metrics::MeterProvider as _;
    use opentelemetry_sdk::Resource;
    use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};

    use super::*;

    struct CapturedRequest {
        request_line: String,
        headers: String,
        body: Vec<u8>,
    }

    fn spawn_collector(
        responses: Vec<&'static str>,
    ) -> (SocketAddr, Arc<Mutex<Vec<CapturedRequest>>>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let captured = Arc::new(Mutex::new(Vec::new()));
        let store = captured.clone();

        let handle = thread::spawn(move || {
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let header_end;
                loop {
                    let n = stream.read(&mut buf).unwrap();
                    assert!(n > 0, "client closed before sending headers");
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = pos + 4;
                        break;
                    }
                }
                let head = std::str::from_utf8(&raw[..header_end]).unwrap().to_owned();
                let content_length: usize = head
                    .lines()
                    .find_map(|line| {
                        let (k, v) = line.split_once(':')?;
                        k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok()).flatten()
                    })
                    .unwrap_or(0);
                while raw.len() < header_end + content_length {
                    let n = stream.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                }
                let request_line = head.lines().next().unwrap_or_default().to_owned();
                store.lock().unwrap().push(CapturedRequest {
                    request_line,
                    headers: head,
                    body: raw[header_end..header_end + content_length].to_vec(),
                });
                stream.write_all(response.as_bytes()).unwrap();
                let _ = stream.flush();
            }
        });

        (addr, captured, handle)
    }

    #[test]
    fn periodic_reader_exports_protobuf_over_http_from_its_os_thread() {
        let (addr, captured, server) =
            spawn_collector(vec!["HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"]);
        let exporter = OtlpExporter::new(&format!("http://{addr}/v1/metrics")).unwrap();
        let resource = Resource::builder_empty()
            .with_service_name("worker-executions")
            .with_attribute(KeyValue::new("service.namespace", "cloud"))
            .build();
        let provider = SdkMeterProvider::builder()
            .with_resource(resource)
            .with_reader(PeriodicReader::builder(exporter).build())
            .build();
        provider.meter("cloud").u64_counter("jobs.processed").build().add(7, &[KeyValue::new("queue", "executions")]);

        provider.shutdown().unwrap();
        server.join().unwrap();

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].request_line, "POST /v1/metrics HTTP/1.1");
        assert!(requests[0].headers.to_ascii_lowercase().contains("content-type: application/x-protobuf"));
        assert!(!requests[0].body.is_empty());
        assert!(requests[0].body.windows(b"jobs.processed".len()).any(|w| w == b"jobs.processed"));
        assert!(requests[0].body.windows(b"worker-executions".len()).any(|w| w == b"worker-executions"));
    }

    #[test]
    fn retries_transient_503_and_succeeds() {
        let (addr, captured, server) = spawn_collector(vec![
            "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        ]);
        let exporter = OtlpExporter::new(&format!("http://{addr}/v1/metrics")).unwrap();
        let provider = SdkMeterProvider::builder().with_reader(PeriodicReader::builder(exporter).build()).build();
        provider.meter("cloud").u64_counter("retries.ok").build().add(1, &[]);

        provider.shutdown().unwrap();
        server.join().unwrap();

        assert_eq!(captured.lock().unwrap().len(), 2);
    }

    #[test]
    fn does_not_retry_non_retryable_400() {
        let (addr, captured, server) =
            spawn_collector(vec!["HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"]);
        let exporter = OtlpExporter::new(&format!("http://{addr}/v1/metrics")).unwrap();
        let rm = ResourceMetrics::default();

        let err = futures_executor::block_on(exporter.export(&rm)).unwrap_err();
        assert!(err.to_string().contains("400"), "unexpected error: {err}");
        server.join().unwrap();

        assert_eq!(captured.lock().unwrap().len(), 1);
    }

    #[test]
    fn exports_when_polled_inside_an_async_runtime() {
        let (addr, captured, server) =
            spawn_collector(vec!["HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"]);
        let exporter = OtlpExporter::new(&format!("http://{addr}/v1/metrics")).unwrap();
        let rm = ResourceMetrics::default();

        utopia_async::run(async {
            exporter.export(&rm).await.unwrap();
        });
        server.join().unwrap();

        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].request_line, "POST /v1/metrics HTTP/1.1");
    }

    #[test]
    fn rejects_invalid_endpoints() {
        for bad in ["", "not a url", "relative/path", "ftp://collector:4318/v1/metrics", "http:///v1/metrics"] {
            let err = OtlpExporter::new(bad).unwrap_err();
            assert_eq!(err.php_class(), "InvalidArgumentException", "endpoint: {bad}");
        }
    }

    #[test]
    fn rejects_oversized_response_body() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let attempts = Arc::new(AtomicUsize::new(0));
        let seen = attempts.clone();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            seen.fetch_add(1, Ordering::SeqCst);
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let oversized = MAX_RESPONSE_BODY_BYTES + 1024;
            let header = format!("HTTP/1.1 200 OK\r\nContent-Length: {oversized}\r\nConnection: close\r\n\r\n");
            let _ = stream.write_all(header.as_bytes());
            let chunk = vec![b'x'; 64 * 1024];
            let mut sent = 0;
            while sent < oversized {
                let to_send = (oversized - sent).min(chunk.len());
                if stream.write_all(&chunk[..to_send]).is_err() {
                    break;
                }
                sent += to_send;
            }
        });

        let exporter = OtlpExporter::new(&format!("http://{addr}/v1/metrics")).unwrap();
        let rm = ResourceMetrics::default();

        let err = futures_executor::block_on(exporter.export(&rm)).unwrap_err();
        assert!(err.to_string().contains("4 MiB"), "unexpected error: {err}");
        server.join().unwrap();
        // Oversized response is a stream/request error — must not be retried.
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn shutdown_rejects_subsequent_exports() {
        let exporter = OtlpExporter::new("http://127.0.0.1:1/v1/metrics").unwrap();
        exporter.shutdown().unwrap();
        let rm = ResourceMetrics::default();
        let result = futures_executor::block_on(exporter.export(&rm));
        assert!(matches!(result, Err(OTelSdkError::AlreadyShutdown)));
    }
}
