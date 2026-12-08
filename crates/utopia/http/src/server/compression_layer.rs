use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

use tower::{Layer, Service};

use crate::{Compression, Request, Response};

/// A [`tower::Layer`] that sends the inner service's [`Response`] the way
/// [`Response::send`] does: compressed when the request's `Accept-Encoding`
/// and the [`Compression`] settings allow it, with `X-Debug-Speed` measured
/// from the request's arrival at this layer, and its staged body flushed.
///
/// A response the inner service already sent is left as it is.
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
            response.flush();
            Ok(response)
        })
    }
}
