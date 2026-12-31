//! Request lifecycle: route match, init hooks, action, error handling and
//! the headers that depend on the request's context.
//!
//! The order of checks mirrors PHP exactly because it decides which error a
//! client sees (e.g. a scope error wins over a parameter error). The hooks
//! themselves live in [`super::hooks`]; this module only runs them. What
//! needs no context (the `OPTIONS` preflight, error caching headers,
//! compression, scheduling the shutdown hooks) is a layer around it
//! ([`super::layers`]).

use std::any::Any;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Instant;

use futures_util::FutureExt;
use http::Method;
use utopia_http::{Request, Response};
use utopia_telemetry::Value;

use super::context::Context;
use super::hooks::init::{
    abuse, admin_console, auth, auth_methods, certificates, console_forbidden, context, mfa_fresh, recent_session,
    request, router, security, session_active,
};
use super::hooks::resources::{self, hostnames};
use super::hooks::{error, preflight, shutdown};
use super::{Credential, Group, Platform, ProjectPhase, Route, layers};
use crate::database::Project;
use crate::shadow::{DryRun, Outcome, WriteResult};
use crate::telemetry::{Matched, Resources, SLOW_ANSWER, UserSize};
use crate::unported::{self, Disabled, Reason};
use crate::{Result, network};

/// Runs a request that is not a preflight ([`super::layers::PreflightLayer`]
/// answers those).
///
/// Tells apart whether its database calls may have applied something
/// ([`utopia_database::adapter::pool::tracking_writes`]), which the error hook reads.
pub(super) async fn run(platform: &Platform, request: Request) -> Response {
    utopia_database::adapter::pool::tracking_writes(Box::pin(dispatch(platform, request))).await
}

/// [`run`]'s request: a routed preflight ([`options`]) or one served.
async fn dispatch(platform: &Platform, mut request: Request) -> Response {
    let state = platform.state.clone();
    if request.method() == Method::OPTIONS {
        return options(platform, request).await;
    }
    // `Http::match()`: HEAD runs as GET.
    let method = if request.method() == Method::HEAD { Method::GET.as_str() } else { request.method() };
    let (route, params) = match platform.routes.router.find(method, &request.route_path()) {
        Some(m) => (m.route.clone(), m.params),
        None => (platform.routes.wildcard.clone(), Vec::new()),
    };
    if platform.routes.disabled(&route) {
        let resources = path_resources(&params);
        return decline(&state, &route, resources, Disabled, crate::ErrorType::GeneralNotImplemented);
    }
    if state.is_shadow() && !crate::shadow::serves(request.method()) {
        // The shadow layer let the write through as a possible dry run: its route must have
        // opted in. A replay is unwrapped here, after the route was matched on the path.
        if !state.shadow.as_ref().is_some_and(|shadow| shadow.admits(&request)) {
            counted(&state, Outcome::Forbidden, &route);
            let reason = "A dry run needs the shadow key.";
            return refusal(&state, &crate::Error::with_message(crate::ErrorType::GeneralAccessForbidden, reason));
        }
        if !route.labels().dry_run {
            counted(&state, Outcome::Refused, &route);
            return layers::shadow_refusal(&state);
        }
        if crate::shadow::skewed(&request, &state.config.version).is_some() {
            counted(&state, Outcome::Skewed, &route);
            let reason = "The write was made by another version than this one.";
            return refusal(&state, &crate::Error::with_code(crate::ErrorType::GeneralBadRequest, reason, 409));
        }
        return match DryRun::of(&mut request) {
            Ok(run) => {
                counted(&state, Outcome::Ran, &route);
                dry_run(platform, run, request, route, params).await
            }
            Err(reason) => {
                counted(&state, Outcome::Invalid, &route);
                refusal(&state, &crate::Error::with_message(crate::ErrorType::GeneralArgumentInvalid, reason))
            }
        };
    }
    if crate::shadow::is_replay(&request) || crate::shadow::may_dry_run(&request) {
        counted(&state, Outcome::Live, &route);
        let reason = "A dry run is served in shadow mode only.";
        let mut response =
            refusal(&state, &crate::Error::with_message(crate::ErrorType::GeneralNotImplemented, reason));
        // Its access line still names the route and the containers its path names.
        let unmatched = std::ptr::eq(Arc::as_ptr(&route), Arc::as_ptr(&platform.routes.wildcard));
        response.extensions_mut().insert(Matched {
            route: (!unmatched).then_some(route.path()),
            resources: path_resources(&params),
            ..Matched::default()
        });
        return response;
    }
    // A `GET` that declares an event writes too: the OAuth2 redirect creates the session.
    let write = !crate::shadow::serves(request.method()) || (!state.is_shadow() && route.event().is_some());
    let path = route.path();
    let response = serve(platform, request, route, params).await;
    if write {
        let status = response.extensions().get::<Failed>().map_or(response.status().as_u16(), |failed| failed.0);
        let result = WriteResult::of(status, response.has_header(unported::HEADER));
        let console = response.extensions().get::<Matched>().is_some_and(|matched| matched.project == Project::CONSOLE);
        let mut attributes = vec![
            ("result", Value::from(result.name())),
            ("http.route", Value::from(path)),
            ("console", Value::from(console)),
        ];
        if let Some(provider) = response.extensions().get::<SignInProvider>() {
            attributes.push(("provider", Value::from(provider.0)));
        }
        state.write_results.add(1, &attributes);
    }
    response
}

