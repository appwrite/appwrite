//! `GET /v1/account/sessions/:sessionId`: `Modules/Account/Http/Account/Sessions/Get.php`.

use utopia_http::Response;

use appwrite_core::platform::params::CurrentUid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::ACCOUNT;
use crate::http::account::sessions::{model, sessions};

params! { Params {
    session_id: param!("sessionId", CurrentUid, "Session ID. Use the string 'current' to get the current device session."),
} }

pub const ROUTE: Route = route!(
    GET "/v1/account/sessions/:sessionId",
    name: "getSession",
    sdk: "getSession",
    scopes: ACCOUNT,
    summary: "Get session",
    description: "/docs/references/account/get-session.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[ok!("session")],
    serve: Rust(action)
);

/// `GET /v1/account/sessions/:sessionId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let session_id = match params.session_id {
        Some(id) if id == "current" => context.session_id().map(str::to_owned),
        id => id,
    };
    let (sessions, user_name) = sessions(context);
    let Some(session) = sessions.iter().find(|session| Some(&session.id) == session_id.as_ref()) else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let country = context.country_name(session.country_code.as_deref().unwrap_or(""));
    Ok(context.ok(&model(context, session, user_name, &country)))
}
