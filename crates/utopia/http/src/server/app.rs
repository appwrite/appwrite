use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use tower::Service;

use crate::Request;
use crate::Response;
use crate::http::Http;
use crate::response::{Body, Stream};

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
        utopia_async::spawn(async move {
            let context = http.context();
            let mut response = Response::new();
            response.attach(Stream { head: Some(head_tx), body: None });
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
            Ok(response) => response,
            Err(_) => {
                let mut failed = Response::new();
                failed.set_status(http::StatusCode::INTERNAL_SERVER_ERROR);
                failed.force_status();
                failed.into_http()
            }
        }
    }
}
