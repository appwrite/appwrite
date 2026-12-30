//! The steps around the request lifecycle that need no request context, as
//! tower layers. [`super::Platform::into_service`] composes them; the
//! ordered steps sharing the [`super::Context`] stay in [`super::lifecycle`].

use std::convert::Infallible;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use futures_util::future::{Either, Ready, ready};
use http::Method;
use tower::{Layer, Service};
use tracing::Instrument;
use utopia_http::{Request, Response};
use utopia_pools::Timings;

use super::hooks::init::router;
use super::hooks::{error, preflight, shutdown};
use super::{BoxFuture, State};
use crate::fallback::Fallback;
use crate::request_id;
use crate::telemetry::{self, HttpInstruments, Matched, Served};

/// Gives each request its ID ([`crate::request_id`]): the one it arrived with when valid, a new
/// one otherwise, set on the request for the layers, the routes and PHP ([`crate::fallback`]) and
/// echoed on the response. Outermost but for the access log ([`AccessLayer`]), which resolves
/// the same ID first, so every answer carries it. With `span`, the request runs
/// in a `request` span with its `request.id` and `project.id`, which the lines it logs carry.
#[derive(Clone)]
pub(super) struct RequestIdLayer {
    span: bool,
}

impl RequestIdLayer {
    pub(super) fn new(span: bool) -> Self {
        Self { span }
    }
}

impl<S> Layer<S> for RequestIdLayer {
    type Service = RequestId<S>;

    fn layer(&self, inner: S) -> RequestId<S> {
        RequestId { inner, span: self.span }
    }
}

#[derive(Clone)]
pub(super) struct RequestId<S> {
    inner: S,
    span: bool,
}

impl<S> Service<Request> for RequestId<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = BoxFuture<'static, Result<Response, Infallible>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, mut request: Request) -> Self::Future {
        let id = request_id::resolve(request.header(request_id::HEADER));
        request.set_request_id(request_id::HEADER, id.clone());
        let span = if self.span {
            // The project the request names; the one it resolves to is recorded once known.
            let project = request.header("x-appwrite-project").filter(|project| !project.is_empty());
            tracing::info_span!("request", request.id = %id, project.id = project)
        } else {
            tracing::Span::none()
        };
        let response = span.in_scope(|| self.inner.call(request));
        Box::pin(
            async move {
                let mut response = response.await?;
                response.set_header(request_id::HEADER, id);
                Ok(response)
            }
            .instrument(span),
        )
    }
}

/// Has the PHP API serve a request the inner service declined ([`crate::fallback`]); without a
/// fallback the refusal is the answer.
#[derive(Clone)]
pub(super) struct FallbackLayer {
    fallback: Option<Arc<Fallback>>,
}

impl FallbackLayer {
    pub(super) fn new(fallback: Option<Arc<Fallback>>) -> Self {
        Self { fallback }
    }
}

impl<S> Layer<S> for FallbackLayer {
    type Service = FallbackTo<S>;

    fn layer(&self, inner: S) -> FallbackTo<S> {
        FallbackTo { inner, fallback: self.fallback.clone() }
    }
}

#[derive(Clone)]
pub(super) struct FallbackTo<S> {
    inner: S,
    fallback: Option<Arc<Fallback>>,
}

impl<S> Service<Request> for FallbackTo<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = Either<S::Future, BoxFuture<'static, Result<Response, Infallible>>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let Some(fallback) = self.fallback.clone() else {
            return Either::Left(self.inner.call(request));
        };
        let start = Instant::now();
        // The request as it arrived: the inner service may rewrite its own.
        let original = request.clone();
        let response = self.inner.call(request);
        Either::Right(Box::pin(async move {
            let response = response.await?;
            if !Fallback::declined(&response) {
                return Ok(response);
            }
            Ok(fallback.forward(&original, response, start).await)
        }))
    }
}

/// In shadow mode, answers any method but `GET` and `HEAD` with a 405
/// before anything else runs ([`crate::shadow`]), unless the request may
/// be a dry run of a write ([`crate::shadow::may_dry_run`]), which
/// [`super::lifecycle::run`] decides once it knows the route; otherwise the
/// inner service answers.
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

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        if self.state.is_shadow() && !crate::shadow::serves(request.method()) && !crate::shadow::may_dry_run(&request) {
            return Either::Left(ready(Ok(shadow_refusal(&self.state))));
        }
        Either::Right(self.inner.call(request))
    }
}

/// In shadow mode, answers a request a long read of which was shed
/// ([`crate::shadow::shedding`]) with [`shed`], whatever the route made of the failure. Inside
/// [`TelemetryLayer`], so the request metrics record the status sent.
#[derive(Clone)]
pub(super) struct ShedLayer {
    shadow: bool,
}

impl ShedLayer {
    pub(super) fn new(shadow: bool) -> Self {
        Self { shadow }
    }
}

impl<S> Layer<S> for ShedLayer {
    type Service = Shed<S>;

    fn layer(&self, inner: S) -> Shed<S> {
        Shed { inner, shadow: self.shadow }
    }
}

#[derive(Clone)]
pub(super) struct Shed<S> {
    inner: S,
    shadow: bool,
}

impl<S> Service<Request> for Shed<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = Either<S::Future, BoxFuture<'static, Result<Response, Infallible>>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        if !self.shadow {
            return Either::Left(self.inner.call(request));
        }
        Either::Right(Box::pin(unless_shed(self.inner.call(request))))
    }
}

/// A shadow request's `response`, unless a long read of it was shed while it ran: then [`shed`]
/// of it, whatever the route made of the failure.
async fn unless_shed<F: Future<Output = Result<Response, Infallible>>>(response: F) -> Result<Response, Infallible> {
    match crate::shadow::shedding(response).await {
        (Ok(response), true) => Ok(shed(response)),
        (response, _) => response,
    }
}

