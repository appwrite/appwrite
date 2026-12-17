//! `DELETE /v1/users/:userId/sessions`: `Modules/Users/Http/Users/Sessions/Bulk/Delete.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::audit;
use crate::base;
use crate::http::users::sessions::require_server;

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/sessions",
    name: "deleteUserSessions",
    sdk: "deleteSessions",
    scopes: &["users.write", "sessions.write"],
    event: "users.[userId].sessions.delete",
    audit: audit("session.delete", "user/{user.$id}"),
    dry_run: true,
    action: action
);

/// `DELETE /v1/users/:userId/sessions`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    require_server(context)?;
    let user = base::user_for_change(context, &user_id, &[base::SESSIONS, base::TARGETS]).await?;
    let db = context.db()?;
    for session in &user.sessions {
        db.delete_document("sessions", &session.id).await?;
    }
    db.purge_cached_document("users", &user.id).await?;
    context.mqtt_revoke(&user.id).await;
    context.event_param("userId", user.id.clone());
    let payload = base::user_payload(context, &user);
    context.events.payload = Some(payload);
    Ok(context.no_content())
}
