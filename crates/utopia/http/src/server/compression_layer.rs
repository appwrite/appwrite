use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};
use std::time::Instant;

use tower::{Layer, Service};

use crate::{Compression, Request, Response};

/// The staged body size, in bytes, above which [`CompressionLayer`] compresses on the blocking
/// pool: gzip takes about 2 ms for 64 KiB, Brotli at quality 4 about half a millisecond, and
/// the trip to the pool a few microseconds.
const BLOCKING_COMPRESSION_SIZE: usize = 64 * 1024;

/// Large bodies compressed on the blocking pool at once: one per CPU, so bodies finishing
/// together wait for a CPU (without holding a runtime thread) rather than each taking a thread
/// of their own and competing with the runtime's.
fn compressions() -> &'static utopia_async::sync::Semaphore {
    static COMPRESSIONS: OnceLock<utopia_async::sync::Semaphore> = OnceLock::new();
    COMPRESSIONS.get_or_init(|| {
        utopia_async::sync::Semaphore::new(std::thread::available_parallelism().map_or(1, |cpus| cpus.get()))
    })
}

/// [`Response::flush`] on the blocking pool, holding one of the [`compressions`] permits. Its
/// own boxed future, taking `response` out of the caller's (left empty), so the requests that
/// flush in place keep a small poll frame.
#[inline(never)]
fn flush_off_thread(response: &mut Response) -> Pin<Box<dyn Future<Output = Response> + Send>> {
    let mut response = std::mem::replace(response, Response::no_content_response());
    Box::pin(async move {
        // The job holds the permit: a request cancelled while it runs still counts.
        let permit = compressions().acquire().await;
        let flushed = utopia_async::spawn_blocking(move || {
            let _permit = permit;
            response.flush();
            response
        });
        match flushed.await {
            Ok(response) => response,
            Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
            // The job was cancelled (the runtime shutting down): the response is lost, so the
            // request gets the 500 of a failed handler, and its connection closes.
            Err(error) => {
                tracing::error!(%error, "response compression was cancelled");
                let mut failed = Response::new();
                failed.set_status(http::StatusCode::INTERNAL_SERVER_ERROR);
                failed.add_header("connection", "close");
                // Sent with an empty body: `flush()` commits headers only for a staged body, and
                // this response has none, so the close header would not reach the client.
                failed.send(b"");
                failed
            }
        }
    })
}

/// A [`tower::Layer`] that sends the inner service's [`Response`] the way
/// [`Response::send`] does: compressed when the request's `Accept-Encoding`
/// and the [`Compression`] settings allow it, with `X-Debug-Speed` measured
/// from the request's arrival at this layer, and its staged body flushed.
///
/// A response the inner service already sent is left as it is. A body larger than
/// `BLOCKING_COMPRESSION_SIZE` (64 KiB) is compressed on the blocking pool, one per CPU at a
/// time, so the time it takes (tens of milliseconds a megabyte) does not hold up the other
/// requests on the runtime thread; the bytes are the same.
///
/// PHP: `Http::run()` handing the request's `Accept-Encoding` and the
/// application's compression settings to the response before `send()`.
#[derive(Debug, Clone)]
pub struct CompressionLayer {
    settings: Arc<Compression>,
}

impl CompressionLayer {
    /// A layer compressing with `settings` (disabled settings only flush).
    pub fn new(settings: Compression) -> Self {
        Self { settings: Arc::new(settings) }
    }
}

impl<S> Layer<S> for CompressionLayer {
    type Service = Compressed<S>;

    fn layer(&self, inner: S) -> Self::Service {
        Compressed { inner, settings: self.settings.clone() }
    }
}

/// The service [`CompressionLayer`] wraps around an inner one.
#[derive(Debug, Clone)]
pub struct Compressed<S> {
    inner: S,
    settings: Arc<Compression>,
}

