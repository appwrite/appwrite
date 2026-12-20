//! `GET /v1/account/sessions`: `Modules/Account/Http/Account/Sessions/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::params::Bool;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{SessionListModel, SessionModel};
use appwrite_core::{ok, params};

use crate::ACCOUNT;
use crate::http::account::sessions::{model, sessions};

params! { Params {
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/account/sessions",
    name: "listSessions",
    sdk: "listSessions",
    scopes: ACCOUNT,
    summary: "List sessions",
    description: "/docs/references/account/list-sessions.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("sessionList")],
    serve: Rust(action)
);

/// `GET /v1/account/sessions`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let (sessions, user_name) = sessions(context);
    let countries: Vec<String> =
        sessions.iter().map(|s| context.country_name(s.country_code.as_deref().unwrap_or(""))).collect();
    let sessions: Vec<SessionModel<'_>> =
        sessions.iter().zip(&countries).map(|(session, country)| model(context, session, user_name, country)).collect();
    let total = if params.total { sessions.len() as i64 } else { 0 };
    Ok(context.ok(&SessionListModel { total, sessions }))
}
