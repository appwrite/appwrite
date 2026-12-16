//! `GET /v1/account/sessions`: `Modules/Account/Http/Account/Sessions/XList.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::{SessionListModel, SessionModel};

use crate::ACCOUNT;
use crate::http::account::sessions::{model, sessions};

pub const ROUTE: Route = route!(
    GET "/v1/account/sessions",
    name: "listSessions",
    sdk: "listSessions",
    scopes: ACCOUNT,
    action: action
);

/// `GET /v1/account/sessions`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let include_total = context.optional_bool("total", true)?;
    let (sessions, user_name) = sessions(context);
    let countries: Vec<String> =
        sessions.iter().map(|s| context.country_name(s.country_code.as_deref().unwrap_or(""))).collect();
    let sessions: Vec<SessionModel<'_>> =
        sessions.iter().zip(&countries).map(|(session, country)| model(context, session, user_name, country)).collect();
    let total = if include_total { sessions.len() as i64 } else { 0 };
    Ok(context.ok(&SessionListModel { total, sessions }))
}
