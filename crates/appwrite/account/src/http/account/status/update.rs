//! `PATCH /v1/account/status`: `Modules/Account/Http/Account/Status/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};

use crate::http::account;
use crate::{ACCOUNT, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/account/status",
    name: "updateStatus",
    sdk: "updateStatus",
    scopes: ACCOUNT,
    event: "users.[userId].update.status",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/account/status`: the caller blocks its own account. Its MQTT
/// connections are revoked, its presences deleted and the session cookies
/// of the request deleted.
pub async fn action(context: &mut Context) -> Result<Response> {
    let mut updates = Document::default();
    updates.put("status", Value::Bool(false));
    let user = account::update(context, updates).await?;
    context.mqtt_revoke(&user.id).await;
    context.delete_presences(&user).await;
    let mut response = account::updated(context, &user).await?;
    context.clear_fallback_cookies(&mut response);
    context.clear_session_cookies(&mut response);
    Ok(response)
}