/// A preflight on another host than the platform's (PHP: `Http::options()`, which runs `router()`
/// first): the router's refusal or PHP's answer when it declines, else the preflight.
async fn options(platform: &Platform, request: Request) -> Response {
    let state = platform.state.clone();
    let mut context = Context::new(state.clone(), request, platform.routes.wildcard.clone(), Vec::new());
    match routed_preflight(&mut context).await {
        Ok(()) => preflight::preflight(&state, &platform.routes, &context.request),
        Err(error) => {
            let mut response = finalize(context, Err(error));
            response.extensions_mut().insert(Matched::default());
            response
        }
    }
}

/// The router's steps for a preflight: PHP's `Http::options()` resolves the project (the error
/// page's title) as it injects it, then runs `router()`.
async fn routed_preflight(context: &mut Context) -> Result<()> {
    let platform_db = context.platform_db()?;
    let host = served_host(context, &platform_db).await?;
    resources::project::resolve_alone(context).await;
    router::route(context, &platform_db, &host).await
}

/// The host the request is sent to, declined when PHP serves its domain.
async fn served_host(context: &mut Context, platform_db: &utopia_database::Database) -> Result<router::Host> {
    let host = router::lookup(&context.state, platform_db, context.hostname.clone()).await?;
    match router::declined(&context.request, &host, context.state.config.development) {
        Some(reason) => Err(unported::refuse(context, reason)),
        None => Ok(host),
    }
}

/// The containers `params`, a matched route's path parameters, name ([`Resources::of`]).
fn path_resources(params: &[(String, String)]) -> Resources {
    Resources::of(|name| params.iter().find(|(param, _)| param == name).map(|(_, value)| value.as_str()))
}

/// Decline a matched request before any of its hooks or action run. Its access line still names
/// the route and the containers its path names (`resources`).
fn decline(
    state: &super::State,
    route: &Route,
    resources: Resources,
    reason: impl Reason,
    kind: crate::ErrorType,
) -> Response {
    tracing::info!(
        reason = reason.name(),
        route = route.path(),
        mode = unported::mode(state),
        "declined before dispatch"
    );
    unported::count(state, reason, route.path());
    let mut response = refusal(state, &crate::Error::with_message(kind, reason.message()));
    response.set(unported::HEADER, reason.name());
    response.extensions_mut().insert(Matched {
        route: Some(route.path()),
        log_refusals: route.labels().log_refusals && !state.is_shadow(),
        resources,
        ..Matched::default()
    });
    response
}

/// The containers `context`'s path names ([`Resources::of`]): its path parameters only.
fn context_resources(context: &Context) -> Resources {
    Resources::of(|name| {
        context.path_params.iter().find(|(param, _)| param == name).and_then(|(_, value)| value.as_str())
    })
}

/// Counts a dry run under `outcome` and its route (`shadow.dry_runs`).
fn counted(state: &super::State, outcome: Outcome, route: &Route) {
    state.dry_runs.add(1, &[("outcome", Value::from(outcome.name())), ("http.route", Value::from(route.path()))]);
}

