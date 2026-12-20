//! `PATCH /v1/users/:userId/status`: `Modules/Users/Http/Users/Status/Update.php`.

use utopia_database::Value as DbValue;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::{ok, params};

use crate::http::users::update_attribute;
use crate::{WRITE, audit};
use appwrite_core::response::UserModel;

use crate::http::users::inputs::Status;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    status: param!("status", Status, "User Status. To activate the user pass `true` and to block the user pass `false`."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/status",
    name: "updateUserStatus",
    sdk: "updateStatus",
    scopes: WRITE,
    summary: "Update user status",
    description: "Update the user status by its unique ID. Use this endpoint as an alternative to deleting a user if you want to keep user's ID reserved.",
    group: "users",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[ok!("user")],
    event: "users.[userId].update.status",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/status`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let user = update_attribute(context, &params.user_id, "status", DbValue::Bool(params.status)).await?;
    if !params.status {
        context.mqtt_revoke(&user.id).await;
        context.delete_presences(&user).await;
    }
    Ok(context.ok(&UserModel { user: &user, render: context.render() }))
}
