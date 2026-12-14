use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use bytes::Bytes;
use http_body_util::BodyExt;
use tower::Service;

use crate::Request;
use crate::Response;
use crate::http::Http;
use crate::response::{Aborted, Body, Stream, head_response};

/// Serves an [`Http`] application as a [`tower::Service`]: each request runs
/// [`Http::run`] in a fresh context.
#[derive(Clone)]
pub struct App(
    /// The application.
    pub Arc<Http>,
);

impl Service<Request> for App {
    type Response = http::Response<Body>;
    type Error = Infallible;
    type Future = Pin<Box<dyn Future<Output = Result<http::Response<Body>, Infallible>> + Send>>;

    /// Always ready: the server bounds the requests in flight.
    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let app = self.clone();
        Box::pin(async move { Ok(app.respond(request).await) })
    }
}

impl App {
    /// Runs the request in its own task and answers as soon as the head is
    /// sent: chunks written with [`Response::chunk`] reach the client as
    /// they are written.
    async fn respond(self, request: Request) -> http::Response<Body> {
        let http = self.0;
        let (head_tx, head_rx) = utopia_async::sync::oneshot::channel();
        let (body_tx, mut body_rx) = utopia_async::sync::mpsc::unbounded_channel::<Result<Bytes, Aborted>>();
        utopia_async::spawn(async move {
            let context = http.context();
            let mut response = Response::new();
            response.attach(Stream { head: Some(head_tx), body: Some(body_tx) });
            if let Err(error) = http.run(&request, &mut response, &context).await {
                tracing::error!(%error, class = error.php_class(), "request failed");
                if !response.wire().ended && response.wire().status.is_none() {
                    response.set_status(http::StatusCode::INTERNAL_SERVER_ERROR);
                    response.force_status();
                }
            }
            response.finish();
        });
        match head_rx.await {
            Ok(head) if head.body.is_some() => {
                let body =
                    http_body_util::Full::new(head.body.unwrap_or_default()).map_err(|never| match never {}).boxed();
                head_response(head.status, &head.headers, &head.cookies, body)
            }
            Ok(head) => {
                let frames = futures_util::stream::unfold(body_rx, |mut rx| async move {
                    let chunk = rx.recv().await?;
                    if chunk.is_err() {
                        // Pending once, so hyper flushes the chunks already written
                        // before the error closes the connection.
                        utopia_async::task::yield_now().await;
                    }
                    Some((chunk.map(hyper::body::Frame::data), rx))
                });
                let body = http_body_util::BodyExt::boxed(http_body_util::StreamBody::new(frames));
                head_response(head.status, &head.headers, &head.cookies, body)
            }
            Err(_) => {
                body_rx.close();
                let mut failed = Response::new();
                failed.set_status(http::StatusCode::INTERNAL_SERVER_ERROR);
                failed.force_status();
                failed.into_http()
            }
        }
    }
}
