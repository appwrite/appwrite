//! `PATCH /v1/account/status`: `Modules/Account/Http/Account/Status/Update.php`.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::AccountModel;

use crate::http::account;
use crate::{ACCOUNT, audit};

params! { Params {} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/status",
    name: "updateStatus",
    sdk: "updateStatus",
    scopes: ACCOUNT,
    event: "users.[userId].update.status",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    summary: "Update status",
    description: "/docs/references/account/update-status.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    serve: Rust(action)
);

/// `PATCH /v1/account/status`: the caller blocks its own account. Its MQTT
/// connections are revoked, its presences deleted and the session cookies
/// of the request deleted.
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    let mut updates = Document::default();
    updates.put("status", Value::Bool(false));
    let user = account::update(context, updates).await?;
    context.mqtt_revoke(&user.id).await;
    context.delete_presences(&user).await;
    let extension = context.account_model(&user).await?;
    context.event_payload(&AccountModel {
        user: &user,
        render: context.render(),
        impersonator_user_id: None,
        extension: &extension,
    });
    let mut response = account::updated(context, &user).await?;
    context.clear_fallback_cookies(&mut response);
    context.clear_session_cookies(&mut response);
    Ok(response)
}
