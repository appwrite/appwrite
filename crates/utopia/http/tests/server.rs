//! The hyper server end to end: an [`Http`] application on a socket.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use tower::{Layer, Service, ServiceBuilder};
use utopia_async::io::{AsyncReadExt, AsyncWriteExt};
use utopia_async::net::{TcpListener, TcpStream};
use utopia_http::{
    App, Compression, CompressionLayer, Cookie, Http, Param, Request, Response, ServerOptions, StatusCode,
    serve_listener,
};

fn app() -> Http {
    let mut http = Http::new("UTC");
    let _ = http.get("/").unwrap().inject("response").action(async |s| {
        s.response.add_cookie(Cookie { name: "Session".into(), value: Some("a b".into()), ..Default::default() });
        s.response.text("Hello World!");
    });
    let _ = http
        .get("/value/:value")
        .unwrap()
        .param("value", Param::new(serde_json::Value::from(""), utopia_validators::object::Text::new(64), ""))
        .inject("response")
        .action(async |s| {
            let v = s.param("value").and_then(|v| v.as_str()).unwrap_or("").to_owned();
            s.response.send(v.as_bytes());
        });
    let _ = http.get("/chunked").unwrap().inject("response").action(async |s| {
        let _ = s.response.chunk(b"Hello ", false);
        utopia_async::sleep(Duration::from_millis(50)).await;
        let _ = s.response.chunk(b"World!", true);
    });
    let _ = http.get("/aborted").unwrap().inject("response").action(async |s| {
        let _ = s.response.chunk(b"prefix", false);
        s.response.abort();
        let _ = s.response.chunk(b"ignored", true);
    });
    let _ = http.get("/empty-final").unwrap().inject("response").action(async |s| {
        let _ = s.response.chunk(b"prefix", false);
        let _ = s.response.chunk(b"", true);
    });
    let _ = http.get("/slow").unwrap().inject("response").action(async |s| {
        utopia_async::sleep(Duration::from_millis(300)).await;
        s.response.send(b"slow");
    });
    let _ = http.get("/silent").unwrap();
    http
}

