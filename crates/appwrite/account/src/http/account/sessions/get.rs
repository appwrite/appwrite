//! `GET /v1/account/sessions/:sessionId`: `Modules/Account/Http/Account/Sessions/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::ACCOUNT;
use crate::http::account::sessions::{model, sessions};

pub const ROUTE: Route = route!(
    GET "/v1/account/sessions/:sessionId",
    name: "getSession",
    sdk: "getSession",
    scopes: ACCOUNT,
    action: action
);

/// `GET /v1/account/sessions/:sessionId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let session_id = match context.optional_str("sessionId", "current", &uid())? {
        Some(id) if id == "current" => context.session.as_ref().map(|current| current.id.clone()),
        id => id,
    };
    let (sessions, user_name) = sessions(context);
    let Some(session) = sessions.iter().find(|session| Some(&session.id) == session_id.as_ref()) else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let country = context.country_name(session.country_code.as_deref().unwrap_or(""));
    Ok(context.ok(&model(context, session, user_name, &country)))
}
