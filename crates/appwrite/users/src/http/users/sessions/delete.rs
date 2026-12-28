//! `DELETE /v1/users/:userId/sessions/:sessionId`: `Modules/Users/Http/Users/Sessions/Delete.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Session, User};
use appwrite_core::database::reported;
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result};

use crate::audit;
use crate::base;
use crate::http::users::sessions::require_server;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    session_id: param!("sessionId", Uid, "Session ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/sessions/:sessionId",
    name: "deleteUserSession",
    sdk: "deleteSession",
    scopes: &["users.write", "sessions.write"],
    summary: "Delete user session",
    description: "Delete a user sessions by its unique ID.",
    group: "sessions",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    event: "users.[userId].sessions.[sessionId].delete",
    audit: audit("session.delete", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `DELETE /v1/users/:userId/sessions/:sessionId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { user_id, session_id } = params;
    require_server(context)?;
    let db = context.db()?;
    let user = base::load_for_change(&db, &user_id, &[]).await?;
    let session = match documents::get::<Session>(&db, "sessions", &session_id).await? {
        Some(s) if s.user_id == user.id => s,
        _ => return Err(Error::new(ErrorType::UserSessionNotFound)),
    };
    context.commit();
    User::end_sessions(&db, &user.id, &[&session.id]).await?;
    reported(db.purge_cached_document("users", &user.id)).await?;
    context.mqtt_revoke(&user.id).await;
    let country = context.country_name(session.country_code.as_deref().unwrap_or(""));
    let model = SessionModel {
        session: &session,
        user_name: user.name.as_deref().unwrap_or(""),
        country_name: &country,
        current: false,
        secret: None,
        render: context.render(),
        attributes: context.session_attributes(),
    };
    context.event_param("userId", user.id.clone());
    context.event_param("sessionId", session.id.clone());
    context.event_payload_sensitive(&model, SESSION_SENSITIVE);
    Ok(context.no_content())
}
