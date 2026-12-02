//! Request lifecycle: route match, init hooks, action, error handling and
//! the headers that depend on the request's context.
//!
//! The order of checks mirrors PHP exactly because it decides which error a
//! client sees (e.g. a scope error wins over a parameter error). The hooks
//! themselves live in [`super::hooks`]; this module only runs them. What
//! needs no context (the `OPTIONS` preflight, error caching headers,
//! compression, scheduling the shutdown hooks) is a layer around it
//! ([`super::layers`]).

use std::sync::Arc;
use std::time::Instant;

use http::Method;
use utopia_http::{Request, Response};
use utopia_pools::Timings;

use super::context::Context;
use super::hooks::init::{
    abuse, admin_console, auth, auth_methods, certificates, console_forbidden, context, mfa_fresh, recent_session,
    request, security, session_active,
};
use super::hooks::resources::{self, hostnames};
use super::hooks::{error, shutdown};
use super::{Credential, Platform};
use crate::telemetry::{self, Served};
use crate::{Result, network};

/// Runs a request that is not a preflight ([`super::layers::PreflightLayer`]
/// answers those), recording its metrics and logging it when it is slow
/// ([`crate::telemetry`]).
pub(super) async fn run(platform: &Platform, request: Request) -> Response {
    let state = &platform.state;
    let start = Instant::now();
    let method = request.method().to_owned();
    let scheme = request.protocol();
    let request_size = request.size();
    state.http.started(&method, &scheme);
    let pools = Arc::new(Timings::default());
    let (response, route, project) = pools.clone().scope(serve(platform, request)).await;
    let served = Served {
        method: &method,
        scheme: &scheme,
        route,
        status: response.status_code(),
        request_size,
        response_size: response.size(),
        duration: start.elapsed(),
    };
    state.http.ended(&served);
    telemetry::log_if_slow(state.config.slow_request, &served, &project, &pools);
    response
}

/// [`run`]'s request, with the path of the route it matched (`None` when none did) and its
/// project's ID.
async fn serve(platform: &Platform, request: Request) -> (Response, Option<&'static str>, String) {
    let state = platform.state.clone();
    // `Http::match()`: HEAD runs as GET.
    let method = if request.method() == Method::HEAD { Method::GET.as_str() } else { request.method() };
    let (route, params) = match platform.routes.router.find(method, &request.route_path()) {
        Some(m) => (m.route.clone(), m.params),
        None => (platform.routes.wildcard.clone(), Vec::new()),
    };
    let mut ctx = Context::new(state.clone(), request, route, params);
    let result = async {
        // Every init hook is bound to a group (`api`, `web`, ...): a route
        // outside them (the OAuth2 callbacks) runs its action alone.
        if ctx.route.has_group("api") {
            authenticate(&mut ctx).await?;
            state.hooks.init(&mut ctx).await?;
        } else if ctx.route.groups.iter().any(|g| console_forbidden::CONSOLE_FORBIDDEN.contains(g)) {
            resources::project::resolve_alone(&mut ctx).await;
        }
        // Hooks run group by group, in the route's order: these groups'
        // come after every `api` hook.
        console_forbidden::console_forbidden(&ctx)?;
        // A hook sent the response (`$response->isSent()`): no action
        // (`finalize` sends it).
        if ctx.sent.is_some() {
            return Ok(Response::new());
        }
        let action = ctx.route.action;
        action(&mut ctx).await
    }
    .await;
    // The error hook still resolves the project (its name titles the error page).
    if result.is_err() && !ctx.route.has_group("api") {
        resources::project::resolve_alone(&mut ctx).await;
    }
    let route =
        (!std::ptr::eq(Arc::as_ptr(&ctx.route), Arc::as_ptr(&platform.routes.wildcard))).then_some(ctx.route.path);
    let project = ctx.project.id.clone();
    (finalize(ctx, result), route, project)
}

