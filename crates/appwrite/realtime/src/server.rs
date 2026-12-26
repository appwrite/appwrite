//! The listener: accepts connections, answers the health check and upgrades a WebSocket
//! handshake, until the process is told to stop.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine;
use http::header::{CONNECTION, SEC_WEBSOCKET_ACCEPT, SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_VERSION, UPGRADE};
use http::{Method, Request, Response, StatusCode};
use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use sha1::{Digest, Sha1};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use utopia_async::signal::{Kind, Signal};

use appwrite_core::platform::State;

use crate::connection;
use crate::drain::{Registry, drain};
use crate::events;
use crate::index::Index;
use crate::open::open;
use crate::owners::Owners;

/// What the container's check asks, answered to loopback callers only.
pub(crate) const HEALTH_PATH: &str = "/v1/realtime/health";
/// RFC 6455's key suffix for `Sec-WebSocket-Accept`.
const ACCEPT_SUFFIX: &[u8] = b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const WEBSOCKET: &str = "websocket";
const VERSION: &str = "13";
/// How long a client has to send its request's headers.
const HEADERS: Duration = Duration::from_secs(10);
const ACCEPT_RETRY: Duration = Duration::from_millis(10);
/// A failing accept is logged at most this often.
const ACCEPT_WARNING: Duration = Duration::from_secs(1);

pub(crate) struct Options {
    pub(crate) address: SocketAddr,
    /// The time the closes are spread over once the server stops.
    pub(crate) drain: Duration,
}

pub(crate) struct Server {
    pub(crate) state: Arc<State>,
    pub(crate) registry: Arc<Registry>,
    pub(crate) index: Arc<Index>,
    owners: Arc<Owners>,
    stopping: AtomicBool,
}

/// One message for each stop signal the process gets (`SIGTERM` or Ctrl-C).
pub(crate) fn signals() -> mpsc::Receiver<()> {
    let (sender, receiver) = mpsc::channel(2);
    tokio::spawn(async move {
        let mut terminate = Signal::new(Kind::Terminate).expect("SIGTERM handler");
        loop {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = utopia_async::signal::ctrl_c() => {}
            }
            if sender.send(()).await.is_err() {
                break;
            }
        }
    });
    receiver
}

/// Serves until the first of `stops`, then takes no new connection and closes the open ones
/// spread over the drain time. A second stop closes them at once.
pub(crate) async fn serve(options: Options, state: Arc<State>, mut stops: mpsc::Receiver<()>) -> std::io::Result<()> {
    let listener = TcpListener::bind(options.address).await?;
    let server = Arc::new(Server {
        state,
        registry: Arc::new(Registry::default()),
        index: Arc::new(Index::default()),
        owners: Arc::new(Owners::default()),
        stopping: AtomicBool::new(false),
    });
    let events = tokio::spawn(events::keep(server.state.clone(), server.index.clone()));
    let sdk = tokio::spawn(events::sdk_checks(server.state.clone(), server.index.clone()));
    let mut warned = None;
    loop {
        let (stream, remote) = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok(accepted) => accepted,
                Err(error) => {
                    // Without free file descriptors every retry fails.
                    if warned.is_none_or(|at: Instant| at.elapsed() >= ACCEPT_WARNING) {
                        tracing::warn!(%error, "accept failed");
                        warned = Some(Instant::now());
                    }
                    tokio::time::sleep(ACCEPT_RETRY).await;
                    continue;
                }
            },
            _ = stops.recv() => break,
        };
        let _ = stream.set_nodelay(true);
        let server = server.clone();
        tokio::spawn(async move {
            let service = service_fn(move |request| {
                let server = server.clone();
                async move { Ok::<_, Infallible>(answer(&server, request, remote)) }
            });
            let connection = http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(HEADERS)
                .serve_connection(TokioIo::new(stream), service)
                .with_upgrades();
            if let Err(error) = connection.await {
                tracing::debug!(%error, "connection closed with error");
            }
        });
    }
    tracing::info!("stop signal received");
    server.stopping.store(true, Ordering::SeqCst);
    drop(listener);
    drain(&server.registry, options.drain, async {
        stops.recv().await;
    })
    .await;
    sdk.abort();
    events.abort();
    Ok(())
}

fn answer(server: &Arc<Server>, request: Request<Incoming>, remote: SocketAddr) -> Response<Full<Bytes>> {
    let stopping = server.stopping.load(Ordering::SeqCst);
    if request.uri().path() == HEALTH_PATH {
        return match (remote.ip().is_loopback(), stopping) {
            (false, _) => plain(StatusCode::NOT_FOUND),
            (true, true) => plain(StatusCode::SERVICE_UNAVAILABLE),
            (true, false) => plain(StatusCode::OK),
        };
    }
    let Some(accept) = handshake(&request) else {
        return plain(StatusCode::BAD_REQUEST);
    };
    // A request that was already on its way in when the listener closed is refused here. One
    // that is let in is among the open connections before its answer leaves.
    let Some(membership) = (!stopping).then(|| server.registry.join()).flatten() else {
        return plain(StatusCode::SERVICE_UNAVAILABLE);
    };
    let server = server.clone();
    let (parts, body) = request.into_parts();
    let client = utopia_http::Request::from_http(&parts, Bytes::new(), Some(remote));
    let request = Request::from_parts(parts, body);
    tokio::spawn(async move {
        // The upgraded stream starts with whatever hyper had read past the request.
        match hyper::upgrade::on(request).await {
            Ok(upgraded) => {
                let opening = open(&server.state, &client, &server.owners);
                connection::serve(TokioIo::new(upgraded), membership, &server.index, &server.state, opening).await;
            }
            Err(error) => tracing::debug!(%error, "upgrade failed"),
        }
    });
    let mut response = plain(StatusCode::SWITCHING_PROTOCOLS);
    let headers = response.headers_mut();
    headers.insert(UPGRADE, http::HeaderValue::from_static(WEBSOCKET));
    headers.insert(CONNECTION, http::HeaderValue::from_static("Upgrade"));
    if let Ok(accept) = http::HeaderValue::from_str(&accept) {
        headers.insert(SEC_WEBSOCKET_ACCEPT, accept);
    }
    response
}

/// The `Sec-WebSocket-Accept` value for `request`, when it is a WebSocket handshake.
fn handshake(request: &Request<Incoming>) -> Option<String> {
    let header = |name| request.headers().get(name).and_then(|value: &http::HeaderValue| value.to_str().ok());
    let upgrades = header(UPGRADE).is_some_and(|value| value.eq_ignore_ascii_case(WEBSOCKET));
    if request.method() != Method::GET || !upgrades || header(SEC_WEBSOCKET_VERSION) != Some(VERSION) {
        return None;
    }
    let key = header(SEC_WEBSOCKET_KEY)?;
    let mut digest = Sha1::new();
    digest.update(key.as_bytes());
    digest.update(ACCEPT_SUFFIX);
    Some(base64::engine::general_purpose::STANDARD.encode(digest.finalize()))
}

fn plain(status: StatusCode) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::new()));
    *response.status_mut() = status;
    response
}