impl<S> Service<Request> for Compressed<S>
where
    S: Service<Request, Response = Response>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Response, S::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), S::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let started = Instant::now();
        let accept = request.header_line_or("accept-encoding", "");
        let settings = self.settings.clone();
        let response = self.inner.call(request);
        Box::pin(async move {
            let mut response = response.await?;
            response.set_started(started);
            response.set_compression(&accept, &settings);
            if !response.compresses_staged_over(BLOCKING_COMPRESSION_SIZE) {
                response.flush();
                return Ok(response);
            }
            Ok(flush_off_thread(&mut response).await)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use http_body_util::BodyExt;
    use tower::{Layer, Service};

    use super::{BLOCKING_COMPRESSION_SIZE, CompressionLayer};
    use crate::{Compression, Request, Response, StatusCode};

    /// Answers with `body` as text.
    #[derive(Clone)]
    struct Text(bytes::Bytes);

    impl Service<Request> for Text {
        type Response = Response;
        type Error = Infallible;
        type Future = std::future::Ready<Result<Response, Infallible>>;

        fn poll_ready(&mut self, _: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Infallible>> {
            std::task::Poll::Ready(Ok(()))
        }

        fn call(&mut self, _: Request) -> Self::Future {
            std::future::ready(Ok(Response::text_bytes(StatusCode::OK, self.0.clone())))
        }
    }

    /// The headers a client relies on, and the body.
    async fn sent(response: Response) -> (Vec<(String, String)>, bytes::Bytes) {
        let response = response.into_http();
        let headers = ["content-encoding", "content-length", "vary", "x-utopia-compression"]
            .iter()
            .map(|name| {
                let value = response.headers().get(*name).map(|v| v.to_str().unwrap().to_owned());
                ((*name).to_owned(), value.unwrap_or_default())
            })
            .collect();
        (headers, response.into_body().collect().await.unwrap().to_bytes())
    }

    /// A body compressed on the blocking pool is the one `send()` writes in place, with the
    /// same headers, for bodies on either side of the size that moves it there.
    #[utopia_async::test(threads = 2)]
    async fn a_large_body_is_compressed_as_send_compresses_it() {
        let settings = Compression::default();
        for size in [4 * 1024, BLOCKING_COMPRESSION_SIZE + 1, 1024 * 1024] {
            let body: String = (0..size).map(|i| char::from(b'a' + ((i * 7 + i / 13) % 26) as u8)).collect();
            let body = bytes::Bytes::from(body);
            for accept in ["gzip, deflate, br, zstd", "br", "deflate", "zstd", "identity", ""] {
                let mut inline = Response::text_bytes(StatusCode::OK, body.clone());
                inline.set_compression(accept, &settings);
                inline.flush();

                let mut service = CompressionLayer::new(settings.clone()).layer(Text(body.clone()));
                let request = Request::new("GET", "/", vec![("accept-encoding", accept)], bytes::Bytes::new());
                let layered = service.call(request).await.unwrap();

                let (expected, layered) = (sent(inline).await, sent(layered).await);
                assert_eq!(expected, layered, "{size} bytes, {accept:?}");
                assert_eq!(!expected.0[0].1.is_empty(), !matches!(accept, "identity" | ""), "{accept:?}");
            }
        }
    }

    /// How many turns another task on the runtime gets while the layer sends a `size`-byte body.
    async fn turns_while_sending(size: usize) -> usize {
        let turns = Arc::new(AtomicUsize::new(0));
        let counting = turns.clone();
        let other = utopia_async::spawn(async move {
            loop {
                counting.fetch_add(1, Ordering::SeqCst);
                utopia_async::yield_now().await;
            }
        });
        let body = bytes::Bytes::from("appwrite ".repeat(size / 9));
        let mut service = CompressionLayer::new(Compression::default()).layer(Text(body));
        let request = Request::new("GET", "/", vec![("accept-encoding", "gzip")], bytes::Bytes::new());
        let before = turns.load(Ordering::SeqCst);
        let _ = service.call(request).await.unwrap();
        let during = turns.load(Ordering::SeqCst) - before;
        other.abort();
        during
    }

    /// On a single-threaded runtime, other tasks run while a large body is compressed: it is
    /// compressed off the runtime's thread. A small one is compressed in place.
    #[utopia_async::test]
    async fn other_tasks_run_while_a_large_body_is_compressed() {
        assert!(turns_while_sending(BLOCKING_COMPRESSION_SIZE * 4).await > 0);
        assert_eq!(turns_while_sending(4 * 1024).await, 0);
    }
}
