//! The HTTP/1.1 server on hyper: serves an application on a TCP socket.
//!
//! The application is a [`tower::Service`] from [`Request`] to anything that
//! converts into a hyper response ([`Response`], or the `http::Response`
//! [`App`] streams), that never fails (`Error = Infallible`). hyper's
//! connection loop, the body limits and the drain on shutdown stay here;
//! what an application adds around its requests is its own `Layer`s
//! ([`CompressionLayer`] is one).
//!
//! It caps the requests in flight server-wide (503 past the cap), drains
//! in-flight requests on shutdown up to a deadline, disables Nagle, leaves
//! compression to the application, sends header names in `Title-Case`, and
//! gives each request a fresh context whose parent is the application's
//! static resources.
//!
//! PHP: replaces the Swoole and FPM adapters, keeping the behaviour the
//! Swoole adapter defines (`max_concurrency`, `max_wait_time`).

pub(crate) mod after_send;
mod app;
mod compression_layer;
mod header_timer;
mod in_flight;
mod mode;
mod server_options;
mod settings;

use std::any::TypeId;
use std::convert::Infallible;
use std::future::Future;
use std::net::SocketAddr;
use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use futures_util::FutureExt;
use http_body_util::BodyExt;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use opentelemetry::metrics::Counter;
use tower::Service;
use utopia_async::hyper::Io;
use utopia_async::net::TcpListener;
use utopia_async::sync::watch;

use crate::response::Body;
use crate::{Request, Response};

pub use app::App;
pub use compression_layer::{Compressed, CompressionLayer};
use header_timer::{HeaderTimer, Marked};
use in_flight::InFlight;
pub use mode::Mode;
pub use server_options::ServerOptions;
pub use settings::Settings;

/// Serves `service` on `addr` until `shutdown` resolves.
pub async fn serve<A, S>(addr: SocketAddr, service: A, options: ServerOptions, shutdown: S) -> std::io::Result<()>
where
    A: Service<Request, Error = Infallible> + Clone + Send + 'static,
    A::Response: Into<http::Response<Body>>,
    A::Future: Send + 'static,
    S: Future<Output = ()> + Send,
{
    let listener = TcpListener::bind(addr).await?;
    tracing::info!(%addr, "http server listening");
    serve_listener(listener, service, options, shutdown).await
}

/// Serves `service` on a bound listener until `shutdown` resolves.
///
/// Each request gets its own clone of `service`, called once it is ready
/// (tower's contract: `poll_ready`, then `call`).
pub async fn serve_listener<A, S>(
    listener: TcpListener,
    service: A,
    options: ServerOptions,
    shutdown: S,
) -> std::io::Result<()>
where
    A: Service<Request, Error = Infallible> + Clone + Send + 'static,
    A::Response: Into<http::Response<Body>>,
    A::Future: Send + 'static,
    S: Future<Output = ()> + Send,
{
    let (stop_tx, stop_rx) = watch::channel(false);
    let options = Arc::new(options);
    let in_flight = Arc::new(AtomicUsize::new(0));
    let buffered = Arc::new(AtomicUsize::new(0));
    utopia_async::pin!(shutdown);

    loop {
        let (stream, remote) = utopia_async::select! {
            accepted = listener.accept() => match accepted {
                Ok(pair) => pair,
                Err(err) => {
                    tracing::warn!(%err, "accept failed");
                    utopia_async::sleep(Duration::from_millis(10)).await;
                    continue;
                }
            },
            _ = &mut shutdown => break,
        };
        let _ = stream.set_nodelay(true);
        let app = service.clone();
        let options = options.clone();
        let in_flight = in_flight.clone();
        let buffered = buffered.clone();
        let mut stop = stop_rx.clone();
        utopia_async::spawn(async move {
            let keep_alive = options.keep_alive;
            let header_read_timeout = options.header_read_timeout;
            let (timer, started) = HeaderTimer::new(header_read_timeout, options.idle_timeout);
            let pending = after_send::Pending::default();
            let io = after_send::Flush(Io::new(Marked(stream, started)), pending.clone());
            let service = service_fn(move |req: hyper::Request<Incoming>| {
                let app = app.clone();
                let options = options.clone();
                let in_flight = in_flight.clone();
                let buffered = buffered.clone();
                let pending = pending.clone();
                async move {
                    detached(app, req, remote, options, in_flight, buffered).await.map(|response| pending.arm(response))
                }
            });
            let conn = http1::Builder::new()
                .keep_alive(keep_alive)
                .title_case_headers(true)
                .timer(timer)
                .header_read_timeout(header_read_timeout)
                .serve_connection(io, service);
            utopia_async::pin!(conn);
            utopia_async::select! {
                result = conn.as_mut() => {
                    if let Err(err) = result {
                        tracing::debug!(%err, "connection closed with error");
                    }
                }
                _ = stop.changed() => {
                    conn.as_mut().graceful_shutdown();
                    let _ = conn.await;
                }
            }
        });
    }

    // Stop new TCP handshakes while accepted connections drain. Leaving the
    // listener open here queues requests that no task will ever accept.
    drop(listener);
    let _ = stop_tx.send(true);
    // Drain: wait for in-flight requests, up to the grace period.
    let deadline = std::time::Instant::now() + options.shutdown_grace;
    while in_flight.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < deadline {
        utopia_async::sleep(Duration::from_millis(20)).await;
    }
    Ok(())
}

