//! `GET /v1/users/:userId/sessions`: `Modules/Users/Http/Users/Sessions/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::{SessionListModel, SessionModel};
use appwrite_core::validators::uid;

use crate::base;

pub const ROUTE: Route = route!(
    GET "/v1/users/:userId/sessions",
    name: "listUserSessions",
    sdk: "listSessions",
    scopes: &["users.read", "sessions.read"],
    action: action
);

/// `GET /v1/users/:userId/sessions`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let include_total = context.optional_bool("total", true)?;
    let user = base::user_or_404(context, &user_id).await?;
    let names: Vec<String> =
        user.sessions.iter().map(|s| context.country_name(s.country_code.as_deref().unwrap_or(""))).collect();
    let render = context.render();
    let attributes = context.state.hooks.session_attributes(context);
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
    let total = if include_total { sessions.len() as i64 } else { 0 };
    Ok(context.ok(&SessionListModel { total, sessions }))
}
