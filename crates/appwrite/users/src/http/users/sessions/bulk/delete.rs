//! `DELETE /v1/users/:userId/sessions`: `Modules/Users/Http/Users/Sessions/Bulk/Delete.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::User;
use appwrite_core::database::reported;
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::UserModel;

use crate::audit;
use crate::base;
use crate::http::users::sessions::require_server;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/sessions",
    name: "deleteUserSessions",
    sdk: "deleteSessions",
    scopes: &["users.write", "sessions.write"],
    summary: "Delete user sessions",
    description: "Delete all user's sessions by using the user's unique ID.",
    group: "sessions",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    event: "users.[userId].sessions.delete",
    audit: audit("session.delete", "user/{user.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `DELETE /v1/users/:userId/sessions`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { user_id } = params;
    require_server(context)?;
    let db = context.db()?;
    let user = base::load_for_change(&db, &user_id, &[base::SESSIONS, base::TARGETS]).await?;
    context.commit();
    let ids: Vec<&str> = user.sessions.iter().map(|session| session.id.as_str()).collect();
    User::end_sessions(&db, &user.id, &ids).await?;
    reported(db.purge_cached_document("users", &user.id)).await?;
    context.mqtt_revoke(&user.id).await;
    context.event_param("userId", user.id.clone());
    context.event_payload(&UserModel { user: &user, render: context.render() });
    Ok(context.no_content())
}