/// Keep dispatch (including its in-flight slot) alive when the client
/// disconnects, unless cancellation was requested. A panic returns a 500.
async fn detached<A>(
    app: A,
    req: hyper::Request<Incoming>,
    remote: SocketAddr,
    options: Arc<ServerOptions>,
    in_flight: Arc<AtomicUsize>,
    buffered: Arc<AtomicUsize>,
) -> Result<http::Response<Body>, Infallible>
where
    A: Service<Request, Error = Infallible> + Send + 'static,
    A::Response: Into<http::Response<Body>>,
    A::Future: Send + 'static,
{
    let cancel = options.cancel_on_disconnect;
    let request = dispatch(app, req, remote, options, in_flight, buffered);

    // App already runs the handler in its own task. Wait for its response
    // on the connection, detaching the wait only if the connection leaves.
    // Other Tower services (including layers) need their own task from the
    // start so their task-local state stays isolated across requests.
    let panic = if TypeId::of::<A>() == TypeId::of::<App>() {
        let mut pending = ContinueOnDrop { request: Some(Box::pin(AssertUnwindSafe(request).catch_unwind())), cancel };
        let result = pending.request.as_mut().expect("just installed").await;
        pending.request = None;
        match result {
            Ok(response) => return Ok(response),
            Err(panic) => panic,
        }
    } else {
        let mut waited = Waited { task: utopia_async::spawn(request), cancel };
        match (&mut waited.task).await {
            Ok(response) => return Ok(response),
            Err(e) if e.is_panic() => e.into_panic(),
            Err(_) => return Ok(closed()),
        }
    };
    let message = panic.downcast_ref::<&str>().copied().or_else(|| panic.downcast_ref::<String>().map(String::as_str));
    tracing::error!(message = message.unwrap_or("unknown"), "request handler panicked");
    Ok(failed())
}

/// A pending dispatch can outlive its connection. Keep it pinned when
/// handing it off, including any body reservation and in-flight guard.
struct ContinueOnDrop<F: Future + Send + 'static> {
    request: Option<Pin<Box<F>>>,
    cancel: bool,
}

impl<F: Future + Send + 'static> Drop for ContinueOnDrop<F> {
    fn drop(&mut self) {
        if !self.cancel
            && let Some(request) = self.request.take()
        {
            utopia_async::spawn(async move {
                let _ = request.await;
            });
        }
    }
}