/// The answer to a shadow request whose long read was shed: the server's busy answer, a 503
/// without a body, which the API counts as an `overload` and does not compare. It keeps the
/// headers of the route's `response` (CORS, security) and the route telemetry reads
/// ([`Matched`]), and is never cached. Nothing else of the response is kept: a dry run's pending
/// effects and shutdown job are dropped with it.
pub(super) fn shed(mut response: Response) -> Response {
    let mut shed = Response::with_body(http::StatusCode::SERVICE_UNAVAILABLE, "", bytes::Bytes::new());
    if let Some(matched) = response.extensions_mut().remove::<Matched>() {
        shed.extensions_mut().insert(matched);
    }
    for (name, values) in response.headers().iter() {
        if name.eq_ignore_ascii_case("content-length") || name.eq_ignore_ascii_case("content-type") {
            continue;
        }
        for value in values {
            shed.add_header(name, value.clone());
        }
    }
    shed.set("cache-control", "no-cache, no-store, must-revalidate");
    shed.set("expires", "0");
    shed.set("pragma", "no-cache");
    shed
}

/// Shadow mode's 405 for a request it does not serve.
pub(super) fn shadow_refusal(state: &State) -> Response {
    let error = crate::Error::with_message(
        crate::ErrorType::GeneralNotImplemented,
        "Shadow mode serves GET and HEAD requests only.",
    );
    let mut response = error::error_response(state, &error);
    response.set("allow", "GET, HEAD");
    // As [`NoCacheLayer`] marks every error: this one never reaches it.
    response.set("cache-control", "no-cache, no-store, must-revalidate");
    response.set("expires", "0");
    response.set("pragma", "no-cache");
    response
}

/// Answers `OPTIONS` with the CORS preflight alone; any other request, and
/// a preflight the router must see first (another host than the platform's),
/// goes to the inner service.
///
/// PHP: `Http::options()` (`app/controllers/general.php`), which runs
/// instead of the route and its hooks.
#[derive(Clone)]
pub(super) struct PreflightLayer {
    state: Arc<State>,
    routes: Arc<super::Routes>,
}

impl PreflightLayer {
    pub(super) fn new(state: Arc<State>, routes: Arc<super::Routes>) -> Self {
        Self { state, routes }
    }
}

impl<S> Layer<S> for PreflightLayer {
    type Service = Preflight<S>;

    fn layer(&self, inner: S) -> Preflight<S> {
        Preflight { inner, state: self.state.clone(), routes: self.routes.clone() }
    }
}

#[derive(Clone)]
pub(super) struct Preflight<S> {
    inner: S,
    state: Arc<State>,
    routes: Arc<super::Routes>,
}

impl<S> Service<Request> for Preflight<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
{
    type Response = Response;
    type Error = Infallible;
    type Future = Either<Ready<Result<Response, Infallible>>, S::Future>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        // Another host than the platform's goes through the router first
        // ([`super::lifecycle::run`]), as PHP's `Http::options()` runs it.
        if request.method() == Method::OPTIONS && !routed(&self.state, &request) {
            return Either::Left(ready(Ok(preflight::preflight(&self.state, &self.routes, &request))));
        }
        Either::Right(self.inner.call(request))
    }
}

/// Whether `general.php`'s router runs for `request`: its host is not one of the platform's, or it
/// overrides its host.
fn routed(state: &State, request: &Request) -> bool {
    let hostname = super::context::trusted_hostname(request, &state.config.trusted_proxies);
    !router::is_platform(state, &hostname) || router::overrides_host(request, state.config.development)
}

/// Schedules the shutdown hooks a successful `api` request prepared
/// ([`shutdown::Job`], in the response's extensions) once the response is
/// compressed: the usage metrics count the bytes sent. Onboarding and the
/// cache write finish before the response is returned; the rest runs in
/// the background. A dry run's hooks are recorded instead
/// ([`super::lifecycle::finish_dry_run`]).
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

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let response = self.inner.call(request);
        Box::pin(async move {
            let mut response = super::lifecycle::finish_dry_run(response.await?).await;
            if let Some(job) = response.extensions_mut().remove::<shutdown::Job>() {
                job.schedule(response.size()).await;
            }
            Ok(response)
        })
    }
}

/// Writes one access line for each request ([`telemetry::log_access`]), when the access log is
/// on. Outermost, so every request the API receives gets its line: one answered before the
/// telemetry layer (a CORS preflight) and one never answered (its client left, written as a
/// 499) included. It resolves the request's ID itself, which the [`RequestIdLayer`] inside keeps,
/// and writes the line outside the request's span, whose fields the line already has.
///
/// One request, one line: PHP's answer to a request this process sent on ([`crate::fallback`])
/// is this line's, marked `forwarded`; a shadow process writes none, as the live process logs
/// each request it gets a copy of. The HTTP server's own answers, given before a request reaches
/// the API (503 past the in-flight cap, 413 for a body over the limit), have the edge's line only.
#[derive(Clone)]
pub(super) struct AccessLayer {
    log: Option<AccessLog>,
}

impl AccessLayer {
    pub(super) fn new(log: Option<AccessLog>) -> Self {
        Self { log }
    }
}

impl<S> Layer<S> for AccessLayer {
    type Service = Accessing<S>;

    fn layer(&self, inner: S) -> Accessing<S> {
        Accessing { inner, log: self.log.clone() }
    }
}

/// The access log's settings and what it reads of the process ([`telemetry::log_access`]).
#[derive(Clone)]
pub(super) struct AccessLog {
    state: Arc<State>,
    sample_authenticated_2xx_get: f64,
}

impl AccessLog {
    /// The access log of `state`'s configuration (`_APP_RUST_ACCESS_LOG`). A shadow process
    /// writes none: the live process already logs each request it gets a copy of.
    pub(super) fn new(state: &Arc<State>) -> Option<Self> {
        let config = state.config.access_log.filter(|_| !state.is_shadow())?;
        Some(Self { state: state.clone(), sample_authenticated_2xx_get: config.sample_authenticated_2xx_get })
    }

    /// The line of `request`, whose ID is `id`, as it arrived: written when it is answered, or
    /// when it is dropped unanswered.
    fn arrived(&self, request: &Request, id: String) -> Pending {
        let config = &self.state.config;
        let remote = request.remote_addr().unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
        Pending {
            sample: self.sample_authenticated_2xx_get,
            start: Instant::now(),
            id,
            trace_id: request.header(request_id::TRACEPARENT).and_then(request_id::trace_id).map(str::to_owned),
            ip: crate::network::client_ip(remote, request.headers(), &config.trusted_headers, &config.trusted_proxies),
            method: request.method().to_owned(),
            credentials: telemetry::auth_scheme(|name| request.header(name).is_some_and(|value| !value.is_empty())),
            written: false,
        }
    }
}

