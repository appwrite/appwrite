//! `PATCH /v1/users/:userId/status`: `Modules/Users/Http/Users/Status/Update.php`.

use php_std::value as php;
use utopia_database::{Document, Value as DbValue};
use utopia_http::Response;
use utopia_validators::object::Boolean;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::base;
use crate::http::users::respond;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/status",
    name: "updateUserStatus",
    sdk: "updateStatus",
    scopes: WRITE,
    event: "users.[userId].update.status",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/status`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let status = php::truthy(&context.required("status", &Boolean::LOOSE)?);
    let user = base::user_for_change(context, &user_id, &[]).await?;
    let mut updates = Document::default();
    updates.put("status", DbValue::Bool(status));
    let user = base::update_user(context, &user.id, updates, &[base::TARGETS]).await?;
    // A blocked user can no longer be connected nor online.
    if !status {
        context.mqtt_revoke(&user.id).await;
        context.delete_presences(&user).await;
    }
    respond(context, &user).await
}