/// The task of a request [`detached`] waits for: aborted if the wait is dropped (its client
/// left) and `cancel` is set, detached otherwise.
struct Waited<T> {
    task: utopia_async::task::JoinHandle<T>,
    cancel: bool,
}

impl<T> Drop for Waited<T> {
    fn drop(&mut self) {
        if self.cancel && !self.task.is_finished() {
            self.task.abort();
        }
    }
}

/// The 500 of a request whose handler panicked: the connection closes, as the handler's state
/// is not to be trusted.
fn failed() -> http::Response<Body> {
    let mut r = Response::new();
    r.set_status(http::StatusCode::INTERNAL_SERVER_ERROR);
    r.add_header("connection", "close");
    r.force_status();
    r.flush();
    r.into_http()
}

async fn dispatch<A>(
    mut app: A,
    req: hyper::Request<Incoming>,
    remote: SocketAddr,
    options: Arc<ServerOptions>,
    in_flight: Arc<AtomicUsize>,
    buffered: Arc<AtomicUsize>,
) -> http::Response<Body>
where
    A: Service<Request, Error = Infallible>,
    A::Response: Into<http::Response<Body>>,
{
    let current = in_flight.fetch_add(1, Ordering::SeqCst);
    let _guard = InFlight(&in_flight);
    let (parts, mut body) = req.into_parts();
    if current >= options.max_concurrency {
        // Read the body before answering, within bounds. Closing here makes
        // the client see a reset while it is still writing the upload, the
        // same failure a 413 used to cause in front of Traefik.
        drain(&mut body, 0, &options).await;
        return busy();
    }
    let mut held = Held { buffered: &buffered, bytes: 0 };
    let body = match collect_body(&mut body, &options, &mut held).await {
        Collected::Body(collected) => collected,
        Collected::TooLarge(read) => {
            drop(held);
            drain(&mut body, read, &options).await;
            // Read the body first. Closing early makes Traefik answer 502
            // instead of forwarding this 413, which is what Swoole returns.
            let mut r = Response::text_bytes(http::StatusCode::PAYLOAD_TOO_LARGE, "Request body too large");
            r.add_header("connection", "close");
            r.flush();
            return r.into_http();
        }
        Collected::Busy(read) => {
            drop(held);
            drain(&mut body, read, &options).await;
            return busy();
        }
        Collected::Failed => return closed(),
    };
    let request = Request::from_http(&parts, body, Some(remote)).with_trusted(options.trusted.clone());
    let ready = std::future::poll_fn(|cx| app.poll_ready(cx)).await;
    let response = match ready {
        Ok(()) => app.call(request).await,
        Err(never) => match never {},
    };
    match response {
        Ok(response) => response.into(),
        Err(never) => match never {},
    }
}

/// The 503 of a busy server.
fn busy() -> http::Response<Body> {
    let mut r = Response::new();
    r.set_status(http::StatusCode::SERVICE_UNAVAILABLE);
    r.add_header("connection", "close");
    r.force_status();
    r.flush();
    r.into_http()
}

/// An answer to a client that sent its body too slowly or broke it off: the
/// connection closes.
fn closed() -> http::Response<Body> {
    let mut r = Response::new();
    r.set_status(http::StatusCode::REQUEST_TIMEOUT);
    r.add_header("connection", "close");
    r.force_status();
    r.flush();
    r.into_http()
}

/// What reading a request body gave.
enum Collected {
    /// The whole body, within every limit.
    Body(Bytes),
    /// Larger than `max_body`, after this many bytes.
    TooLarge(usize),
    /// Past the server-wide body memory, after this many bytes.
    Busy(usize),
    /// Broken off, or not sent in time.
    Failed,
}

/// Bytes of one body counted in the server-wide total until the request ends.
struct Held<'a> {
    buffered: &'a AtomicUsize,
    bytes: usize,
}

