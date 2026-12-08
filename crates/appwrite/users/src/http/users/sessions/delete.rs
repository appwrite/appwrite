//! `DELETE /v1/users/:userId/sessions/:sessionId`: `Modules/Users/Http/Users/Sessions/Delete.php`.

use utopia_http::Response;

use appwrite_core::database::documents::{self, Session};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::audit;
use crate::base;
use crate::http::users::sessions::require_server;

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/sessions/:sessionId",
    name: "deleteUserSession",
    sdk: "deleteSession",
    scopes: &["users.write", "sessions.write"],
    event: "users.[userId].sessions.[sessionId].delete",
    audit: audit("session.delete", "user/{request.userId}"),
    dry_run: true,
    action: action
);

/// `DELETE /v1/users/:userId/sessions/:sessionId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let session_id = context.required_str("sessionId", &uid())?;
    require_server(context)?;
    let user = base::user_for_change(context, &user_id, &[]).await?;
    let db = context.db()?;
    let session = match documents::get::<Session>(&db, "sessions", &session_id).await? {
        Some(s) if s.user_id == user.id => s,
        _ => return Err(Error::new(ErrorType::UserSessionNotFound)),
    };
    db.delete_document("sessions", &session.id).await?;
    db.purge_cached_document("users", &user.id).await?;
    context.mqtt_revoke(&user.id).await;
    let country = context.country_name(session.country_code.as_deref().unwrap_or(""));
    let model = SessionModel {
        session: &session,
        user_name: user.name.as_deref().unwrap_or(""),
        country_name: &country,
        current: false,
        secret: None,
        render: context.render(),
        attributes: context.state.hooks.session_attributes(context),
    };
    context.event_param("userId", user.id.clone());
    context.event_param("sessionId", session.id.clone());
    context.event_payload_sensitive(&model, SESSION_SENSITIVE);
    Ok(context.no_content())
}