/// An early refusal, before the response hooks run.
fn refusal(state: &super::State, error: &crate::Error) -> Response {
    let mut response = error::error_response(state, error);
    response.set("cache-control", "no-cache, no-store, must-revalidate");
    response.set("expires", "0");
    response.set("pragma", "no-cache");
    response
}

/// A dry run's answer on its way out through the layers: the run, and the action's body before
/// compression.
#[derive(Clone)]
pub(super) struct Pending {
    run: Arc<DryRun>,
    body: bytes::Bytes,
    results: utopia_telemetry::Counter,
    route: &'static str,
    /// The error type answered, if any: [`super::layers::TelemetryLayer`] takes it from the
    /// response before [`finish_dry_run`] runs.
    error: &'static str,
}

/// Runs a write as a dry run ([`crate::shadow`]): the action, all recorded and nothing
/// written. [`finish_dry_run`] ends it once the response is compressed.
async fn dry_run(
    platform: &Platform,
    run: Arc<DryRun>,
    request: Request,
    route: Arc<Route>,
    params: Vec<(String, String)>,
) -> Response {
    let (results, path) = (platform.state.dry_run_results.clone(), route.path());
    let mut response = run.scope(serve(platform, request, route, params)).await;
    let body = response.staged().cloned().unwrap_or_default();
    let error = response.extensions().get::<crate::telemetry::ErrorKind>().map_or("", |kind| kind.0);
    response.extensions_mut().insert(Pending { run, body, results, route: path, error });
    response
}

/// Ends a dry run, if `response` is one's: the shutdown work that publishes, recorded with the
/// size the response has now, as the usage of the write would count it. Answers as the action
/// did, or, when the request asks for the effects, with
/// `{"mode", "status", "speed", "body", "effects"}` (a 200).
pub(super) async fn finish_dry_run(mut response: Response) -> Response {
    let Some(Pending { run, body, results, route, error }) = response.extensions_mut().remove::<Pending>() else {
        return response;
    };
    let status = response.status().as_u16();
    let result = WriteResult::of(status, response.has_header(unported::HEADER));
    results.add(1, &[("result", Value::from(result.name())), ("http.route", Value::from(route))]);
    tracing::info!(
        metric = "rust_shadow_dry_run_result",
        result = result.name(),
        route,
        status,
        error,
        mode = run.mode().as_str(),
        "shadow dry run ended"
    );
    if let Some(job) = response.extensions_mut().remove::<shutdown::Job>() {
        run.scope(job.capture(&run, response.size())).await;
    }
    if !run.wants_effects() {
        return response;
    }
    let body = match crate::answer::read(&body) {
        Some(json) => json,
        None if body.is_empty() => serde_json::Value::Null,
        None => serde_json::Value::String(String::from_utf8_lossy(&body).into_owned()),
    };
    let envelope = serde_json::json!({
        "mode": run.mode().as_str(),
        "status": response.status().as_u16(),
        // Its length is part of the bytes the usage counts and differs from PHP's by itself.
        "speed": response.header("x-debug-speed").first(),
        "body": body,
        "effects": run.effects(),
    });
    let mut enveloped = Response::json_bytes(http::StatusCode::OK, serde_json::to_vec(&envelope).unwrap_or_default());
    if let Some(matched) = response.extensions_mut().remove::<Matched>() {
        enveloped.extensions_mut().insert(matched);
    }
    enveloped
}

/// Left in the extensions of a response sent before its request failed (the OAuth2 redirect to the
/// failure URL): the error's status, which the response does not show.
#[derive(Clone, Copy)]
struct Failed(u16);