/// A request's access line until it is written: on its answer ([`Pending::answered`]), else
/// when it is dropped.
struct Pending {
    sample: f64,
    start: Instant,
    id: String,
    trace_id: Option<String>,
    ip: String,
    method: String,
    credentials: String,
    written: bool,
}

impl Pending {
    /// The status a request dropped unanswered is written with: 500 for a handler that panicked,
    /// 499 (client closed request) for one whose client left.
    const PANICKED: u16 = 500;
    const LEFT: u16 = 499;

    fn write(&mut self, status: u16, accessed: &telemetry::Accessed) {
        self.written = true;
        let access = telemetry::Access {
            id: &self.id,
            trace_id: self.trace_id.as_deref(),
            ip: &self.ip,
            method: &self.method,
            status,
            duration: self.start.elapsed(),
            credentials: &self.credentials,
            accessed,
        };
        telemetry::log_access(&access, self.sample);
    }

    /// Writes the line of the request `response` answers.
    fn answered(mut self, response: &mut Response) {
        let accessed = response.extensions_mut().remove::<telemetry::Accessed>().unwrap_or_default();
        self.write(response.status_code(), &accessed);
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if self.written {
            return;
        }
        let (status, error) = if std::thread::panicking() {
            (Self::PANICKED, crate::ErrorType::GeneralUnknown.name())
        } else {
            (Self::LEFT, "client_closed")
        };
        self.write(status, &telemetry::Accessed { error: Some(error), ..telemetry::Accessed::default() });
    }
}

#[derive(Clone)]
pub(super) struct Accessing<S> {
    inner: S,
    log: Option<AccessLog>,
}

impl<S> Service<Request> for Accessing<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = Either<S::Future, BoxFuture<'static, Result<Response, Infallible>>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, mut request: Request) -> Self::Future {
        let Some(log) = &self.log else {
            return Either::Left(self.inner.call(request));
        };
        let id = request_id::resolve(request.header(request_id::HEADER));
        request.set_request_id(request_id::HEADER, id.clone());
        let pending = log.arrived(&request, id);
        let response = self.inner.call(request);
        Either::Right(Box::pin(async move {
            let mut response = response.await?;
            pending.answered(&mut response);
            Ok(response)
        }))
    }
}

/// Records each request's metrics and slow-request log. Must sit outside compression, which
/// sends the body: before that, the response's size is 0.
#[derive(Clone)]
pub(super) struct TelemetryLayer {
    http: HttpInstruments,
    slow: Duration,
    /// Whose [`super::Hooks::answered`] runs, if any.
    hooks: Option<Arc<dyn super::Hooks>>,
    /// Whether the access log is on: [`AccessLayer`] then reads what this layer learned of a
    /// request ([`telemetry::Accessed`]).
    access: bool,
}

impl TelemetryLayer {
    pub(super) fn new(
        http: HttpInstruments,
        slow: Duration,
        hooks: Option<Arc<dyn super::Hooks>>,
        access: bool,
    ) -> Self {
        Self { http, slow, hooks, access }
    }
}

impl<S> Layer<S> for TelemetryLayer {
    type Service = Telemetry<S>;

    fn layer(&self, inner: S) -> Telemetry<S> {
        Telemetry { http: self.http.clone(), slow: self.slow, hooks: self.hooks.clone(), access: self.access, inner }
    }
}

#[derive(Clone)]
pub(super) struct Telemetry<S> {
    http: HttpInstruments,
    slow: Duration,
    hooks: Option<Arc<dyn super::Hooks>>,
    access: bool,
    inner: S,
}

impl<S> Service<Request> for Telemetry<S>
where
    S: Service<Request, Response = Response, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = BoxFuture<'static, Result<Response, Infallible>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let (http, slow) = (self.http.clone(), self.slow);
        let start = Instant::now();
        let method = request.method().to_owned();
        let scheme = request.protocol();
        let request_size = request.incoming_size();
        let auth = telemetry::auth_scheme(|name| request.header(name).is_some_and(|value| !value.is_empty()));
        let access = self.access;
        let mut unfinished = Unfinished {
            slow,
            start,
            method: method.clone(),
            path: request.path().to_owned(),
            project: request.header("x-appwrite-project").unwrap_or_default().to_owned(),
            pools: Arc::new(Timings::default()),
            hooks: self.hooks.clone(),
        };
        let active = http.started(&method, &scheme);
        let pools = unfinished.pools.clone();
        // A request is awaited, so the database's long loops may yield in it.
        let response = telemetry::HeldPolls::new(
            pools.clone().scope(utopia_database::cooperative::cooperative(self.inner.call(request))),
            &method,
            &unfinished.path,
            &unfinished.project,
        );
        Box::pin(async move {
            let mut response = response.await?;
            let hooks = unfinished.finished();
            let matched = response.extensions_mut().remove::<Matched>();
            // The request span named the project of the header: recorded when it resolved to another.
            if let Some(project) =
                matched.as_ref().map(|m| m.project.as_str()).filter(|p| !p.is_empty() && *p != unfinished.project)
            {
                tracing::Span::current().record("project.id", project);
            }
            let forwarded = response.extensions_mut().remove::<crate::fallback::Forwarded>();
            let undelivered = response.extensions_mut().remove::<crate::fallback::Undelivered>();
            let served = Served {
                method: &method,
                scheme: &scheme,
                route: matched.as_ref().and_then(|m| m.route),
                status: response.status_code(),
                request_size,
                response_size: response.size(),
                duration: start.elapsed(),
                pool_wait: pools.wait(),
                forwarded: forwarded.as_ref().map(|forwarded| forwarded.0.as_str()),
                undelivered: undelivered.as_ref(),
                auth: &auth,
            };
            http.ended(&served);
            http.security(&served, response.extensions().get::<telemetry::ErrorKind>().copied());
            http.write_ended(&served, &pools);
            if served.status == 408 && http.list_timeouts_enabled() {
                http.list_timeout(&served, response.extensions_mut().remove::<telemetry::ListTimeoutStage>());
            }
            drop(active);
            let slow_answer = response.extensions_mut().remove::<super::lifecycle::MaybeSlow>();
            if let Some(answer) = slow_answer.filter(|_| served.forwarded.is_none()) {
                let timed_out = response
                    .extensions()
                    .get::<telemetry::ErrorKind>()
                    .is_some_and(|error| error.0 == crate::ErrorType::DatabaseTimeout.name());
                let (connected, longest) = (telemetry::connected(&pools), telemetry::longest_call(&pools));
                let limit = answer.state.config.statement_timeout;
                // Outside work takes the place of the time on a connection.
                let worked = if answer.waits_outside { served.duration } else { connected };
                if telemetry::slow(served.duration, worked, longest, timed_out, limit) {
                    let hooks = answer.state.hooks.clone();
                    let answer = super::SlowAnswer {
                        state: answer.state,
                        project: answer.project,
                        plan: answer.plan,
                        route: served.route.unwrap_or(""),
                        waits_outside: answer.waits_outside,
                        status: served.status,
                        total: served.duration,
                        connected,
                        wait: served.pool_wait,
                    };
                    // The answer is made: a hook that panics is reported and the answer sent.
                    if let Err(panic) = catch_unwind(AssertUnwindSafe(|| hooks.slow_answer(answer))) {
                        let error = super::lifecycle::panicked(panic.as_ref()).message;
                        tracing::error!(%error, "A hook for a slow answer panicked");
                    }
                }
            }
            let matched = matched.unwrap_or_default();
            let measure = response.extensions_mut().remove::<super::Measure>();
            if let Some(measure) = measure.filter(|_| served.forwarded.is_none())
                && let Err(panic) = catch_unwind(AssertUnwindSafe(|| measure(served.status, served.duration)))
            {
                let error = super::lifecycle::panicked(panic.as_ref()).message;
                tracing::error!(%error, "An edition's measure of a request panicked");
            }
            if served.forwarded.is_none() {
                answered(hooks.as_deref(), &matched.project, &pools);
            }
            telemetry::log_if_slow(slow, &served, &matched.project, matched.mode, &matched.user, &pools);
            let error = response.extensions_mut().remove::<telemetry::ErrorKind>();
            telemetry::log_unauthorized(&served, &matched.project, matched.mode, error);
            if matched.log_refusals {
                telemetry::log_refused(&served, &matched.project, matched.mode, error, matched.password);
                if matched.password.is_some() {
                    telemetry::log_signed_in(&served, &matched.project);
                }
            }
            if access {
                let accessed = telemetry::Accessed {
                    route: matched.route,
                    project: matched.project,
                    auth: matched.auth,
                    resources: matched.resources,
                    mode: matched.mode,
                    forwarded: served.forwarded.is_some(),
                    error: error.map(|error| error.0),
                };
                response.extensions_mut().insert(accessed);
            }
            Ok(response)
        })
    }
}

