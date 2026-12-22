//! CORS preflight (PHP: `app/controllers/general.php`, `Http::options()`;
//! hooks.json `preflight`).

use std::sync::Arc;

use utopia_http::{Request, Response};

use crate::database::Project;
use crate::network;
use crate::platform::hooks::resources::hostnames::allowed_hostnames;
use crate::platform::hooks::resources::user::session_store;
use crate::platform::{ProjectNames, Routes, State};

/// Answers `OPTIONS` with the CORS headers and 204.
pub(in crate::platform) fn preflight(state: &Arc<State>, routes: &Routes, request: &Request) -> Response {
    let mut response = Response::no_content_response();
    let origin = request.header_or_empty("origin");
    // Re-match the requested actual method against the route table (Cloud's `request.php`)
    // so routes with permissive `origin: '*'` apply the same CORS policy on preflight.
    let actual = request.header_line_or("access-control-request-method", "").trim().to_ascii_uppercase();
    let method = if actual == "HEAD" { "GET" } else { actual.as_str() };
    let matched = if !method.is_empty() {
        routes.router.find(method, &request.route_path()).map(|m| m.route.as_ref())
    } else {
        None
    };
    let cors = if matched.is_some_and(|route| state.hooks.permissive_origin(route)) {
        network::permissive_cors_headers(origin, state.hooks.cors())
    } else {
        let console = state.projects.console();
        let allowed = allowed_hostnames(state, &console, true, request, None, false);
        network::cors_headers(origin, &allowed, state.hooks.cors())
    };
    for (k, v) in cors {
        response.add(k, &v);
    }
    response.set("server", "Appwrite");
    // `noContent()` sends the default content type.
    response.set("content-type", "text/html");
    // The user resource the handler's injections resolve: a session from the
    // project's cookie (the console's without one), else the fallback.
    let project = request.query_value("project").filter(|p| !p.is_empty()).unwrap_or(Project::CONSOLE);
    // No project document is read here, and a preflight carries no header an edition could
    // serve another project by: the cookie is CE's for the ID in the query.
    let cookie = ProjectNames::of(project).session;
    let session = request
        .cookie(&cookie)
        .or_else(|| request.cookie(&format!("{cookie}_legacy")))
        .or_else(|| request.header("x-appwrite-session"))
        .map(session_store)
        .is_some_and(|(id, secret)| !id.is_empty() || !secret.is_empty());
    response.add("x-debug-fallback", "false");
    if !session {
        response.add("x-debug-fallback", "true");
    }
    response
}