/// The OAuth2 provider a sign-in goes through, for `rust.writes.results`: a key of the
/// `oAuthProviders` config, never the request's own text, which would make a series of its own.
#[derive(Clone, Copy)]
pub(super) struct SignInProvider(pub &'static str);

/// Runs `route` for `request`: init hooks, action, error handling. A hook or action that panics
/// fails the request as any server error does, so the error hook answers and reports it.
async fn serve(platform: &Platform, request: Request, route: Arc<Route>, params: Vec<(String, String)>) -> Response {
    let started = Instant::now();
    let state = platform.state.clone();
    let unmatched = std::ptr::eq(Arc::as_ptr(&route), Arc::as_ptr(&platform.routes.wildcard));
    if !route.has_group(Group::Api) && !route.has_group(Group::S3) {
        if request.has_invalid_form_encoding() {
            let resources = path_resources(&params);
            return decline(
                &state,
                &route,
                resources,
                unported::InvalidFormEncoding,
                crate::ErrorType::GeneralBadRequest,
            );
        }
        if !unmatched && request.has_infinite_number() {
            let resources = path_resources(&params);
            return decline(
                &state,
                &route,
                resources,
                unported::InfiniteNumber,
                crate::ErrorType::GeneralArgumentInvalid,
            );
        }
    }
    let mut context = Context::new(state.clone(), request, route, params);
    if unmatched {
        context.error_view = Some(Vec::new());
    }
    let eligible = context.request.method() == Method::PATCH
        && matches!(
            context.route.path(),
            "/v1/databases/:databaseId/collections/:collectionId/documents/:documentId"
                | "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId"
        )
        && crate::fallback::serves(&state, &context.request)
        && !platform.routes.retired.contains(&(Method::PATCH, context.route.path()));
    if eligible
        && let Some(health) = &state.cache_health
        && health.before_update().await
    {
        return decline(
            &state,
            &context.route,
            context_resources(&context),
            crate::cache_health::Unavailable,
            crate::ErrorType::GeneralCacheUnavailable,
        );
    }
    if eligible {
        context.extensions.insert(crate::cache_health::Unavailable);
    }
    // Loads started ahead serve this request's hooks and action, nothing after them. Boxed: the
    // scope polls it, and the hooks' and action's futures are large.
    let result = utopia_cache::ReadAhead::scope(Box::pin(
        AssertUnwindSafe(async {
            // A route outside these groups (the OAuth2 callbacks) runs its action
            // alone, once the router leaves its domain to Rust. The internal
            // routes have no group and are never sent to a project's domain.
            if context.route.has_group(Group::Api) {
                authenticate(&mut context, !unmatched).await?;
                state.hooks.init(&mut context).await?;
            } else if context.route.has_group(Group::S3) {
                init_s3(&mut context).await?;
                state.hooks.init(&mut context).await?;
            } else {
                if !context.route.groups().is_empty() && state.config.fallback.is_some() {
                    let platform_db = context.platform_db()?;
                    served_host(&mut context, &platform_db).await?;
                }
                if context.route.groups().iter().any(|g| console_forbidden::CONSOLE_FORBIDDEN.contains(g)) {
                    resources::project::resolve_alone(&mut context).await;
                }
            }
            // Hooks run group by group, in the route's order: these groups'
            // come after every `api` hook.
            console_forbidden::console_forbidden(&context)?;
            console_forbidden::videos_forbidden(&context)?;
            if context.route.has_group(Group::Organization) && !context.route.has_group(Group::Escalations) {
                console_forbidden::organization(&context).await?;
            }
            console_forbidden::project_context(&context)?;
            // A hook sent the response (`$response->isSent()`): no action
            // (`finalize` sends it).
            if context.sent.is_some() {
                return Ok(Response::new());
            }
            let (super::Serve::Rust(action) | super::Serve::Ready(action)) = context.route.action() else {
                return Err(crate::Error::internal("PHP route in Rust router"));
            };
            action(&mut context).await
        })
        .catch_unwind(),
    ))
    .await;
    let result = match result {
        Ok(result) => result,
        Err(panic) => {
            // A response a hook staged before the panic is not sent: the error hook answers.
            context.sent = None;
            Err(panicked(panic.as_ref()))
        }
    };
    // PHP serves a declined request in this one's place and counts it against the same limits;
    // one from a fallback (or claiming to be) is not sent on, so it stays counted here.
    let declined = !context.committed() && context.response_headers.iter().any(|(name, _)| *name == unported::HEADER);
    let sent_on = state.config.fallback.is_some() && !context.request.has_header(crate::fallback::MARKER);
    if declined && sent_on && result.is_err() && context.route.has_group(Group::Api) {
        abuse::give_back(&context).await;
    }
    // The error hook still resolves the project (its name titles the error page).
    if result.is_err() && !context.route.has_group(Group::Api) && !context.route.has_group(Group::S3) {
        resources::project::resolve_alone(&mut context).await;
    }
    let matched = Matched {
        route: (!std::ptr::eq(Arc::as_ptr(&context.route), Arc::as_ptr(&platform.routes.wildcard)))
            .then_some(context.route.path()),
        project: context.project.id.clone(),
        user: context.user.as_ref().map(UserSize::from).unwrap_or_default(),
        mode: context.mode.name(),
        log_refusals: context.route.labels().log_refusals && !state.is_shadow(),
        password: context.extensions.remove::<crate::telemetry::PasswordCheck>(),
        auth: context.authenticated(),
        resources: context_resources(&context),
    };
    let stage = if result.is_err() && state.http.list_timeouts_enabled() {
        context.extensions.remove::<crate::telemetry::ListTimeoutStage>()
    } else {
        None
    };
    let provider = context.extensions.remove::<SignInProvider>();
    let result = responding(&context, result).await;
    let slow = if declined { None } else { MaybeSlow::of(&context, &result, started) };
    let measured = context.route.has_group(Group::Api) && !declined && !state.is_shadow();
    let measure = measured.then(|| state.hooks.measure(&context)).flatten();
    let mut response = finalize(context, result);
    if let Some(slow) = slow {
        response.extensions_mut().insert(slow);
    }
    if let Some(measure) = measure {
        response.extensions_mut().insert(measure);
    }
    if let Some(provider) = provider {
        response.extensions_mut().insert(provider);
    }
    if let Some(stage) = stage {
        response.extensions_mut().insert(stage);
    }
    response.extensions_mut().insert(matched);
    response
}

/// Runs [`super::Hooks::responding`] on a success the action answered. The request's writes are
/// made, so a hook that panics is reported and the response sent as it is.
async fn responding(context: &Context, result: Result<Response>) -> Result<Response> {
    let mut response = result?;
    let answered = context.route.has_group(Group::Api) && context.sent.is_none() && !context.failed;
    if answered && response.status().as_u16() < 400 && !context.state.is_shadow() {
        // Called inside the guard: a hook can panic before it returns its future.
        let hook = async { context.state.hooks.responding(context, &mut response).await };
        if let Err(panic) = AssertUnwindSafe(hook).catch_unwind().await {
            tracing::error!(error = %panicked(panic.as_ref()).message, "A hook before the response panicked");
        }
    }
    Ok(response)
}

/// What [`super::layers::TelemetryLayer`] needs of a request whose answer may be slow
/// ([`super::Hooks::slow_answer`]).
#[derive(Clone)]
pub(super) struct MaybeSlow {
    pub state: Arc<super::State>,
    pub project: Arc<crate::database::Project>,
    pub plan: Option<serde_json::Map<String, serde_json::Value>>,
    pub waits_outside: bool,
}

impl MaybeSlow {
    /// `None` for a request whose answer cannot be slow, which is spared the plan's copy.
    fn of(context: &Context, result: &Result<Response>, started: Instant) -> Option<Self> {
        let timed_out = matches!(result, Err(error) if error.kind == crate::ErrorType::DatabaseTimeout);
        if !(timed_out || started.elapsed() >= SLOW_ANSWER / 2) || !context.project_found || context.state.is_shadow() {
            return None;
        }
        let state = context.state.clone();
        let plan = state.hooks.plan(context);
        let waits_outside = context.extensions.get::<super::ExecutionStatus>().is_some();
        Some(Self { state, project: context.project.clone(), plan, waits_outside })
    }
}

/// The server error of a panic, with its message.
pub(super) fn panicked(panic: &(dyn Any + Send)) -> crate::Error {
    let message =
        panic.downcast_ref::<&str>().map(|m| (*m).to_owned()).or_else(|| panic.downcast_ref::<String>().cloned());
    crate::Error::internal(message.unwrap_or_else(|| "The request handler panicked.".to_owned()))
}

/// Init hooks of the `api` group (`general.php` I1–I4 and `shared/api.php`
/// I6), in PHP's order: each resource is resolved where a hook first
/// injects it.
pub(super) async fn authenticate(context: &mut Context, matched: bool) -> Result<()> {
    let state = context.state.clone();
    let platform_db = context.platform_db()?;

    let header_project = context.request.header_or_empty("x-appwrite-project").to_owned();
    // -- rule (the custom domain the request comes from) -------------------
    // Its lookup needs no project, so it runs while the project is resolved: one round trip to
    // the platform database instead of two. The project's failure still comes first.
    // -- router (the custom domain the request is sent to) --------------------
    // Its rule is read alongside: a rule PHP serves (a function or site domain, a redirect) is
    // declined before anything could refuse the request otherwise, and PHP serves it whole.
    let domain = hostnames::origin_domain(&context.request);
    let hostname = context.hostname.clone();
    // The loads the edition's hooks, the user's lookup and the action make start alongside the
    // project's lookup, from the copy of the project kept in process (`super::read_ahead`).
    let ahead = super::read_ahead::start(context, &platform_db);
    let (supplied_project, rule, host, ()) = futures_util::future::join4(
        resources::project::resolve(context, &platform_db),
        hostnames::rule_document(&state, &platform_db, domain.as_deref()),
        router::lookup(&state, &platform_db, hostname),
        async {
            if let Some(ahead) = ahead {
                ahead.await;
            }
        },
    )
    .await;
    let host = host?;
    if let Some(reason) = router::declined(&context.request, &host, context.state.config.development) {
        return Err(unported::refuse(context, reason));
    }
    // PHP knows the route's authentication requirements and response format.
    // The wildcard would otherwise turn an MFA error into an HTML response.
    if !matched && crate::fallback::serves(&state, &context.request) {
        unported::decline(context, unported::NotFound);
        return Err(crate::Error::new(crate::ErrorType::GeneralRouteNotFound));
    }
    // A site or function owns its body even when the matching API route's fallback is retired.
    // Leave unmatched requests to the wildcard so PHP can parse the original body.
    if matched && context.request.has_invalid_form_encoding() {
        unported::decline(context, unported::InvalidFormEncoding);
        return Err(crate::Error::with_message(
            crate::ErrorType::GeneralBadRequest,
            unported::InvalidFormEncoding.message(),
        ));
    }
    if matched && context.request.has_infinite_number() {
        unported::decline(context, unported::InfiniteNumber);
        return Err(crate::Error::with_message(
            crate::ErrorType::GeneralArgumentInvalid,
            unported::InfiniteNumber.message(),
        ));
    }
    // An update may have entered before the cache stopped answering.
    if context.extensions.get::<crate::cache_health::Unavailable>().is_some()
        && let Some(health) = &state.cache_health
        && health.before_update().await
    {
        unported::decline(context, crate::cache_health::Unavailable);
        return Err(crate::Error::with_message(
            crate::ErrorType::GeneralCacheUnavailable,
            crate::cache_health::Unavailable.message(),
        ));
    }
    if let Some(check) = context.route.labels().before_auth {
        check(context)?;
    }
    let supplied_project = supplied_project?;
    let rule = rule?;
    context.rule = hostnames::rule_for(&state, &context.project, &rule);
    // After the rule, which only reads the platform database: a refusal keeps the custom
    // domain's CORS headers, as PHP's error hook resolves the rule for them. The hook may serve
    // another project in place of the one named (`projectId`, which the mode and the key's
    // project check read in PHP).
    let named = context.project.id.clone();
    state
        .hooks
        .project(ProjectPhase {
            request: &context.request,
            route: &context.route,
            region: &state.config.region,
            geo_secret: state.config.geo_secret.as_deref(),
            geo: &mut context.geo,
            platform_db: &platform_db,
            extensions: &mut context.extensions,
            projects: &state.projects,
            project: &mut context.project,
            found: &mut context.project_found,
        })
        .await?;
    // PHP's `rule` resource reads the project the request acts in: a custom domain of the
    // project served in place of the one named (a Cloud environment's site) is its origin.
    if context.project.id != named {
        context.rule = hostnames::rule_for(&state, &context.project, &rule);
    }
    resources::mode::resolve(context, &supplied_project, &named);
    state.hooks.credentials(context, Credential::Mode).await?;
    admin_console::admin_console(context)?;
    resources::user::resolve(context).await?;
    let key_header = context.request.header_or_empty("x-appwrite-key").to_owned();
    state.hooks.credentials(context, Credential::Key).await?;
    let team_sequence = if context.key.is_some() {
        String::new()
    } else {
        resources::key::resolve(context, &platform_db, &header_project, &named, &key_header).await?
    };
    state.hooks.credentials(context, Credential::KeyResolved).await?;
    // `general.php`'s router hook: `router()` once its injections (the user, the key) are
    // resolved, then the response format, whose warning a refusal is sent without.
    router::route(context, &platform_db, &host).await?;
    request::formats(context);
    request::filters(context).await?;
    request::force_https(context)?;
    security::security(context)?;
    certificates::certify(context).await?;
    auth::auth(context, &platform_db, &header_project, &team_sequence).await?;

    // The hooks routes opt into, in PHP's order.
    abuse::abuse(context).await?;
    context::context(context).await?;
    // PHP runs these by the order of the route's groups, which name `auth` before `session` and
    // `recentSession`: a method that is off is refused before the caller's session is looked at.
    auth_methods::auth_methods(context).await?;
    session_active::session_active(context).await?;
    mfa_fresh::mfa_fresh(context)?;
    recent_session::recent_session(context)?;
    Ok(())
}

/// Init hooks of the `s3` group (`Modules/S3/Http/Init.php` + Cloud's `general.php`
/// `s3` hooks): resolves the project (including SigV4 access-key fallback) and custom-domain
/// rule, then runs the edition's [`Hooks::project`] hook (environment guard, resource blocks,
/// region guard, plan resolution) and marks the security headers active.
async fn init_s3(context: &mut Context) -> Result<()> {
    let state = context.state.clone();
    let platform_db = context.platform_db()?;
    let domain = hostnames::origin_domain(&context.request);
    let (supplied_project, rule) = futures_util::future::join(
        resources::project::resolve(context, &platform_db),
        hostnames::rule_document(&state, &platform_db, domain.as_deref()),
    )
    .await;
    let _ = supplied_project?;
    let rule = rule?;
    context.rule = hostnames::rule_for(&state, &context.project, &rule);
    let named = context.project.id.clone();
    state
        .hooks
        .project(ProjectPhase {
            request: &context.request,
            route: &context.route,
            region: &state.config.region,
            geo_secret: state.config.geo_secret.as_deref(),
            geo: &mut context.geo,
            platform_db: &platform_db,
            extensions: &mut context.extensions,
            projects: &state.projects,
            project: &mut context.project,
            found: &mut context.project_found,
        })
        .await?;
    if context.project.id != named {
        context.rule = hostnames::rule_for(&state, &context.project, &rule);
    }
    context.secured = true;
    Ok(())
}

/// Extra headers exposed by the S3 gateway (`Modules/S3/Http/Init.php`).
const S3_EXPOSE_HEADERS: [&str; 6] =
    ["Accept-Ranges", "Content-Length", "Content-Range", "ETag", "Last-Modified", "x-amz-meta-content-length"];

fn merge_s3_expose_headers(cors: &mut Vec<(&'static str, String)>) {
    if let Some((_, existing)) = cors.iter_mut().find(|(k, _)| *k == "access-control-expose-headers") {
        let mut names: Vec<String> =
            existing.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
        for header in S3_EXPOSE_HEADERS {
            if !names.iter().any(|h| h == header) {
                names.push(header.to_owned());
            }
        }
        *existing = names.join(", ");
    }
}

/// Builds the final response (success or error) with the headers that
/// depend on the request's context, and prepares the shutdown work.
pub(super) fn finalize(mut context: Context, result: Result<Response>) -> Response {
    let allowed = context.allowed_hostnames();
    let origin = context.request.header_or_empty("origin");
    let mut cors = if context.state.hooks.permissive_origin(&context.route) {
        network::permissive_cors_headers(origin, context.state.hooks.cors())
    } else {
        network::cors_headers(origin, &allowed, context.state.hooks.cors())
    };
    let s3 = context.route.has_group(Group::S3);
    if s3 {
        merge_s3_expose_headers(&mut cors);
    }
    // A bearer is a header credential: any origin reads what it returns, without credentials.
    if context.state.hooks.bearer(&context) && !cors.iter().any(|(k, _)| *k == "access-control-allow-origin") {
        cors = network::bearer_cors_headers(origin, cors);
    }
    let https = context.request.protocol() == "https";

    // A response a hook sent stays as it was sent (with the CORS and
    // security headers when they came before it); an error after it only
    // skips the shutdown hooks, but for the event of a user already created.
    if let Some(mut sent) = context.sent.take() {
        if let Err(error) = &result {
            context.failed = true;
            sent.extensions_mut().insert(Failed(error.code));
        }
        if context.sent_secured {
            for (k, v) in &cors {
                sent.add(k, v);
            }
            sent.set("server", "Appwrite");
            sent.set("x-content-type-options", "nosniff");
            if https {
                sent.set("strict-transport-security", "max-age=10886400");
            }
        } else {
            sent.set("server", "swoole-http-server");
        }
        return send(context, sent, true, false);
    }

    let mut response = match result {
        Ok(response) => response,
        Err(error) => error::error(&context, error),
    };
    let is_error = response.status().as_u16() >= 400;
    // CORS headers come from the `api`/`s3` group's init hook, and the error hook.
    let api = context.route.has_group(Group::Api);
    if api || s3 || is_error {
        for (k, v) in &cors {
            if s3 {
                response.set(k, v);
            } else {
                response.add(k, v);
            }
        }
    }
    if !context.secured {
        // Swoole's own header: PHP failed before `general.php` set it.
        response.set("server", "swoole-http-server");
    } else {
        response.set("server", "Appwrite");
        response.set("x-content-type-options", "nosniff");
        if https {
            response.set("strict-transport-security", "max-age=10886400");
        }
    }
    for (k, v) in &context.response_headers {
        response.add(k, v);
    }
    for cookie in &context.response_cookies {
        response.add_cookie(cookie.clone());
    }
    // Errors' `no-cache` headers come next: [`super::layers::NoCacheLayer`].
    send(context, response, api || s3, true)
}

/// Whether a failed request leaves side effects to flush ([`shutdown::prepare_committed`]).
fn stored_before_failing(context: &Context) -> bool {
    let events = &context.events;
    !events.batch.is_empty()
        || !events.deletes.is_empty()
        || !events.queued.is_empty()
        || !context.listened.lock().unwrap_or_else(|e| e.into_inner()).users.is_empty()
}

/// The shutdown work of a success, prepared while the context exists: it
/// goes with the response to [`super::layers::ShutdownLayer`], which
/// schedules it once the response is compressed and its size known.
/// `action`: the action answered, rather than an init hook
/// (`$response->send()`). A shadow process has no shutdown work: no usage,
/// audits, events, realtime, queues, deletes, abuse resets or onboarding.
/// A dry run of a write prepares it, and [`dry_run`] records what it would
/// have published instead of scheduling it.
fn send(mut context: Context, mut response: Response, api: bool, action: bool) -> Response {
    if context.committed() {
        response.remove_header(unported::HEADER);
        response.extensions_mut().insert(crate::fallback::Committed);
    }
    let is_error = response.status().as_u16() >= 400;
    let scheduled = !context.state.is_shadow() || crate::shadow::dry_run().is_some();
    if !is_error && api && !context.failed && scheduled {
        // The body as the action made it, before compression.
        let body = response.staged().cloned().unwrap_or_default();
        let job = shutdown::prepare(context, response.status(), response.content_type().to_owned(), body, action);
        response.extensions_mut().insert(job);
    } else if (is_error || context.failed) && api && scheduled {
        // A multi-item operation (such as S3 DeleteObjects) may commit earlier items before a later
        // item fails; flush only those explicitly queued side effects so committed deletes are not lost.
        // A user created before the failure is announced too, and is all that is left of a request
        // that failed once its response was sent.
        if context.failed {
            context.events.batch.clear();
            context.events.deletes.clear();
            context.events.queued.clear();
        }
        // A failed sign-in, recovery or MFA attempt is audited: the audits hook runs only for a success.
        let failure = response
            .extensions()
            .get::<crate::telemetry::ErrorKind>()
            .filter(|_| !context.failed)
            .and_then(|kind| shutdown::failures::prepare(&context, kind.0, response.status().as_u16()));
        if stored_before_failing(&context) || failure.is_some() {
            let job = shutdown::prepare_committed(context, response.status(), failure);
            response.extensions_mut().insert(job);
        }
    }
    response
}