/// A request the client dropped before it finished, logged when it ran past the slow threshold.
struct Unfinished {
    slow: Duration,
    start: Instant,
    method: String,
    path: String,
    project: String,
    pools: Arc<Timings>,
    hooks: Option<Arc<dyn super::Hooks>>,
}

impl Unfinished {
    fn finished(&mut self) -> Option<Arc<dyn super::Hooks>> {
        self.slow = Duration::ZERO;
        self.hooks.take()
    }
}

/// Runs [`super::Hooks::answered`]. One that panics is reported, and the request ends as it would.
fn answered(hooks: Option<&dyn super::Hooks>, project: &str, pools: &Timings) {
    let Some(hooks) = hooks else { return };
    let answered = super::Answered { project, pools };
    if let Err(panic) = catch_unwind(AssertUnwindSafe(|| hooks.answered(&answered))) {
        let error = super::lifecycle::panicked(panic.as_ref()).message;
        tracing::error!(%error, "A hook for an ended request panicked");
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        telemetry::log_unfinished(
            self.slow,
            self.start.elapsed(),
            &self.method,
            &self.path,
            &self.project,
            &self.pools,
        );
        answered(self.hooks.take().as_deref(), &self.project, &self.pools);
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

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(context)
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

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures_util::FutureExt;
    use utopia_pools::Hold;
    use utopia_telemetry::{Kind, MemoryTelemetry, Telemetry};

    use super::*;
    use crate::fallback::Lost;

    /// A shadow request whose long read was shed is answered with the server's busy answer, a
    /// 503 without a body, whatever the route made of the failure (here a 500, or a 200 that
    /// swallowed it): the API counts that as an `overload`. One with nothing shed keeps its
    /// answer, and the shed is counted.
    #[utopia_async::test]
    async fn a_shadow_request_whose_long_read_was_shed_is_answered_as_shed() {
        let shadow = Arc::new(crate::shadow::Shadow::default());
        for status in [http::StatusCode::INTERNAL_SERVER_ERROR, http::StatusCode::OK] {
            let shadow = shadow.clone();
            let response = unless_shed(async move {
                shadow.shed("database_db_main", "find");
                let mut response = Response::json_bytes(status, "{}");
                response.set("access-control-allow-origin", "https://example.com");
                response
                    .extensions_mut()
                    .insert(Matched { route: Some("/v1/storage/buckets/:bucketId/files"), ..Matched::default() });
                // Anything else the route left (a dry run's pending effects, a shutdown job).
                response.extensions_mut().insert(7_u32);
                Ok(response)
            })
            .await
            .unwrap();
            assert_eq!(response.status_code(), 503, "after a {status}");
            assert_eq!(response.staged().map(|b| b.len()), Some(0), "after a {status}");
            assert_eq!(
                response.header_line("access-control-allow-origin").as_deref(),
                Some("https://example.com"),
                "the route's headers are kept"
            );
            assert_eq!(response.header_line("cache-control").as_deref(), Some("no-cache, no-store, must-revalidate"));
            assert_eq!(
                response.extensions().get::<Matched>().and_then(|m| m.route),
                Some("/v1/storage/buckets/:bucketId/files"),
                "telemetry still sees the route"
            );
            assert!(response.extensions().get::<u32>().is_none(), "nothing else of the route's response is kept");
        }
        assert_eq!(shadow.shed_total(), 2);

        let response = unless_shed(async { Ok(Response::json_bytes(http::StatusCode::OK, "{}")) }).await.unwrap();
        assert_eq!(response.status_code(), 200);
        assert!(!crate::shadow::was_shed(), "the mark stays with its request");
    }

    /// Answers once `answer` is set; until then, its future holds a connection and is pending.
    #[derive(Clone)]
    struct Inner {
        answer: bool,
    }

    impl Service<Request> for Inner {
        type Response = Response;
        type Error = Infallible;
        type Future = BoxFuture<'static, Result<Response, Infallible>>;

        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, _request: Request) -> Self::Future {
            if self.answer {
                return Box::pin(async { Ok(Response::new()) });
            }
            Box::pin(async {
                Timings::held_for("console", Hold::Read, Duration::from_millis(1));
                std::future::pending().await
            })
        }
    }

    /// Declines every request for `reason`, as a route with no port of it does.
    #[derive(Clone)]
    struct Declining {
        reason: &'static str,
    }

    impl Service<Request> for Declining {
        type Response = Response;
        type Error = Infallible;
        type Future = BoxFuture<'static, Result<Response, Infallible>>;

        fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
            Poll::Ready(Ok(()))
        }

        fn call(&mut self, _request: Request) -> Self::Future {
            let reason = self.reason;
            Box::pin(async move {
                let mut response = Response::with_body(http::StatusCode::METHOD_NOT_ALLOWED, "application/json", "{}");
                response.add_header(crate::fallback::HEADER, reason);
                if reason != "notFound" {
                    response.extensions_mut().insert(Matched { route: Some("/v1/users"), ..Matched::default() });
                }
                Ok(response)
            })
        }
    }

    /// A PHP API on a local port that answers every request with `{"php":true}` and counts them.
    fn php() -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        (endpoint, serving(move || listener))
    }

    /// Answers and counts what reaches the port `listen` opens.
    fn serving(listen: impl FnOnce() -> std::net::TcpListener + Send + 'static) -> Arc<std::sync::atomic::AtomicUsize> {
        use std::io::{Read, Write};
        let sent = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = sent.clone();
        std::thread::spawn(move || {
            for stream in listen().incoming() {
                let Ok(mut stream) = stream else { return };
                let mut buffer = [0u8; 4096];
                let _ = stream.read(&mut buffer);
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let body = r#"{"php":true}"#;
                let answer = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        sent
    }

    async fn answer(service: &mut FallbackTo<Declining>, method: &str, headers: &[(&str, &str)]) -> (u16, bool) {
        let body =
            if matches!(method, "GET" | "HEAD") { bytes::Bytes::new() } else { bytes::Bytes::from_static(b"{}") };
        let headers: Vec<(&str, &str)> = [("host", "localhost")].into_iter().chain(headers.iter().copied()).collect();
        let request = Request::new(method, "/v1/users", headers, body);
        let response = service.call(request).await.unwrap();
        (response.status_code(), Fallback::declined(&response))
    }

    /// The outcomes `fallback.requests` counted, in order.
    fn outcomes(telemetry: &MemoryTelemetry) -> Vec<String> {
        let points = telemetry.points(Kind::Counter, "fallback.requests").unwrap_or_default();
        points
            .iter()
            .filter_map(|point| point.attributes.iter().find(|(name, _)| name == "outcome"))
            .map(|(_, value)| value.as_str().unwrap_or_default().to_owned())
            .collect()
    }

    /// What stopped the first try of each request `fallback.requests` counted, where there was a second.
    fn retried(telemetry: &MemoryTelemetry) -> Vec<Option<String>> {
        let points = telemetry.points(Kind::Counter, "fallback.requests").unwrap_or_default();
        points
            .iter()
            .map(|point| point.attributes.iter().find(|(name, _)| name == "retried"))
            .map(|retried| retried.map(|(_, value)| value.as_str().unwrap_or_default().to_owned()))
            .collect()
    }

    fn fallback(endpoint: &str, telemetry: &MemoryTelemetry) -> Option<Arc<Fallback>> {
        Some(Arc::new(Fallback::new(endpoint, telemetry.counter("fallback.requests", None, None))))
    }

    #[utopia_async::test]
    async fn a_late_header_cannot_forward_a_committed_request() {
        let (endpoint, sent) = php();
        let telemetry = MemoryTelemetry::new();
        let fallback = fallback(&endpoint, &telemetry).unwrap();
        let request = Request::new("POST", "/v1/users", [("host", "localhost")], bytes::Bytes::from_static(b"{}"));
        let mut response = Response::json_bytes(http::StatusCode::INTERNAL_SERVER_ERROR, "{}");
        response.extensions_mut().insert(crate::fallback::Committed);
        response.add_header(crate::fallback::HEADER, "extension");

        let answer = fallback.forward(&request, response, Instant::now()).await;
        assert_eq!(answer.status_code(), 500);
        assert!(!answer.has_header(crate::fallback::HEADER));
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(outcomes(&telemetry).is_empty());
    }

    /// Run just this test in an isolated glibc >= 2.36 container with loopback only
    /// and resolv.conf set to "nameserver 127.0.0.1" and "options no-aaaa timeout:5 attempts:2".
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[utopia_async::test]
    #[ignore = "requires an isolated loopback DNS resolver on port 53"]
    async fn losing_one_dns_reply_forwards_the_request_to_php_once() {
        one_lookup_goes_wrong(false).await;
    }

    /// Run like the test above.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    #[utopia_async::test]
    #[ignore = "requires an isolated loopback DNS resolver on port 53"]
    async fn a_failed_lookup_is_tried_once_more() {
        one_lookup_goes_wrong(true).await;
    }

    /// The first query for PHP's name gets no reply, or the reply that there is no such name.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    async fn one_lookup_goes_wrong(refused: bool) {
        use http_body_util::BodyExt;

        let dns = std::net::UdpSocket::bind("127.0.0.1:53").unwrap();
        dns.set_read_timeout(Some(std::time::Duration::from_secs(8))).unwrap();
        let resolver = std::thread::spawn(move || {
            let mut query = [0; 512];
            // Drop or refuse the first A query. Answer the next one with 127.0.0.1.
            for attempt in 1..=2 {
                let (size, peer) = dns.recv_from(&mut query).unwrap();
                assert_eq!(&query[12..size], b"\x03php\x04test\0\0\x01\0\x01");
                let mut reply = query[..size].to_vec();
                if attempt == 1 && refused {
                    reply[2..4].copy_from_slice(&0x8183_u16.to_be_bytes());
                    dns.send_to(&reply, peer).unwrap();
                }
                if attempt == 2 {
                    reply[2..4].copy_from_slice(&0x8180_u16.to_be_bytes());
                    reply[6..8].copy_from_slice(&1_u16.to_be_bytes());
                    reply.extend_from_slice(b"\xc0\x0c\0\x01\0\x01\0\0\0\x01\0\x04\x7f\0\0\x01");
                    dns.send_to(&reply, peer).unwrap();
                }
            }
        });

        let (endpoint, sent) = php();
        let telemetry = MemoryTelemetry::new();
        let endpoint = endpoint.replace("127.0.0.1", "php.test.");
        let mut service = FallbackLayer::new(fallback(&endpoint, &telemetry)).layer(Declining { reason: "disabled" });
        let request = Request::new("POST", "/v1/users", [("host", "localhost")], bytes::Bytes::from_static(b"{}"));
        let response = service.call(request).await.unwrap();
        resolver.join().unwrap();
        assert_eq!(response.status_code(), 200);
        let body = response.into_http().into_body().collect().await.unwrap().to_bytes();
        assert_eq!(body.as_ref(), br#"{"php":true}"#);
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(outcomes(&telemetry), ["forwarded"]);
        assert_eq!(retried(&telemetry), [refused.then(|| "lookup".to_owned())]);
    }

    /// A stop waits longer than the server's default 30 seconds, as PHP may still be serving a
    /// request. Then the server returns, and its binary flushes what it holds.
    #[utopia_async::test(threads = 2)]
    async fn a_stopping_server_waits_for_the_answer_of_a_slow_php() {
        use std::io::{Read, Write};
        use utopia_async::io::{AsyncReadExt, AsyncWriteExt};

        let php = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", php.local_addr().unwrap());
        let (received, stop) = utopia_async::sync::oneshot::channel();
        let php = std::thread::spawn(move || {
            let (mut stream, _) = php.accept().unwrap();
            let _ = stream.read(&mut [0u8; 4096]);
            received.send(()).unwrap();
            std::thread::sleep(Duration::from_secs(31));
            let sent = Instant::now();
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 3\r\nconnection: close\r\n\r\nphp");
            sent
        });
        let telemetry = MemoryTelemetry::new();
        let service = FallbackLayer::new(fallback(&endpoint, &telemetry)).layer(Declining { reason: "disabled" });
        let listener = utopia_async::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = utopia_async::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let mut answer = String::new();
        let request = async {
            let request =
                "POST /v1/users HTTP/1.1\r\nhost: localhost\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}";
            client.write_all(request.as_bytes()).await.unwrap();
            client.read_to_string(&mut answer).await.unwrap();
        };
        let server = async {
            let options = crate::process::options(false);
            utopia_http::serve_listener(listener, service, options, async { stop.await.unwrap() }).await.unwrap();
            Instant::now()
        };
        let ((), returned) = utopia_async::join!(request, server);
        let sent = php.join().unwrap();
        assert!(answer.starts_with("HTTP/1.1 200 OK\r\n") && answer.ends_with("\r\n\r\nphp"), "{answer}");
        // The process ends once the server returns: not before PHP answered, and soon after.
        assert!(returned >= sent, "the server returned {:?} before PHP answered", sent - returned);
        assert!(returned - sent < Duration::from_secs(5), "the server returned {:?} after PHP", returned - sent);
        assert_eq!(outcomes(&telemetry), ["forwarded"]);
    }

    #[utopia_async::test]
    async fn php_serves_a_declined_request_of_any_method() {
        let (endpoint, sent) = php();
        let telemetry = MemoryTelemetry::new();
        let mut service = FallbackLayer::new(fallback(&endpoint, &telemetry)).layer(Declining { reason: "disabled" });

        for method in ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"] {
            assert_eq!(answer(&mut service, method, &[]).await, (200, false), "{method}");
        }
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 6);
        assert_eq!(outcomes(&telemetry), ["forwarded"; 6]);
        let points = telemetry.points(Kind::Counter, "fallback.requests").unwrap();
        assert!(points[0].attributes.iter().any(|(name, value)| name == "http.route" && *value == "/v1/users".into()));
        assert!(points[0].attributes.iter().any(|(name, value)| name == "reason" && *value == "disabled".into()));
    }

    /// PHP offers to keep each connection open; the next request opens another.
    #[utopia_async::test]
    async fn a_declined_request_does_not_reuse_a_connection() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let opened = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = opened.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                std::thread::spawn(move || {
                    while let Ok(1..) = stream.read(&mut [0u8; 4096]) {
                        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}");
                    }
                });
            }
        });
        let telemetry = MemoryTelemetry::new();
        let mut service = FallbackLayer::new(fallback(&endpoint, &telemetry)).layer(Declining { reason: "disabled" });
        for method in ["POST", "GET", "POST"] {
            assert_eq!(answer(&mut service, method, &[]).await, (200, false), "{method}");
        }
        assert_eq!(opened.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    /// A user agent PHP's clients send with a Latin-1 byte (read as U+FFFD) or in UTF-8: forwarded
    /// as is, though http 1.6 refuses non-ASCII text from a `&str`.
    #[utopia_async::test]
    async fn php_serves_a_declined_request_with_a_non_ascii_header() {
        let (endpoint, sent) = php();
        let telemetry = MemoryTelemetry::new();
        let mut service = FallbackLayer::new(fallback(&endpoint, &telemetry)).layer(Declining { reason: "notFound" });

        for agent in ["Chrome Caf\u{FFFD}/1.0", "Chrome Café/1.0"] {
            assert_eq!(answer(&mut service, "POST", &[("user-agent", agent), ("cookie", "a=é")]).await, (200, false));
        }
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(outcomes(&telemetry), ["forwarded"; 2]);
    }

    #[utopia_async::test]
    async fn php_serves_unmatched_requests_once() {
        let (endpoint, sent) = php();
        let telemetry = MemoryTelemetry::new();
        let mut service = FallbackLayer::new(fallback(&endpoint, &telemetry)).layer(Declining { reason: "notFound" });
        let methods = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"];
        for method in methods {
            assert_eq!(answer(&mut service, method, &[]).await, (200, false), "{method}");
        }
        assert_eq!(answer(&mut service, "PATCH", &[(crate::fallback::MARKER, "1")]).await, (405, true));
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), methods.len());
        let mut expected = vec!["forwarded"; methods.len()];
        expected.push("looped");
        assert_eq!(outcomes(&telemetry), expected);
        let points = telemetry.points(Kind::Counter, "fallback.requests").unwrap();
        for point in points {
            assert!(point.attributes.iter().any(|(k, v)| k == "http.route" && v.as_str() == Some("/*")));
            assert!(point.attributes.iter().any(|(k, v)| k == "reason" && v.as_str() == Some("notFound")));
        }
    }

    #[utopia_async::test]
    async fn a_retired_route_answers_its_own_refusal_and_counts_it() {
        let (endpoint, sent) = php();
        let telemetry = MemoryTelemetry::new();
        let fallback = Fallback::new(&endpoint, telemetry.counter("fallback.requests", None, None))
            .retiring([("get".to_owned(), "/v1/users")]);
        let mut service = FallbackLayer::new(Some(Arc::new(fallback))).layer(Declining { reason: "disabled" });

        assert_eq!(answer(&mut service, "GET", &[]).await, (405, true));
        assert_eq!(answer(&mut service, "HEAD", &[]).await, (405, true), "a HEAD is its GET route's");
        assert_eq!(answer(&mut service, "POST", &[]).await, (200, false));
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(outcomes(&telemetry), ["retired", "retired", "forwarded"]);
        let points = telemetry.points(Kind::Counter, "fallback.requests").unwrap();
        let retired = points.iter().find(|point| point.attributes.iter().any(|(_, value)| *value == "retired".into()));
        assert!(
            retired.unwrap().attributes.iter().any(|(name, value)| name == "reason" && *value == "disabled".into())
        );
    }

    /// A site's own `/v1/users` page is not the retired route: its domain is what Rust declines.
    #[utopia_async::test]
    async fn a_retired_route_still_sends_php_a_request_declined_for_its_host() {
        let (endpoint, sent) = php();
        let telemetry = MemoryTelemetry::new();
        let fallback = Fallback::new(&endpoint, telemetry.counter("fallback.requests", None, None))
            .retiring([("get".to_owned(), "/v1/users")]);
        let fallback = Some(Arc::new(fallback));

        for reason in ["domainDeployment", "domainRedirect", "domainRuleType", "previewHostname"] {
            let mut service = FallbackLayer::new(fallback.clone()).layer(Declining { reason });
            assert_eq!(answer(&mut service, "GET", &[]).await, (200, false), "{reason}");
        }
        assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 4);
        assert_eq!(outcomes(&telemetry), ["forwarded"; 4]);
    }

    /// PHP's port opens after the first try found it closed; the second reaches it.
    #[utopia_async::test]
    async fn a_request_no_connection_came_up_for_is_tried_once_more() {
        for method in ["GET", "POST"] {
            // An address no other test listens on, so the port stays free until it opens.
            let address = std::net::TcpListener::bind("127.0.0.2:0").unwrap().local_addr().unwrap();
            let sent = serving(move || {
                std::thread::sleep(Duration::from_millis(100));
                std::net::TcpListener::bind(address).unwrap()
            });
            let telemetry = MemoryTelemetry::new();
            let fallback = fallback(&format!("http://{address}"), &telemetry);
            let mut service = FallbackLayer::new(fallback).layer(Declining { reason: "disabled" });
            assert_eq!(answer(&mut service, method, &[]).await, (200, false), "{method}");
            assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), 1, "{method}");
            assert_eq!(outcomes(&telemetry), ["forwarded"]);
            assert_eq!(retried(&telemetry), [Some("refused".to_owned())]);
        }
    }

    /// A PHP API that reads up to `read` bytes of each request and then closes the connection, or
    /// holds it open. Closing it with bytes unread resets it.
    fn silent(read: usize, hold: bool) -> (String, Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::Read;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let sent = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = sent.clone();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let _ = stream.read(&mut vec![0u8; read]);
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if hold {
                    held.push(stream);
                }
            }
        });
        (endpoint, sent)
    }

    /// Only a request PHP may have received has an unknown outcome, and it is never sent again. One
    /// that reached no PHP on either try was not applied.
    #[utopia_async::test]
    async fn an_unconfirmed_handover_is_answered_as_the_edition_says() {
        use http_body_util::BodyExt;

        let refused = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        let never = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (broken, broken_sent) = silent(4096, false);
        let (reset, reset_sent) = silent(1, false);
        let (slow, slow_sent) = silent(4096, true);
        for (endpoint, sent, first_try, held) in [
            (refused, never.clone(), Some("refused"), false),
            ("http://php.invalid".to_owned(), never, Some("lookup"), false),
            (broken, broken_sent, None, false),
            (reset, reset_sent, None, false),
            (slow, slow_sent, None, true),
        ] {
            let unknown = first_try.is_none();
            let telemetry = MemoryTelemetry::new();
            let mut fallback = Fallback::new(&endpoint, telemetry.counter("fallback.requests", None, None)).answering(
                |lost, method, route| match lost {
                    Lost::NotSent => {
                        Some(Response::json_bytes(http::StatusCode::SERVICE_UNAVAILABLE, "\"unavailable\""))
                    }
                    Lost::Unconfirmed => (method == "POST" && route == "/v1/users")
                        .then(|| Response::json_bytes(http::StatusCode::INTERNAL_SERVER_ERROR, "\"unknown\"")),
                },
            );
            // Only here: a slow name lookup must not count as a request that was sent.
            if held {
                fallback = fallback.waiting(std::time::Duration::from_millis(500));
            }
            let mut service = FallbackLayer::new(Some(Arc::new(fallback))).layer(Declining { reason: "disabled" });
            let request = Request::new("POST", "/v1/users", [("host", "localhost")], bytes::Bytes::from_static(b"{}"));
            let response = service.call(request).await.unwrap();
            let undelivered = response.extensions().get::<crate::fallback::Undelivered>().unwrap();
            let kind = first_try.unwrap_or("unconfirmed");
            assert_eq!((undelivered.reason.as_str(), undelivered.kind), ("disabled", kind), "{endpoint}");
            let answered = (response.status_code(), Fallback::declined(&response));
            assert_eq!(answered, (if unknown { 500 } else { 503 }, false), "{endpoint}");
            let body = response.into_http().into_body().collect().await.unwrap().to_bytes();
            assert_eq!(body.as_ref(), if unknown { &b"\"unknown\""[..] } else { b"\"unavailable\"" }, "{endpoint}");
            assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), usize::from(unknown), "{endpoint}");
            // A lost request without an answer of its own keeps the refusal.
            let other = if unknown { (405, true) } else { (503, false) };
            assert_eq!(answer(&mut service, "PUT", &[]).await, other, "{endpoint}");
            assert_eq!(answer(&mut service, "GET", &[]).await, other, "{endpoint}");
            assert_eq!(sent.load(std::sync::atomic::Ordering::SeqCst), if unknown { 3 } else { 0 }, "{endpoint}");
            assert_eq!(outcomes(&telemetry), ["failed"; 3]);
            assert_eq!(retried(&telemetry), vec![first_try.map(str::to_owned); 3], "{endpoint}");
        }
    }

    #[utopia_async::test]
    async fn without_a_fallback_a_declined_request_is_refused() {
        let mut service = FallbackLayer::new(None).layer(Declining { reason: "disabled" });

        assert_eq!(answer(&mut service, "GET", &[]).await, (405, true));
    }

    /// A PHP API on a local port that keeps the request it is sent, whole, and answers with a
    /// redirect that sets a cookie, as a redirect or function domain may.
    fn php_recording() -> (String, Arc<std::sync::Mutex<Vec<u8>>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let kept = Arc::new(std::sync::Mutex::new(Vec::new()));
        let recorded = kept.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut received = Vec::new();
                let mut buffer = [0u8; 65536];
                while let Ok(read) = stream.read(&mut buffer) {
                    if read == 0 {
                        break;
                    }
                    received.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8_lossy(&received).to_string();
                    if let Some(end) = text.find("\r\n\r\n") {
                        let length = text[..end]
                            .lines()
                            .find_map(|line| {
                                line.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().to_owned())
                            })
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(0);
                        if received.len() >= end + 4 + length {
                            break;
                        }
                    }
                }
                *recorded.lock().unwrap() = received;
                let answer = "HTTP/1.1 301 Moved Permanently\r\nlocation: https://example.com/\r\nset-cookie: a=b; path=/\r\ncontent-type: text/html\r\ncontent-length: 3\r\nconnection: close\r\n\r\nphp";
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (endpoint, kept)
    }

    /// A request the router declines (a function, site or redirect domain) reaches PHP as it
    /// arrived, whatever its method and even on a path no route has: its host, target, headers
    /// and body; PHP's status, headers and body are the answer.
    #[utopia_async::test]
    async fn php_serves_a_declined_custom_domain_request_whole() {
        let (endpoint, kept) = php_recording();
        let telemetry = MemoryTelemetry::new();
        let mut service =
            FallbackLayer::new(fallback(&endpoint, &telemetry)).layer(Declining { reason: "domainDeployment" });
        let body = bytes::Bytes::from(vec![b'x'; 1024 * 1024]);
        let headers = [
            ("host", "fn.example.com"),
            ("content-type", "application/octet-stream"),
            ("cookie", "session=1"),
            ("x-custom", "kept"),
            ("x-forwarded-proto", "https"),
        ];
        let request = Request::new("POST", "/hook/run?a=1&b=2", headers, body.clone());
        let response = service.call(request).await.unwrap();

        assert_eq!(response.status_code(), 301);
        assert_eq!(response.header_line("location").as_deref(), Some("https://example.com/"));
        assert!(!Fallback::declined(&response));
        let received = kept.lock().unwrap().clone();
        let end = received.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&received[..end]).to_ascii_lowercase();
        assert!(head.starts_with("post /hook/run?a=1&b=2 http/1.1"), "{head}");
        for line in [
            "host: fn.example.com",
            "cookie: session=1",
            "x-custom: kept",
            "x-forwarded-proto: https",
            "x-appwrite-fallback: 1",
        ] {
            assert!(head.contains(line), "{line} in {head}");
        }
        assert_eq!(&received[end + 4..], &body[..]);
        assert_eq!(outcomes(&telemetry), ["forwarded"]);
        let forwarded = response.extensions().get::<crate::fallback::Forwarded>();
        assert_eq!(forwarded.map(|forwarded| forwarded.0.as_str()), Some("domainDeployment"));
    }

    fn active(telemetry: &MemoryTelemetry) -> f64 {
        let values = telemetry.values(Kind::UpDownCounter, "http.server.active_requests").unwrap_or_default();
        values.into_iter().map(|n| n.as_f64()).sum()
    }

    fn request() -> Request {
        Request::new("GET", "/v1/users", [("host", "localhost")], bytes::Bytes::new())
    }

    /// The project and the pools of each request that ended.
    #[derive(Default)]
    struct Ended(Mutex<Vec<(String, Vec<String>)>>);

    impl super::super::Hooks for Ended {
        fn answered(&self, answered: &super::super::Answered<'_>) {
            let mut pools: Vec<_> = answered.pools.seconds().iter().map(|second| second.pool().to_owned()).collect();
            // A hold over the turn of a second counts in both.
            pools.dedup();
            self.0.lock().unwrap().push((answered.project.to_owned(), pools));
        }
    }

    #[test]
    fn a_request_dropped_mid_flight_is_no_longer_active() {
        let telemetry = MemoryTelemetry::new();
        let ended = Arc::new(Ended::default());
        let mut service =
            TelemetryLayer::new(HttpInstruments::new(&telemetry), Duration::ZERO, Some(ended.clone()), false)
                .layer(Inner { answer: false });
        let mut request = request();
        request.set_header("x-appwrite-project", "shop");
        let mut future = service.call(request);
        assert!((&mut future).now_or_never().is_none());
        assert_eq!(active(&telemetry), 1.0);
        assert!(ended.0.lock().unwrap().is_empty());
        drop(future);
        assert_eq!(active(&telemetry), 0.0);
        assert_eq!(*ended.0.lock().unwrap(), [("shop".to_owned(), vec!["console".to_owned()])]);
        assert!(telemetry.values(Kind::Histogram, "http.server.request.duration").is_none());
    }

    #[test]
    fn a_completed_request_is_recorded_and_no_longer_active() {
        let telemetry = MemoryTelemetry::new();
        let mut service = TelemetryLayer::new(HttpInstruments::new(&telemetry), Duration::ZERO, None, false)
            .layer(Inner { answer: true });
        assert!(service.call(request()).now_or_never().is_some());
        assert_eq!(active(&telemetry), 0.0);
        assert_eq!(telemetry.values(Kind::Histogram, "http.server.request.duration").unwrap().len(), 1);
    }
}