async fn request(port: u16, raw: impl AsRef<str>) -> String {
    let raw = raw.as_ref();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream.write_all(raw.as_bytes()).await.unwrap();
    let mut out = Vec::new();
    // An aborted response may end in a reset: what arrived before it counts.
    let mut buffer = [0u8; 4096];
    while let Ok(read) = stream.read(&mut buffer).await {
        if read == 0 {
            break;
        }
        out.extend_from_slice(&buffer[..read]);
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[utopia_async::test(threads = 2)]
async fn serves_an_application() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let options = ServerOptions { max_concurrency: 2, ..ServerOptions::default() };
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server = utopia_async::spawn(serve_listener(listener, App(Arc::new(app())), options, async {
        let _ = stopped.await;
    }));

    let get = |path: &str| format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");

    let hello = request(port, &get("/")).await;
    assert!(hello.starts_with("HTTP/1.1 200 OK\r\n"), "{hello}");
    assert!(hello.contains("Content-Type: text/plain; charset=UTF-8\r\n"), "title-case names: {hello}");
    assert!(hello.contains("Set-Cookie: session=a+b\r\n"), "{hello}");
    assert!(hello.contains("X-Debug-Speed: "), "{hello}");
    assert!(hello.ends_with("Hello World!"), "{hello}");

    let value = request(port, &get("/value/123")).await;
    assert!(value.ends_with("\r\n\r\n123"), "{value}");

    let chunked = request(port, &get("/chunked")).await;
    assert!(chunked.contains("Transfer-Encoding: chunked\r\n"), "{chunked}");
    assert!(chunked.contains("6\r\nHello \r\n6\r\nWorld!\r\n0\r\n\r\n"), "{chunked}");

    let aborted = request(port, &get("/aborted")).await;
    assert!(aborted.contains("6\r\nprefix\r\n"), "{aborted}");
    assert!(!aborted.contains("0\r\n\r\n") && !aborted.contains("ignored"), "no terminal chunk: {aborted}");

    let empty_final = request(port, &get("/empty-final")).await;
    assert!(empty_final.contains("6\r\nprefix\r\n0\r\n\r\n"), "{empty_final}");

    let head = request(port, "HEAD / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await;
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n") && !head.contains("Hello"), "{head}");

    let missing = request(port, &get("/missing")).await;
    assert!(missing.starts_with("HTTP/1.1 200 OK\r\n"), "no error hook: Swoole ends the response: {missing}");

    let silent = request(port, &get("/silent")).await;
    assert!(silent.starts_with("HTTP/1.1 200 OK\r\n"), "{silent}");

    // Past max_concurrency, requests get a 503, including one that still has a body to send.
    let slow = utopia_async::spawn(request(port, get("/slow")));
    let slow2 = utopia_async::spawn(request(port, get("/slow")));
    utopia_async::sleep(Duration::from_millis(100)).await;
    let busy = request(port, &get("/")).await;
    assert!(busy.starts_with("HTTP/1.1 503 Service Unavailable\r\n"), "{busy}");
    let posted =
        request(port, "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello")
            .await;
    assert!(posted.starts_with("HTTP/1.1 503 Service Unavailable\r\n"), "{posted}");
    assert!(slow.await.unwrap().ends_with("slow"));
    assert!(slow2.await.unwrap().ends_with("slow"));

    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

/// Sends `head` and `body`, then keeps the connection open without sending
/// the rest: what arrives within `wait`.
async fn stalled(port: u16, head: &str, body: &[u8], wait: Duration) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(body).await.unwrap();
    let mut out = Vec::new();
    let mut buffer = [0u8; 4096];
    let _ = utopia_async::timeout(wait, async {
        while let Ok(read) = stream.read(&mut buffer).await {
            if read == 0 {
                break;
            }
            out.extend_from_slice(&buffer[..read]);
        }
    })
    .await;
    String::from_utf8_lossy(&out).into_owned()
}

#[utopia_async::test(threads = 2)]
async fn bounds_request_bodies() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let options = ServerOptions {
        max_body: 16,
        max_body_memory: 24,
        body_read_timeout: Duration::from_millis(300),
        drain_limit: 64,
        drain_timeout: Duration::from_millis(300),
        ..ServerOptions::default()
    };
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server = utopia_async::spawn(serve_listener(listener, App(Arc::new(app())), options, async {
        let _ = stopped.await;
    }));
    let post = |length: usize| {
        format!("POST / HTTP/1.1\r\nHost: localhost\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n")
    };

    // A body past max_body that is all sent is read to the end and answered 413.
    let large = request(port, format!("{}{}", post(40), "x".repeat(40))).await;
    assert!(large.starts_with("HTTP/1.1 413 Payload Too Large\r\n"), "{large}");

    // A client that stops sending an oversized body still gets its 413 after the drain timeout.
    let started = std::time::Instant::now();
    let trickled = stalled(port, &post(1_000_000), &[b'x'; 32], Duration::from_secs(5)).await;
    assert!(trickled.starts_with("HTTP/1.1 413 Payload Too Large\r\n"), "{trickled}");
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());

    // An accepted body that is not sent in time closes the connection.
    let started = std::time::Instant::now();
    let slow = stalled(port, &post(10), b"abc", Duration::from_secs(5)).await;
    assert!(!slow.starts_with("HTTP/1.1 200"), "{slow}");
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());

    // Bodies held in memory together are bounded: a second body past the budget is a 503.
    let holding = utopia_async::spawn(async move {
        stalled(port, &post(16), &[b'x'; 15], Duration::from_millis(250)).await;
    });
    utopia_async::sleep(Duration::from_millis(100)).await;
    let over = request(port, format!("{}{}", post(16), "y".repeat(16))).await;
    assert!(over.starts_with("HTTP/1.1 503 Service Unavailable\r\n"), "{over}");
    holding.await.unwrap();
    utopia_async::sleep(Duration::from_millis(400)).await;
    let after = request(port, format!("{}{}", post(16), "y".repeat(16))).await;
    assert!(!after.starts_with("HTTP/1.1 503"), "the budget is released: {after}");

    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

/// A service that answers every request with its path, repeated to `size` bytes.
#[derive(Clone)]
struct Echo;

impl Service<Request> for Echo {
    type Response = Response;
    type Error = Infallible;
    type Future = std::future::Ready<Result<Response, Infallible>>;

    fn poll_ready(&mut self, _cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let size: usize = request.header_or_empty("x-size").parse().unwrap_or(0);
        let body = request.uri().repeat(size.div_ceil(request.uri().len().max(1)));
        std::future::ready(Ok(Response::text_bytes(StatusCode::OK, body)))
    }
}

/// A layer adding a header to the inner service's responses.
#[derive(Clone)]
struct Tag<S>(S);