/// Init hooks of the `api` group (`general.php` I1–I4 and `shared/api.php`
/// I6), in PHP's order: each resource is resolved where a hook first
/// injects it.
pub(super) async fn authenticate(ctx: &mut Context) -> Result<()> {
    let state = ctx.state.clone();
    let platform_db = ctx.platform_db()?;

    let header_project = ctx.request.header_or_empty("x-appwrite-project").to_owned();
    let supplied_project = resources::project::resolve(ctx, &platform_db, &header_project).await?;
    // -- rule (the custom domain the request comes from) -------------------
    ctx.rule = hostnames::rule_domain(&state, &platform_db, &ctx.project, &ctx.request).await?;
    // After the rule, which only reads the platform database: a refusal keeps the custom
    // domain's CORS headers, as PHP's error hook resolves the rule for them. The hook may serve
    // another project in place of the one named (`projectId`, which the mode and the key's
    // project check read in PHP).
    let named = ctx.project.id.clone();
    state.hooks.project(ctx).await?;
    resources::mode::resolve(ctx, &supplied_project, &named);
    state.hooks.credentials(ctx, Credential::Mode).await?;
    admin_console::admin_console(ctx)?;
    request::formats(ctx);
    resources::user::resolve(ctx).await?;
    let key_header = ctx.request.header_or_empty("x-appwrite-key").to_owned();
    state.hooks.credentials(ctx, Credential::Key).await?;
    let team_sequence = if ctx.key.is_some() {
        String::new()
    } else {
        resources::key::resolve(ctx, &platform_db, &header_project, &named, &key_header).await?
    };
    state.hooks.credentials(ctx, Credential::KeyResolved).await?;
    request::filters(ctx).await?;
    request::force_https(ctx)?;
    security::security(ctx)?;
    certificates::certify(ctx).await?;
    auth::auth(ctx, &platform_db, &header_project, &team_sequence).await?;

    // The hooks routes opt into, in PHP's order.
    abuse::abuse(ctx).await?;
    context::context(ctx).await?;
    session_active::session_active(ctx)?;
    mfa_fresh::mfa_fresh(ctx)?;
    recent_session::recent_session(ctx)?;
    auth_methods::auth_methods(ctx).await?;
    Ok(())
}

/// Builds the final response (success or error) with the headers that
/// depend on the request's context, and prepares the shutdown work.
pub(super) fn finalize(mut ctx: Context, result: Result<Response>) -> Response {
    let allowed = ctx.allowed_hostnames();
    let origin = ctx.request.header_or_empty("origin");
    let mut cors = network::cors_headers(origin, &allowed);
    // A bearer is a header credential: any origin reads what it returns, without credentials.
    if ctx.state.hooks.bearer(&ctx) && !cors.iter().any(|(k, _)| *k == "access-control-allow-origin") {
        cors = network::bearer_cors_headers(origin, cors);
    }
    let https = ctx
        .request
        .header("x-forwarded-proto")
        .map(|p| p.split(',').next().unwrap_or("").trim().eq_ignore_ascii_case("https"))
        .unwrap_or(false);

    // A response a hook sent stays as it was sent (with the CORS and
    // security headers when they came before it); an error after it only
    // skips the shutdown hooks.
    if let Some(mut sent) = ctx.sent.take() {
        ctx.failed |= result.is_err();
        if ctx.sent_secured {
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
        return send(ctx, sent, true, false);
    }

    let mut response = match result {
        Ok(response) => response,
        Err(error) => error::error(&ctx, error),
    };
    let is_error = response.status().as_u16() >= 400;
    // CORS headers come from the `api` group's init hook, and the error hook.
    let api = ctx.route.has_group("api");
    if api || is_error {
        for (k, v) in &cors {
            response.add(k, v);
        }
    }
    if !ctx.secured {
        // Swoole's own header: PHP failed before `general.php` set it.
        response.set("server", "swoole-http-server");
    } else {
        response.set("server", "Appwrite");
        response.set("x-content-type-options", "nosniff");
        if https {
            response.set("strict-transport-security", "max-age=10886400");
        }
    }
    for (k, v) in &ctx.response_headers {
        response.add(k, v);
    }
    // Errors' `no-cache` headers come next: [`super::layers::NoCacheLayer`].
    send(ctx, response, api, true)
}

/// The shutdown work of a success, prepared while the context exists: it
/// goes with the response to [`super::layers::ShutdownLayer`], which
/// schedules it once the response is compressed and its size known.
/// `action`: the action answered, rather than an init hook
/// (`$response->send()`). A shadow process has no shutdown work: no usage,
/// audits, events, realtime, queues, deletes, abuse resets or onboarding.
fn send(ctx: Context, mut response: Response, api: bool, action: bool) -> Response {
    let is_error = response.status().as_u16() >= 400;
    if !is_error && api && !ctx.failed && !ctx.state.is_shadow() {
        // The body as the action made it, before compression.
        let body = response.staged().cloned().unwrap_or_default();
        let job = shutdown::prepare(ctx, response.status(), response.content_type().to_owned(), body, action);
        response.extensions_mut().insert(job);
    }
    response
}
