//! `PATCH /v1/users/:userId/mfa`: `Modules/Users/Http/Users/MFA/Update.php`.

use php_std::value as php;
use utopia_database::{Document, Value as DbValue};
use utopia_http::Response;
use utopia_validators::object::Boolean;

use appwrite_core::Result;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::UserModel;
use appwrite_core::validators::uid;

use crate::base;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/mfa",
    name: "updateUserMFA",
    sdk: "updateMFA",
    scopes: WRITE,
    event: "users.[userId].update.mfa",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/mfa`. The user's MQTT connections are revoked: a session left
/// short of factors no longer authorizes them.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let mfa = php::truthy(&context.required("mfa", &Boolean::STRICT)?);
    let user = base::user_for_change(context, &user_id, &[]).await?;
    let mut updates = Document::default();
    updates.put("mfa", DbValue::Bool(mfa));
    let user = base::update_user(context, &user.id, updates, &[base::TARGETS]).await?;
    context.mqtt_revoke(&user.id).await;
    context.event_param("userId", user.id.clone());
    Ok(context.ok(&UserModel { user: &user, render: context.render() }))
}
