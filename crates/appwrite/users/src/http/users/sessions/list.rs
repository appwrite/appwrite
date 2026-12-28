//! `GET /v1/users/:userId/sessions`: `Modules/Users/Http/Users/Sessions/XList.php`.

use crate::base;
use appwrite_core::Result;
use appwrite_core::platform::params::{Bool, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{SessionListModel, SessionModel};
use appwrite_core::{ok, params};
use utopia_http::Response;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/sessions",
    name: "listUserSessions",
    sdk: "listSessions",
    scopes: &["users.read", "sessions.read"],
    summary: "List user sessions",
    description: "Get the user sessions list by its unique ID.",
    group: "sessions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("sessionList")],
    serve: Rust(action)
);

/// `GET /v1/users/:userId/sessions`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_user(&db, &params.user_id).await?;
    let names: Vec<String> =
        user.sessions.iter().map(|s| context.country_name(s.country_code.as_deref().unwrap_or(""))).collect();
    let render = context.render();
    let attributes = context.session_attributes();
    let sessions: Vec<SessionModel<'_>> = user
        .sessions
        .iter()
        .zip(names.iter())
        .map(|(s, n)| SessionModel {
            session: s,
            user_name: user.name.as_deref().unwrap_or(""),
            country_name: n,
            current: false,
            secret: None,
            render,
            attributes,
        })
        .collect();
    let total = if params.total { sessions.len() as i64 } else { 0 };
    Ok(context.ok(&SessionListModel { total, sessions }))
}