impl<S> Service<Request> for Tag<S>
where
    S: Service<
            Request,
            Response = Response,
            Error = Infallible,
            Future = std::future::Ready<Result<Response, Infallible>>,
        >,
{
    type Response = Response;
    type Error = Infallible;
    type Future = std::future::Ready<Result<Response, Infallible>>;

    fn poll_ready(&mut self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> {
        self.0.poll_ready(cx)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let mut response = self.0.call(request).into_inner();
        if let Ok(response) = &mut response {
            response.add("x-tag", "inner");
        }
        std::future::ready(response)
    }
}

struct TagLayer;

impl<S> Layer<S> for TagLayer {
    type Service = Tag<S>;

    fn layer(&self, inner: S) -> Tag<S> {
        Tag(inner)
    }
}

#[utopia_async::test(threads = 2)]
async fn serves_a_tower_service() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let compression = Compression { enabled: true, min_size: 1024, supported: Vec::new() };
    let service = ServiceBuilder::new().layer(CompressionLayer::new(compression)).layer(TagLayer).service(Echo);
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server = utopia_async::spawn(serve_listener(listener, service, ServerOptions::default(), async {
        let _ = stopped.await;
    }));
    let get = |size: usize, accept: &str| {
        format!(
            "GET /echo HTTP/1.1\r\nHost: localhost\r\nX-Size: {size}\r\nAccept-Encoding: {accept}\r\nConnection: close\r\n\r\n"
        )
    };

    // Small bodies are sent as they are, with the layers' headers.
    let small = request(port, get(10, "gzip")).await;
    assert!(small.starts_with("HTTP/1.1 200 OK\r\n"), "{small}");
    assert!(small.contains("X-Tag: inner\r\n") && small.contains("X-Debug-Speed: "), "{small}");
    assert!(!small.contains("Content-Encoding"), "{small}");

    // Past the minimum size, the client's encoding is used.
    let large = request(port, get(4096, "gzip")).await;
    assert!(large.contains("Content-Encoding: gzip\r\n") && large.contains("Vary: Accept-Encoding\r\n"), "{large}");
    let plain = request(port, get(4096, "")).await;
    assert!(!plain.contains("Content-Encoding") && plain.ends_with("/echo"), "{plain}");

    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

/// Records that its request ran to the end, after a pause long enough for the client to leave.
#[derive(Clone)]
struct Finishes(Arc<std::sync::atomic::AtomicBool>);

impl Service<Request> for Finishes {
    type Response = Response;
    type Error = Infallible;
    type Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Response, Infallible>> + Send>>;

    fn poll_ready(&mut self, _cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, _request: Request) -> Self::Future {
        let done = self.0.clone();
        Box::pin(async move {
            utopia_async::sleep(Duration::from_millis(100)).await;
            done.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(Response::new())
        })
    }
}

#[utopia_async::test(threads = 2)]
async fn a_request_whose_client_leaves_still_runs_to_its_end() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server =
        utopia_async::spawn(serve_listener(listener, Finishes(done.clone()), ServerOptions::default(), async {
            let _ = stopped.await;
        }));

    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
    utopia_async::sleep(Duration::from_millis(20)).await;
    drop(stream);

    utopia_async::sleep(Duration::from_millis(300)).await;
    assert!(done.load(std::sync::atomic::Ordering::SeqCst), "the request stopped when its client left");

    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

/// The App handler runs independently. Its pending response must still
/// occupy a concurrency slot after the connection drops.
#[utopia_async::test(threads = 2)]
async fn disconnected_app_request_keeps_its_slot() {
    use utopia_async::sync::Notify;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let started = Arc::new(Notify::new());
    let finish = Arc::new(Notify::new());
    let mut http = Http::default();
    http.resources().set("started", started.clone());
    http.resources().set("finish", finish.clone());
    let _ = http.get("/wait").unwrap().inject("started").inject("finish").action(async |s| {
        s.resource::<Notify>("started").unwrap().notify_one();
        s.resource::<Notify>("finish").unwrap().notified().await;
    });
    let _ = http.get("/").unwrap();
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let options = ServerOptions { max_concurrency: 1, ..ServerOptions::default() };
    let server = utopia_async::spawn(serve_listener(listener, App(Arc::new(http)), options, async {
        let _ = stopped.await;
    }));

    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream.write_all(b"GET /wait HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
    utopia_async::timeout(Duration::from_secs(2), started.notified()).await.unwrap();
    drop(stream);
    utopia_async::sleep(Duration::from_millis(50)).await;
    let answer = request(port, "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await;
    assert!(answer.starts_with("HTTP/1.1 503 "), "{answer}");

    finish.notify_one();
    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

/// A held request sends the test its release handle. Closing the receiving
/// end without a release tells the test the handler future was dropped.
#[derive(Clone)]
struct Starts(utopia_async::sync::mpsc::UnboundedSender<utopia_async::sync::oneshot::Sender<()>>);

impl Service<Request> for Starts {
    type Response = Response;
    type Error = Infallible;
    type Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Response, Infallible>> + Send>>;

    fn poll_ready(&mut self, _cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let started = self.0.clone();
        Box::pin(async move {
            if request.uri() == "/wait" {
                let (release, waiting) = utopia_async::sync::oneshot::channel();
                started.send(release).unwrap();
                waiting.await.unwrap();
            }
            Ok(Response::new())
        })
    }
}

/// With `cancel_on_disconnect` (a shadow process), the request stops once its client leaves: its
/// future is dropped, so whatever it was waiting on (a database query) is dropped with it.
#[utopia_async::test(threads = 2)]
async fn a_request_whose_client_leaves_stops_with_cancel_on_disconnect() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let options = ServerOptions { cancel_on_disconnect: true, ..ServerOptions::default() };
    let (started, mut requests) = utopia_async::sync::mpsc::unbounded_channel();
    let service = Starts(started);
    let server = utopia_async::spawn(serve_listener(listener, service, options, async {
        let _ = stopped.await;
    }));

    utopia_async::timeout(Duration::from_secs(3), async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        stream.write_all(b"GET /wait HTTP/1.1\r\nHost: localhost\r\n\r\n").await.unwrap();
        let mut release = requests.recv().await.unwrap();
        assert!(!release.is_closed());
        drop(stream);
        release.closed().await;

        // A connected client completes through the same handler when released.
        let call = request(port, "GET /wait HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        let (answer, ()) = utopia_async::join!(call, async {
            requests.recv().await.unwrap().send(()).unwrap();
        });
        assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    })
    .await
    .expect("disconnected GET handler was not dropped or the next request stalled");

    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

/// Live POSTs can have committed work pending when the process receives SIGTERM.
/// The caller starts its publisher flush when serve_listener returns.
#[utopia_async::test(threads = 2)]
async fn shutdown_waits_for_an_in_flight_post_until_the_grace_expires() {
    for grace in [ServerOptions::default().shutdown_grace, Duration::ZERO] {
        utopia_async::timeout(Duration::from_secs(3), check_post_shutdown(grace))
            .await
            .expect("POST or shutdown stalled");
    }
}

async fn check_post_shutdown(shutdown_grace: Duration) {
    use utopia_async::sync::{mpsc, oneshot};

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let options = ServerOptions { shutdown_grace, ..ServerOptions::default() };
    let (started, mut requests) = mpsc::unbounded_channel();
    let (stop, stopped) = oneshot::channel();
    let (draining, drain_started) = oneshot::channel();
    let (returned, mut done) = oneshot::channel();
    let server = async {
        serve_listener(listener, Starts(started), options, async {
            stopped.await.unwrap();
            draining.send(()).unwrap();
        })
        .await
        .unwrap();
        returned.send(()).unwrap();
    };
    let client = request(
        port,
        "POST /wait HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
    );
    let control = async {
        let release = requests.recv().await.unwrap();
        stop.send(()).unwrap();
        drain_started.await.unwrap();
        // Keep the handler blocked until the server has entered its drain.
        // With no grace the caller can start flushing before the POST finishes.
        if shutdown_grace.is_zero() {
            done.await.unwrap();
            release.send(()).unwrap();
        } else {
            assert!(utopia_async::timeout(Duration::from_millis(60), &mut done).await.is_err());
            // The original POST still owns its socket, but a new client must
            // fail at connect instead of waiting for the grace period to end.
            let error = TcpStream::connect(("127.0.0.1", port)).await.expect_err("listener still open");
            assert_eq!(error.kind(), std::io::ErrorKind::ConnectionRefused);
            release.send(()).unwrap();
            done.await.unwrap();
        }
    };
    let ((), answer, ()) = utopia_async::join!(server, client, control);
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
}

/// A shadow POST holds both a concurrency slot and its body until the handler drops.
#[utopia_async::test(threads = 2)]
async fn a_disconnected_post_releases_its_slot_and_body_budget() {
    let body = r#"{"state":{},"ids":["execution"],"body":"{\"async\":true}"}"#;
    // Leave room for a second request under exactly one limit at a time.
    check_post_drain(body, 1, 2 * body.len()).await;
    check_post_drain(body, 2, body.len()).await;
}

async fn check_post_drain(body: &str, max_concurrency: usize, max_body_memory: usize) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let post = |path: &str, connection: &str| {
        format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {connection}\r\n\r\n{body}",
            body.len()
        )
    };
    let options =
        ServerOptions { cancel_on_disconnect: true, max_concurrency, max_body_memory, ..ServerOptions::default() };
    let (started, mut requests) = utopia_async::sync::mpsc::unbounded_channel();
    let service = Starts(started);
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server = utopia_async::spawn(serve_listener(listener, service, options, async {
        let _ = stopped.await;
    }));

    utopia_async::timeout(Duration::from_secs(3), async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        stream.write_all(post("/wait", "keep-alive").as_bytes()).await.unwrap();
        let mut release = requests.recv().await.unwrap();
        let busy = request(port, post("/", "close")).await;
        assert!(busy.starts_with("HTTP/1.1 503 "), "{busy}");
        assert!(!release.is_closed());
        drop(stream);
        release.closed().await;

        // The outer dispatch guards may drop just after the handler.
        loop {
            let answer = request(port, post("/", "close")).await;
            if answer.starts_with("HTTP/1.1 200 OK\r\n") {
                break;
            }
            assert!(answer.starts_with("HTTP/1.1 503 "), "{answer}");
            utopia_async::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("disconnected POST did not return its slot and body budget");
    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

/// Panics on every request.
#[derive(Clone)]
struct Panics;

impl Service<Request> for Panics {
    type Response = Response;
    type Error = Infallible;
    type Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Response, Infallible>> + Send>>;

    fn poll_ready(&mut self, _cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> {
        std::task::Poll::Ready(Ok(()))
    }

    fn call(&mut self, _request: Request) -> Self::Future {
        Box::pin(async { panic!("the handler failed") })
    }
}

#[utopia_async::test(threads = 2)]
async fn a_handler_that_panics_is_a_500() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server = utopia_async::spawn(serve_listener(listener, Panics, ServerOptions::default(), async {
        let _ = stopped.await;
    }));

    let answer = request(port, "GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await;
    assert!(answer.starts_with("HTTP/1.1 500 Internal Server Error\r\n"), "{answer}");

    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

/// The same raw requests as SwooleRequestTest::testSizeCountsRequestHeaders.
#[utopia_async::test(threads = 2)]
async fn request_size_matches_php() {
    let mut http = Http::new("UTC");
    let _ = http.post("/size").unwrap().inject("response").action(async |s| {
        let size = s.request.size().to_string();
        s.response.send(size.as_bytes());
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server = utopia_async::spawn(serve_listener(listener, App(Arc::new(http)), ServerOptions::default(), async {
        let _ = stopped.await;
    }));

    let cases = [
        ("guest", &[][..], "application/json", "{}", 84),
        ("session", &["Cookie: a_session_p=abc%2Fdef; theme=dark"], "application/json", "{}", 126),
        ("key", &["X-Appwrite-Key: fixture"], "application/json", "{}", 108),
        ("repeated cookies", &["Cookie: a=b", "cookie: c=d"], "application/json", "{}", 101),
        ("empty cookie", &["Cookie:"], "application/json", "{}", 93),
        ("repeated header", &["X-Test: first", "X-Test: second"], "application/json", "{}", 106),
        ("repeated user agent", &["User-Agent: agent", "User-Agent: test"], "application/json", "{}", 101),
        ("padded value", &["X-Test:   a b"], "application/json", "{}", 96),
        ("body of 0", &[], "text/plain", "0", 76),
        ("form", &[], "application/x-www-form-urlencoded", "a=1&b=2", 106),
    ];
    for (name, headers, content_type, body, php) in cases {
        let headers: String = headers.iter().map(|header| format!("{header}\r\n")).collect();
        let raw = format!(
            "POST /size HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{headers}Content-Type: {content_type}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len(),
        );
        let answer = request(port, raw).await;
        assert!(answer.ends_with(&format!("\r\n\r\n{php}")), "{name}: {answer}");
    }

    let _ = stop.send(());
    server.await.unwrap().unwrap();
}

#[utopia_async::test(threads = 2)]
async fn after_send_waits_for_a_backpressured_socket() {
    #[derive(Clone)]
    struct Large(Arc<std::sync::atomic::AtomicBool>);
    use std::sync::atomic::Ordering;
    impl Service<Request> for Large {
        type Response = Response;
        type Error = Infallible;
        type Future = std::future::Ready<Result<Response, Infallible>>;

        fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> {
            std::task::Poll::Ready(Ok(()))
        }

        fn call(&mut self, _: Request) -> Self::Future {
            let sent = self.0.clone();
            let mut response = Response::text_bytes(StatusCode::OK, "x".repeat(16 * 1024 * 1024));
            response.after_send(async move { sent.store(true, Ordering::Release) });
            std::future::ready(Ok(response))
        }
    }

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let sent = Arc::default();
    let server =
        utopia_async::spawn(serve_listener(listener, Large(Arc::clone(&sent)), ServerOptions::default(), async {
            let _ = stopped.await;
        }));
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").await.unwrap();
    let mut head = [0u8; 256];
    stream.read_exact(&mut head).await.unwrap();
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    assert!(head.contains("\r\ncontent-length: 16777216\r\n"), "{head}");
    assert!(!head.contains("transfer-encoding"), "{head}");
    utopia_async::sleep(Duration::from_millis(50)).await;
    assert!(!sent.load(Ordering::Acquire));
    let mut buffer = [0u8; 8192];
    while stream.read(&mut buffer).await.unwrap() != 0 {}
    utopia_async::timeout(Duration::from_secs(2), async {
        while !sent.load(Ordering::Acquire) {
            utopia_async::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

/// How long the server keeps a connection that sent `sent` and, once that was answered,
/// `then`, up to `limit`.
async fn kept(port: u16, sent: &str, then: &str, limit: Duration) -> Duration {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream.write_all(sent.as_bytes()).await.unwrap();
    if !then.is_empty() {
        let mut answer = [0u8; 1024];
        assert!(stream.read(&mut answer).await.unwrap() > 0);
        utopia_async::sleep(Duration::from_millis(100)).await;
        stream.write_all(then.as_bytes()).await.unwrap();
    }
    let started = std::time::Instant::now();
    let mut buffer = [0u8; 1024];
    let closed = async { while stream.read(&mut buffer).await.is_ok_and(|read| read > 0) {} };
    let _ = utopia_async::time::timeout(limit, closed).await;
    started.elapsed()
}

#[utopia_async::test(threads = 2)]
async fn an_idle_connection_outlasts_the_time_to_read_headers() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let options = ServerOptions {
        header_read_timeout: Duration::from_millis(300),
        idle_timeout: Duration::from_millis(1500),
        ..ServerOptions::default()
    };
    let (stop, stopped) = utopia_async::sync::oneshot::channel::<()>();
    let server = utopia_async::spawn(serve_listener(listener, App(Arc::new(app())), options, async {
        let _ = stopped.await;
    }));
    let get = "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let limit = Duration::from_secs(5);

    // A connection that waits for its next request is kept for the idle time.
    let idle = kept(port, get, "", limit).await;
    assert!(idle > Duration::from_millis(1300) && idle < Duration::from_millis(2500), "{idle:?}");

    // A new connection that sends nothing is kept as long.
    let silent = kept(port, "", "", limit).await;
    assert!(silent > Duration::from_millis(1300) && silent < Duration::from_millis(2500), "{silent:?}");

    // A request whose headers have begun has the header time, not the idle time.
    let begun = kept(port, "GET / HTTP/1.1\r\nHost: loc", "", limit).await;
    assert!(begun < Duration::from_millis(1000), "{begun:?}");

    // The same after an answered request on the connection.
    let second = kept(port, get, "GET / HTTP/1.1\r\nHost: loc", limit).await;
    assert!(second < Duration::from_millis(1000), "{second:?}");

    // A stop closes an idle connection at once.
    let waiting = utopia_async::spawn(kept(port, get, "", limit));
    utopia_async::sleep(Duration::from_millis(200)).await;
    let _ = stop.send(());
    let stopped = std::time::Instant::now();
    server.await.unwrap().unwrap();
    assert!(waiting.await.unwrap() < Duration::from_millis(1000));
    assert!(stopped.elapsed() < Duration::from_millis(500), "{:?}", stopped.elapsed());
}