impl Held<'_> {
    /// Counts `bytes` more, unless that takes the total past `max`.
    fn reserve(&mut self, bytes: usize, max: usize) -> bool {
        let reserved = self.buffered.try_update(Ordering::SeqCst, Ordering::SeqCst, |total| {
            total.checked_add(bytes).filter(|&next| next <= max)
        });
        if reserved.is_ok() {
            self.bytes += bytes;
        }
        reserved.is_ok()
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.buffered.fetch_sub(self.bytes, Ordering::SeqCst);
    }
}

/// Counts a failed or dropped body read before the request can reach the application.
struct BodyRead {
    incomplete: bool,
}

impl Drop for BodyRead {
    fn drop(&mut self) {
        if self.incomplete {
            static INCOMPLETE: OnceLock<Counter<u64>> = OnceLock::new();
            INCOMPLETE
                .get_or_init(|| {
                    opentelemetry::global::meter("utopia-http")
                        .u64_counter("http.server.request.body.incomplete")
                        .with_unit("{request}")
                        .with_description("Request body reads that ended before completion.")
                        .build()
                })
                .add(1, &[]);
        }
    }
}

/// The body, read within `max_body`, the server-wide body memory and
/// `body_read_timeout`.
async fn collect_body(body: &mut Incoming, options: &ServerOptions, held: &mut Held<'_>) -> Collected {
    // Hyper already knows whether the stream ended, even for methods
    // that can carry a body. Only arm a timeout if a frame may follow.
    if hyper::body::Body::is_end_stream(body) {
        return Collected::Body(Bytes::new());
    }
    let mut reading = BodyRead { incomplete: true };
    let mut collected = Vec::new();
    let read = async {
        loop {
            match body.frame().await {
                Some(Ok(frame)) => {
                    let Ok(data) = frame.into_data() else { continue };
                    let read = collected.len().saturating_add(data.len());
                    if read > options.max_body {
                        return Collected::TooLarge(read);
                    }
                    if !held.reserve(data.len(), options.max_body_memory) {
                        return Collected::Busy(read);
                    }
                    collected.extend_from_slice(&data);
                }
                Some(Err(_)) => return Collected::Failed,
                None => return Collected::Body(Bytes::new()),
            }
        }
    };
    let result = match utopia_async::timeout(options.body_read_timeout, read).await {
        Ok(Collected::Body(_)) => Collected::Body(Bytes::from(collected)),
        Ok(other) => other,
        Err(_) => Collected::Failed,
    };
    reading.incomplete = matches!(result, Collected::Failed);
    result
}

/// Reads and drops what is left of a rejected body, `read` bytes in, until
/// it ends, `drain_limit` bytes were read or `drain_timeout` passed. Past a
/// bound the connection closes once the answer is written.
async fn drain(body: &mut Incoming, mut read: usize, options: &ServerOptions) {
    let rest = async {
        while read <= options.drain_limit {
            match body.frame().await {
                Some(Ok(frame)) => read = read.saturating_add(frame.data_ref().map_or(0, Bytes::len)),
                Some(Err(_)) | None => return,
            }
        }
    };
    let _ = utopia_async::timeout(options.drain_timeout, rest).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyper::rt::Timer;

    #[utopia_async::test]
    async fn each_header_read_uses_its_own_deadline() {
        let (timer, _) = HeaderTimer::new(Duration::from_secs(30), Duration::from_secs(30));
        let now = std::time::Instant::now();
        let mut first = timer.sleep_until(now + Duration::from_millis(30));
        assert!(futures_util::poll!(&mut first).is_pending());
        drop(first);

        let mut next = timer.sleep_until(now + Duration::from_secs(5));
        assert!(utopia_async::timeout(Duration::from_millis(80), &mut next).await.is_err());
        drop(next);

        let shorter = timer.sleep_until(std::time::Instant::now() + Duration::from_millis(20));
        utopia_async::timeout(Duration::from_secs(1), shorter).await.unwrap();
    }
}
