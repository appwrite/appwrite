//! The steps around the request lifecycle that need no request context, as
//! tower layers. [`super::Platform::into_service`] composes them; the
//! ordered steps sharing the [`super::Context`] stay in [`super::lifecycle`].

use std::convert::Infallible;
use std::sync::Arc;
use std::task::{Context, Poll};

use futures_util::future::{Either, Ready, ready};
use http::Method;
use tower::{Layer, Service};
use utopia_http::{Request, Response};

use super::hooks::{error, preflight, shutdown};
use super::{BoxFuture, State};

/// In shadow mode, answers any method but `GET` and `HEAD` with a 405
/// before anything else runs ([`crate::shadow`]); otherwise the inner
/// service answers.
#[derive(Clone)]
pub(super) struct ShadowLayer {
    state: Arc<State>,
}

impl ShadowLayer {
    pub(super) fn new(state: Arc<State>) -> Self {
        Self { state }
    }
}

impl<S> Layer<S> for ShadowLayer {
    type Service = ShadowOnly<S>;

    fn layer(&self, inner: S) -> ShadowOnly<S> {
        ShadowOnly { inner, state: self.state.clone() }
    }
}

#[derive(Clone)]
pub(super) struct ShadowOnly<S> {
    inner: S,
    state: Arc<State>,
}

impl<S> Service<Request> for ShadowOnly<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
{
    type Response = Response;
    type Error = Infallible;
    type Future = Either<Ready<Result<Response, Infallible>>, S::Future>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        if self.state.is_shadow() && !crate::shadow::serves(request.method()) {
            let error = crate::Error::with_message(
                crate::ErrorType::GeneralNotImplemented,
                "Shadow mode serves GET and HEAD requests only.",
            );
            let mut response = error::error_response(&self.state, &error);
            response.set("allow", "GET, HEAD");
            // As [`NoCacheLayer`] marks every error: this one never reaches it.
            response.set("cache-control", "no-cache, no-store, must-revalidate");
            response.set("expires", "0");
            response.set("pragma", "no-cache");
            return Either::Left(ready(Ok(response)));
        }
        Either::Right(self.inner.call(request))
    }
}

/// Answers `OPTIONS` with the CORS preflight alone; any other request goes
/// to the inner service.
///
/// PHP: `Http::options()` (`app/controllers/general.php`), which runs
/// instead of the route and its hooks.
#[derive(Clone)]
pub(super) struct PreflightLayer {
    state: Arc<State>,
}

impl PreflightLayer {
    pub(super) fn new(state: Arc<State>) -> Self {
        Self { state }
    }
}

impl<S> Layer<S> for PreflightLayer {
    type Service = Preflight<S>;

    fn layer(&self, inner: S) -> Preflight<S> {
        Preflight { inner, state: self.state.clone() }
    }
}

#[derive(Clone)]
pub(super) struct Preflight<S> {
    inner: S,
    state: Arc<State>,
}

impl<S> Service<Request> for Preflight<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
{
    type Response = Response;
    type Error = Infallible;
    type Future = Either<Ready<Result<Response, Infallible>>, S::Future>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        if request.method() == Method::OPTIONS {
            return Either::Left(ready(Ok(preflight::preflight(&self.state, &request))));
        }
        Either::Right(self.inner.call(request))
    }
}

/// Schedules the shutdown hooks a successful `api` request prepared
/// ([`shutdown::Job`], in the response's extensions) once the response is
/// compressed: the usage metrics count the bytes sent. Onboarding and the
/// cache write finish before the response is returned; the rest runs in
/// the background.
///
/// PHP: the `Http::shutdown()` hooks, after `$response->send()`.
#[derive(Clone)]
pub(super) struct ShutdownLayer;

impl<S> Layer<S> for ShutdownLayer {
    type Service = Shutdown<S>;

    fn layer(&self, inner: S) -> Shutdown<S> {
        Shutdown { inner }
    }
}

#[derive(Clone)]
pub(super) struct Shutdown<S> {
    inner: S,
}

impl<S> Service<Request> for Shutdown<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = BoxFuture<'static, Result<Response, Infallible>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let response = self.inner.call(request);
        Box::pin(async move {
            let mut response = response.await?;
            if let Some(job) = response.extensions_mut().remove::<shutdown::Job>() {
                job.schedule(response.size()).await;
            }
            Ok(response)
        })
    }
}

/// Keeps clients and proxies from caching an error: `Cache-Control`,
/// `Expires` and `Pragma`, over any the response set.
///
/// PHP: the error hook (`app/controllers/general.php`).
#[derive(Clone)]
pub(super) struct NoCacheLayer;

impl<S> Layer<S> for NoCacheLayer {
    type Service = NoCache<S>;

    fn layer(&self, inner: S) -> NoCache<S> {
        NoCache { inner }
    }
}

#[derive(Clone)]
pub(super) struct NoCache<S> {
    inner: S,
}

impl<S> Service<Request> for NoCache<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = BoxFuture<'static, Result<Response, Infallible>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let response = self.inner.call(request);
        Box::pin(async move {
            let mut response = response.await?;
            if response.status().as_u16() >= 400 {
                response.set("cache-control", "no-cache, no-store, must-revalidate");
                response.set("expires", "0");
                response.set("pragma", "no-cache");
            }
            Ok(response)
        })
    }
}
